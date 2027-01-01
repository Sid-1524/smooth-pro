//! Native Windows 11 Share Sheet (ModernSharing COM + IOleWindow site).
use std::{mem::size_of, path::PathBuf, ptr};
use windows_sys::Win32::Foundation::HWND;
use winrust_common::t;
use crate::sh;

pub(super) fn show_system_share(h: HWND, paths: &[PathBuf]) -> std::result::Result<(), String> {
    use windows::{
        Win32::{
            Foundation::{E_NOINTERFACE, E_POINTER, HWND as WinHwnd, POINT},
            System::{Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IServiceProvider, IServiceProvider_Impl}, Ole::{IObjectWithSite, IOleWindow, IOleWindow_Impl}},
            UI::{
                Shell::{CMF_NORMAL, CMIC_MASK_PTINVOKE, CMINVOKECOMMANDINFO, CMINVOKECOMMANDINFOEX, IContextMenu, IShellExtInit},
                WindowsAndMessaging::{CreatePopupMenu, DestroyMenu, GetCursorPos, GetMenuItemCount, GetMenuItemID, SW_SHOWNORMAL, SetForegroundWindow},
            },
        },
        core::{GUID, IUnknown, IUnknownImpl, Interface, PCSTR, Result as WinResult, implement},
    };

    #[implement(IOleWindow, IServiceProvider)]
    struct ShareSite(WinHwnd);
    impl IOleWindow_Impl for ShareSite_Impl {
        fn GetWindow(&self) -> WinResult<WinHwnd> { Ok(self.0) }
        fn ContextSensitiveHelp(&self, _: windows_core::BOOL) -> WinResult<()> { Ok(()) }
    }
    impl IServiceProvider_Impl for ShareSite_Impl {
        fn QueryService(&self, _: *const GUID, riid: *const GUID, ppv: *mut *mut std::ffi::c_void) -> WinResult<()> {
            unsafe {
                if ppv.is_null() { return Err(E_POINTER.into()); }
                *ppv = ptr::null_mut();
                if !riid.is_null() && *riid == IOleWindow::IID {
                    let w: IOleWindow = self.to_interface();
                    *ppv = w.into_raw();
                    return Ok(());
                }
                Err(E_NOINTERFACE.into())
            }
        }
    }

    const CLSID_MODERN_SHARING: GUID = GUID::from_u128(0xe2bf9676_5f8f_435c_97eb_11607a5bedf7);
    unsafe {
        let data = sh::data_object_for(h, paths).map_err(|e| e.message())?;
        let cm: IContextMenu = CoCreateInstance(&CLSID_MODERN_SHARING, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message())?;
        let ows = cm.cast::<IObjectWithSite>().ok();
        if let Some(ref s) = ows {
            let site: IUnknown = ShareSite(WinHwnd(h)).into();
            let _ = s.SetSite(&site);
        }
        let res = (|| -> std::result::Result<(), String> {
            let init: IShellExtInit = cm.cast().map_err(|e| e.message())?;
            init.Initialize(None, &data, None).map_err(|e| e.message())?;
            let menu = CreatePopupMenu().map_err(|e| e.message())?;
            let q = cm.QueryContextMenu(menu, 0, 1, 16, CMF_NORMAL);
            if q.is_err() || GetMenuItemCount(Some(menu)) <= 0 {
                let _ = DestroyMenu(menu);
                return Err(t!("Системный обмен недоступен для выбранных элементов", "Windows Share is not available for this selection", ar: "Windows Share غير متاح لهذا التحديد", ja: "この選択では Windows 共有を利用できません", pt: "O Compartilhamento do Windows não está disponível para esta seleção", zh: "当前所选项目不支持系统分享", es: "Compartir de Windows no está disponible para esta selección", de: "Windows-Freigabe ist für diese Auswahl nicht verfügbar", fr: "Le partage Windows n’est pas disponible pour cette sélection", tr: "Windows Paylaşımı bu seçim için kullanılamıyor", tw: "目前所選項目不支援系統分享", ko: "이 선택 항목에서는 Windows 공유를 사용할 수 없습니다", uk: "Системний обмін недоступний для вибраних елементів", pl: "Udostępnianie Windows nie jest dostępne dla tego zaznaczenia").into());
            }
            let cmd_offset = (0..GetMenuItemCount(Some(menu)))
                .map(|i| GetMenuItemID(menu, i))
                .find(|id| (1..=16).contains(id))
                .map_or(0, |id| (id - 1) as usize);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(WinHwnd(h));
            let ci = CMINVOKECOMMANDINFOEX {
                cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                fMask: CMIC_MASK_PTINVOKE,
                hwnd: WinHwnd(h),
                lpVerb: PCSTR(cmd_offset as *const u8),
                nShow: SW_SHOWNORMAL.0,
                ptInvoke: pt,
                ..Default::default()
            };
            let inv = cm.InvokeCommand(&ci as *const _ as *const CMINVOKECOMMANDINFO);
            let _ = DestroyMenu(menu);
            inv.map_err(|e| e.message())
        })();
        if let Some(s) = ows { let _ = s.SetSite(None); }
        res
    }
}

