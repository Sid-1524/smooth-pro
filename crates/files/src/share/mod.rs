//! Share submenu: Windows 11 ModernSharing, auto-detected apps (Telegram, LocalSend), and `share.txt` targets.
mod config;
mod system;

pub use config::{CustomTarget, expand_placeholders, ext_matches, load_config};
use config::{detect_localsend, detect_telegram, is_batch_target, open_config_file};
use system::show_system_share;

use std::{path::PathBuf, process::Command, ptr};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::{CreatePopupMenu, HMENU, SW_SHOWNORMAL}},
};
use winrust_common::{t, tf};
use crate::{menu, w, warn};

pub const MENU_SHARE_BASE: u32 = 0x9100;
const MENU_SHARE_MAX: u32 = 0x91FF;


#[derive(Clone, Debug)]
pub enum ShareKind {
    SystemShare,
    Telegram(PathBuf),
    LocalSend(PathBuf),
    Custom(CustomTarget),
    OpenConfig,
}

#[derive(Clone, Debug)]
pub struct ShareEntry {
    pub id: u32,
    pub glyph: &'static str,
    pub label: String,
    pub kind: ShareKind,
    pub sep_before: bool,
}

pub fn build_entries(paths: &[PathBuf]) -> Vec<ShareEntry> {
    let cfg = load_config();
    let mut out = Vec::new();
    let mut next_id = MENU_SHARE_BASE;
    let mut push = |glyph: &'static str, label: String, kind: ShareKind, sep_before: bool| {
        if next_id <= MENU_SHARE_MAX {
            out.push(ShareEntry { id: next_id, glyph, label, kind, sep_before });
            next_id += 1;
        }
    };

    push(
        "\u{E72D}",
        t!("Системный обмен", "Windows Share", ar: "Windows Share", ja: "Windows 共有", pt: "Compartilhar do Windows", zh: "系统分享", es: "Compartir de Windows", de: "Windows-Freigabe", fr: "Partage Windows", tr: "Windows Paylaşımı", tw: "系統分享", ko: "Windows 공유", uk: "Системний обмін", pl: "Udostępnianie Windows").into(),
        ShareKind::SystemShare,
        false,
    );

    if !paths.is_empty() && paths.iter().all(|p| p.is_file()) {
        if let Some(tg) = detect_telegram() { push("\u{E724}", "Telegram".into(), ShareKind::Telegram(tg), false); }
    }
    if let Some(ls) = detect_localsend() { push("\u{E701}", "LocalSend".into(), ShareKind::LocalSend(ls), false); }

    let mut first_custom = true;
    for target in cfg.targets {
        if !ext_matches(&target.exts, paths) { continue; }
        push("\u{E8A7}", target.label.clone(), ShareKind::Custom(target), first_custom);
        first_custom = false;
    }
    push(
        "\u{E713}",
        t!("Изменить…", "Edit…", ar: "تحرير…", ja: "編集…", pt: "Editar…", zh: "编辑…", es: "Editar…", de: "Bearbeiten…", fr: "Modifier…", tr: "Düzenle…", tw: "編輯…", ko: "편집…", uk: "Змінити…", pl: "Edytuj…").into(),
        ShareKind::OpenConfig,
        true,
    );
    out
}

pub unsafe fn append_submenu(parent_menu: HMENU, paths: &[PathBuf]) -> Vec<ShareEntry> {
    let entries = build_entries(paths);
    if entries.is_empty() { return entries; }
    let sub = unsafe { CreatePopupMenu() };
    for e in &entries {
        if e.sep_before { unsafe { menu::sep(sub) }; }
        unsafe { menu::item(sub, e.id as usize, e.glyph, &e.label, false) };
    }
    let lbl = t!("Поделиться", "Share", ar: "مشاركة", ja: "共有", pt: "Compartilhar", zh: "分享", es: "Compartir", de: "Teilen", fr: "Partager", tr: "Paylaş", tw: "分享", ko: "공유", uk: "Поділитися", pl: "Udostępnij");
    unsafe { menu::submenu(parent_menu, "\u{E72D}", lbl, sub) };
    entries
}

pub fn is_share_id(id: u32) -> bool { (MENU_SHARE_BASE..=MENU_SHARE_MAX).contains(&id) }

/// Invoke the same Windows command used by Explorer's "Send to My Phone".
pub fn send_to_phone(h: HWND, paths: &[PathBuf]) {
    let child = winrust_common::launch::own().arg("--phone-send").arg((h as isize).to_string()).args(paths).stderr(std::process::Stdio::piped()).spawn();
    match child {
        Ok(child) => {
            let token = child.id();
            smooth_platform::phone::signal_transfer(smooth_platform::phone::TRANSFER_START, token);
            let owner = h as isize;
            std::thread::spawn(move || {
                let output = child.wait_with_output();
                if output.as_ref().is_ok_and(|out| out.status.success()) {
                    smooth_platform::phone::signal_transfer(smooth_platform::phone::TRANSFER_HANDED_OFF, token);
                } else {
                    smooth_platform::phone::signal_transfer(smooth_platform::phone::TRANSFER_FAILED, token);
                    let detail = output.ok().map(|out| String::from_utf8_lossy(&out.stderr).trim().to_owned()).filter(|s| !s.is_empty());
                    let message = match detail { Some(s) => format!("Windows couldn't send the file to your phone.\n\n{s}"), None => "Windows couldn't send the file to your phone. Check Phone Link and try again.".into() };
                    unsafe {
                        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK};
                        MessageBoxW(owner as HWND, w(&message).as_ptr(), w("Smooth Meridian").as_ptr(), MB_OK | MB_ICONWARNING);
                    }
                }
            });
        }
        Err(e) => warn(h, &format!("Couldn't start phone sharing: {e}")),
    }
}

/// Separate process entry point: Windows shell extensions can fail without
/// closing the Explorer window that requested the transfer.
pub(crate) fn phone_worker(h: HWND, paths: &[PathBuf]) -> Result<(), String> {
    if paths.is_empty() { return Err("No files selected.".into()); }
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, ShowWindow, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, WINDOW_STYLE, WS_POPUP};
        windows::Win32::System::Ole::OleInitialize(None).map_err(|e| format!("Initialize Windows: {}", e.message()))?;
        let window = CreateWindowExW(WINDOW_EX_STYLE(WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0), windows::core::w!("STATIC"), windows::core::w!(""), WINDOW_STYLE(WS_POPUP.0), -32000, -32000, 1, 1, None, None, None, None)
            .map_err(|e| format!("Create sharing window: {}", e.message()))?;
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let result = system::send_to_phone(window.0, paths);
        let _ = DestroyWindow(window);
        let _ = h; // parent is used for reporting, while the command gets a window in its own process
        result
    }
}

/// Open the Windows share sheet, where Phone Link can receive the selected files.
pub fn windows_share(h: HWND, paths: &[PathBuf]) {
    if let Err(e) = show_system_share(h, paths) {
        let msg = tf!("Не удалось открыть системный обмен: {}", "Couldn't open Windows Share: {}", ar: "تعذر فتح Windows Share: {}", ja: "Windows 共有を開けませんでした: {}", pt: "Não foi possível abrir o Compartilhamento do Windows: {}", zh: "无法打开系统分享面板：{}", es: "No se pudo abrir Compartir de Windows: {}", de: "Windows-Freigabe konnte nicht geöffnet werden: {}", fr: "Impossible d’ouvrir le partage Windows : {}", tr: "Windows Paylaşımı açılamadı: {}", tw: "無法開啟系統分享面板：{}", ko: "Windows 공유를 열 수 없습니다: {}", uk: "Не вдалося відкрити системний обмін: {}", pl: "Nie udało się otworzyć Udostępniania Windows: {}", e);
        warn(h, &msg);
    }
}

pub fn execute(h: HWND, id: u32, entries: &[ShareEntry], paths: &[PathBuf]) -> bool {
    let Some(entry) = entries.iter().find(|e| e.id == id) else { return false };
    match &entry.kind {
        ShareKind::SystemShare => windows_share(h, paths),
        ShareKind::Telegram(exe) => {
            let mut cmd = Command::new(exe);
            cmd.arg("-sendpath");
            for p in paths { cmd.arg(p); }
            if let Some(dir) = exe.parent() { cmd.current_dir(dir); }
            let _ = cmd.spawn();
        }
        ShareKind::LocalSend(exe) => {
            let mut cmd = Command::new(exe);
            for p in paths { cmd.arg(p); }
            let _ = cmd.spawn();
        }
        ShareKind::Custom(target) => {
            let args = expand_placeholders(&target.args, paths, is_batch_target(&target.exe));
            let cwd = paths.first().and_then(|p| p.parent()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let (verb_w, exe_w, args_w, cwd_w) = (w("open"), w(&target.exe), w(&args), w(&cwd));
            unsafe {
                ShellExecuteW(
                    h, verb_w.as_ptr(), exe_w.as_ptr(),
                    if args.is_empty() { ptr::null() } else { args_w.as_ptr() },
                    if cwd.is_empty() { ptr::null() } else { cwd_w.as_ptr() },
                    SW_SHOWNORMAL,
                );
            }
        }
        ShareKind::OpenConfig => open_config_file(h),
    }
    true
}