/// Windows' built-in Explorer command for Phone Link. Use the selected shell
/// items directly rather than copying files into the phone's mounted storage.
fn phone_command(h: HWND, paths: &[PathBuf]) -> windows::core::Result<(windows::Win32::UI::Shell::IExplorerCommand, windows::Win32::UI::Shell::IShellItemArray)> {
    use windows::{core::GUID, Win32::{System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER}, UI::Shell::{IExplorerCommand, IShellItemArray, SHCreateShellItemArrayFromDataObject}}};
    const SEND_TO_PHONE: GUID = GUID::from_u128(0x2f788d0f_1317_441b_86d2_4725301bd49d);
    unsafe {
        let data = sh::data_object_for(h, paths)?;
        let items: IShellItemArray = SHCreateShellItemArrayFromDataObject(&data)?;
        let command: IExplorerCommand = CoCreateInstance(&SEND_TO_PHONE, None, CLSCTX_INPROC_SERVER)?;
        Ok((command, items))
    }
}

pub(super) fn send_to_phone(h: HWND, paths: &[PathBuf]) -> std::result::Result<(), String> {
    use windows::{core::Interface, Win32::{Foundation::{E_NOINTERFACE, HWND as WinHwnd}, System::{Com::{IBindCtx, IServiceProvider, IServiceProvider_Impl, StructuredStorage::IPropertyBag}, Ole::{IObjectWithSite, IOleWindow, IOleWindow_Impl}}, UI::Shell::IInitializeCommand}};
    use windows::core::{GUID, IUnknown, IUnknownImpl, Result as WinResult, implement};
    #[implement(IOleWindow, IServiceProvider)]
    struct PhoneSite(WinHwnd);
    impl IOleWindow_Impl for PhoneSite_Impl {
        fn GetWindow(&self) -> WinResult<WinHwnd> { Ok(self.0) }
        fn ContextSensitiveHelp(&self, _: windows_core::BOOL) -> WinResult<()> { Ok(()) }
    }
    impl IServiceProvider_Impl for PhoneSite_Impl {
        fn QueryService(&self, _: *const GUID, riid: *const GUID, out: *mut *mut std::ffi::c_void) -> WinResult<()> {
            unsafe {
                if out.is_null() { return Err(windows::Win32::Foundation::E_POINTER.into()); }
                *out = ptr::null_mut();
                if !riid.is_null() && *riid == IOleWindow::IID {
                    let window: IOleWindow = self.to_interface();
                    *out = window.into_raw();
                    return Ok(());
                }
                Err(E_NOINTERFACE.into())
            }
        }
    }
    let (command, items) = phone_command(h, paths).map_err(|e| format!("Prepare selection: {} ({:#010x})", e.message(), e.code().0 as u32))?;
    unsafe {
        // Explorer initializes this command before giving it a site. Calling
        // SetSite on the raw object crashes the Windows extension.
        command.cast::<IInitializeCommand>().map_err(|e| format!("Command interface: {} ({:#010x})", e.message(), e.code().0 as u32))?
            .Initialize(windows::core::w!("Windows.SendToMyPhone"), None::<&IPropertyBag>)
            .map_err(|e| format!("Initialize: {} ({:#010x})", e.message(), e.code().0 as u32))?;
        let site = command.cast::<IObjectWithSite>().ok();
        if let Some(s) = &site {
            let window: IUnknown = PhoneSite(WinHwnd(h)).into();
            s.SetSite(&window).map_err(|e| format!("Attach window: {} ({:#010x})", e.message(), e.code().0 as u32))?;
        }
        let result = command.Invoke(&items, None::<&IBindCtx>).map_err(|e| format!("Send command: {} ({:#010x})", e.message(), e.code().0 as u32));
        if result.is_ok() {
            // The shell command can start the Phone Link handoff asynchronously.
            // Keep its COM site and owner alive while dispatching its callbacks.
            use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE};
            let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while std::time::Instant::now() < until {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        if let Some(s) = site { let _ = s.SetSite(None); }
        result
    }
}

#[cfg(test)]
mod phone_tests {
    #[test]
    #[ignore = "requires the Windows 11 Send to My Phone shell command"]
    fn windows_phone_command_accepts_a_file_selection() {
        use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap(); }
        let file = std::env::current_exe().unwrap();
        let (command, items) = super::phone_command(std::ptr::null_mut(), &[file]).expect("Windows phone command and shell selection");
        assert_eq!(unsafe { items.GetCount().unwrap() }, 1);
        use windows::core::Interface;
        let init = command.cast::<windows::Win32::UI::Shell::IInitializeCommand>().expect("initialization interface");
        unsafe { init.Initialize(windows::core::w!("Windows.SendToMyPhone"), None::<&windows::Win32::System::Com::StructuredStorage::IPropertyBag>).expect("initialize command"); }
        let site = command.cast::<windows::Win32::System::Ole::IObjectWithSite>().expect("site interface");
        unsafe { site.SetSite(None::<&windows::core::IUnknown>).expect("set command site"); }
        assert_eq!(unsafe { command.GetState(&items, true).unwrap() }, 0);
        let title = unsafe { command.GetTitle(&items).unwrap() };
        let title_text = unsafe { title.to_string().unwrap() };
        unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(title.0.cast())); }
        assert!(!title_text.is_empty());
        drop((command, items));
        unsafe { CoUninitialize(); }
    }
}
