//! Standalone-shell workspaces. Windows hidden by us are journalled before any window is changed,
//! so the shell wrapper can restore them even if the bar exits unexpectedly.
use smooth_platform::{util, wins};
use std::{collections::HashSet, path::{Path, PathBuf}, time::{Duration, Instant}};
use windows::Win32::{Foundation::{CloseHandle, FILETIME}, System::Threading::{GetCurrentThreadId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION}, UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsWindow, IsWindowVisible, ShowWindow, ShowWindowAsync, SHOW_WINDOW_CMD, SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNA}};

/// A small, in-memory snapshot; no desktop pixels are written to disk.
pub fn preview(monitor: &util::Monitor) -> Option<std::rc::Rc<smooth_compose::Bitmap>> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::*;
    if monitor.w <= 0 || monitor.h <= 0 { return None; }
    let w = 320i32;
    let h = ((w as i64 * monitor.h as i64 / monitor.w as i64) as i32).clamp(1, 320);
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() { return None; }
        let pixels = snapshot(screen, (monitor.x, monitor.y, monitor.w, monitor.h), (w, h));
        ReleaseDC(null_mut(), screen);
        pixels.map(|p| smooth_compose::Bitmap::new(w as u32, h as u32, p))
    }
}

/// Copy and downsample a device context to opaque BGRA. The source can also be an off-screen test image.
unsafe fn snapshot(source: windows_sys::Win32::Graphics::Gdi::HDC, (x, y, sw, sh): (i32, i32, i32, i32), (w, h): (i32, i32)) -> Option<Vec<u8>> {
    use std::{mem::size_of, ptr::null_mut};
    use windows_sys::Win32::Graphics::Gdi::*;
    if source.is_null() || sw <= 0 || sh <= 0 || w <= 0 || h <= 0 { return None; }
    unsafe {
        let mem = CreateCompatibleDC(source);
        if mem.is_null() { return None; }
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(source, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() { DeleteObject(bmp); }
            DeleteDC(mem); return None;
        }
        let old = SelectObject(mem, bmp);
        // The default BLACKONWHITE mode ANDs discarded color pixels, producing dark rainbow streaks.
        // HALFTONE preserves color when shrinking; its brush origin must be reset after setting it.
        let mode = SetStretchBltMode(mem, HALFTONE);
        let origin = SetBrushOrgEx(mem, 0, 0, null_mut());
        let ok = !old.is_null() && mode != 0 && origin != 0
            && StretchBlt(mem, 0, 0, w, h, source, x, y, sw, sh, SRCCOPY | CAPTUREBLT) != 0
            && GdiFlush() != 0; // DIB memory cannot be read safely until GDI finishes drawing.
        let pixels = if ok {
            let mut pixels = std::slice::from_raw_parts(bits.cast::<u8>(), w as usize * h as usize * 4).to_vec();
            for px in pixels.chunks_exact_mut(4) { px[3] = 255; }
            Some(pixels)
        } else { None };
        if !old.is_null() { SelectObject(mem, old); }
        DeleteObject(bmp); DeleteDC(mem);
        pixels
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window { handle: isize, pid: u32, created: u64, minimized: bool, desktop: usize }

fn journal() -> PathBuf { util::data_dir().join("workspace-windows.txt") }

fn process_start(pid: u32) -> Option<u64> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut creation, mut exit, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let ok = GetProcessTimes(p, &mut creation, &mut exit, &mut kernel, &mut user).is_ok();
        let _ = CloseHandle(p);
        ok.then_some(((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64)
    }
}

fn valid(w: Window) -> bool {
    let h = util::hwnd(w.handle);
    let mut pid = 0;
    unsafe { if !IsWindow(Some(h)).as_bool() { return false; } GetWindowThreadProcessId(h, Some(&mut pid)); }
    pid == w.pid && process_start(pid) == Some(w.created)
}

fn visible(w: Window) -> bool { valid(w) && unsafe { IsWindowVisible(util::hwnd(w.handle)).as_bool() } }
fn set_visibility(w: Window, how: SHOW_WINDOW_CMD) -> bool {
    let h = util::hwnd(w.handle);
    unsafe {
        if GetWindowThreadProcessId(h, None) == GetCurrentThreadId() { let _ = ShowWindow(h, how); true }
        else { ShowWindowAsync(h, how).as_bool() }
    }
}
fn show(w: Window) {
    if valid(w) && !visible(w) {
        let _ = set_visibility(w, if w.minimized { SW_SHOWMINNOACTIVE } else { SW_SHOWNA });
    }
}

fn encode(windows: &[Window]) -> String {
    windows.iter().map(|w| format!("{} {} {} {} {}\n", w.handle, w.pid, w.created, u8::from(w.minimized), w.desktop)).collect()
}
fn decode(text: &str) -> Option<Vec<Window>> {
    text.lines().map(|line| {
        let mut v = line.split_whitespace();
        let w = Window { handle: v.next()?.parse().ok()?, pid: v.next()?.parse().ok()?, created: v.next()?.parse().ok()?, minimized: match v.next()? { "0" => false, "1" => true, _ => return None }, desktop: v.next()?.parse().ok()? };
        (v.next().is_none() && w.handle != 0 && w.pid != 0 && w.created != 0 && w.desktop < 2).then_some(w)
    }).collect()
}

fn save(path: &Path, windows: &[Window]) -> std::io::Result<()> {
    if windows.is_empty() {
        match std::fs::remove_file(path) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e) }
    } else {
        smooth_core::store::write_atomic(path, encode(windows).as_bytes())
    }
}

/// Restore only windows from the same processes that Smooth recorded. Leave the journal in place
/// if a still-existing window cannot yet be restored (for example, a hung application).
pub fn recover() {
    recover_at(&journal());
}
fn recover_at(path: &Path) {
    let Ok(text) = std::fs::read_to_string(path) else { return };
    let Some(windows) = decode(&text) else { return };
    // Queue the inverse even for a currently visible window: an earlier asynchronous hide may
    // still be waiting on that window's thread when the bar crashes.
    let failed: HashSet<_> = windows.iter().filter(|&&w| valid(w) && !set_visibility(w, if w.minimized { SW_SHOWMINNOACTIVE } else { SW_SHOWNA })).map(|w| (w.handle, w.pid)).collect();
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until && windows.iter().copied().any(|w| valid(w) && !visible(w)) { std::thread::sleep(Duration::from_millis(15)); }
    let pending: Vec<_> = windows.into_iter().filter(|&w| valid(w) && (!visible(w) || failed.contains(&(w.handle, w.pid)))).collect();
    let _ = save(path, &pending);
}

pub struct Workspaces { current: usize, hidden: Vec<Window>, focused: [isize; 2], blocked: bool, path: PathBuf }
impl Default for Workspaces {
    fn default() -> Self { Self { current: 0, hidden: Vec::new(), focused: [0; 2], blocked: false, path: journal() } }
}
impl Workspaces {
    /// Two independent spaces while Smooth is the standalone shell. A boundary swipe does nothing.
    pub fn switch(&mut self, right: bool, list: &[wins::Win]) -> std::io::Result<bool> {
        self.switch_excluding(right, list, std::process::id())
    }
    fn switch_excluding(&mut self, right: bool, list: &[wins::Win], self_pid: u32) -> std::io::Result<bool> {
        if self.blocked { return Err(std::io::Error::other("A previous workspace switch could not finish; restart Smooth to restore its windows")); }
        let target = if right { self.current.saturating_add(1) } else { self.current.saturating_sub(1) };
        if target >= 2 || target == self.current { return Ok(false); }
        // A background window may have been closed or brought forward by its application.
        self.hidden.retain(|&w| valid(w) && !visible(w));
        let active = unsafe { GetForegroundWindow().0 as isize };
        let mut seen: HashSet<_> = self.hidden.iter().map(|w| (w.handle, w.pid)).collect();
        let mut outgoing = Vec::new();
        for w in list {
            // A packaged app's reported owner can differ from the process owning its frame HWND.
            let pid = wins::pid(util::hwnd(w.hwnd));
            if pid == 0 || pid == self_pid || !seen.insert((w.hwnd, pid)) { continue; }
            if let Some(created) = process_start(pid) {
                let entry = Window { handle: w.hwnd, pid, created, minimized: w.minimized, desktop: self.current };
                if visible(entry) { outgoing.push(entry); }
            }
        }
        // Never hide a window unless the complete recovery list reached disk first.
        let mut pending = self.hidden.clone();
        pending.extend_from_slice(&outgoing);
        save(&self.path, &pending)?;
        self.focused[self.current] = active;
        for &w in &outgoing { let _ = set_visibility(w, SW_HIDE); }
        let deadline = Instant::now() + Duration::from_millis(200);
        while Instant::now() < deadline && outgoing.iter().any(|&w| visible(w)) { std::thread::sleep(Duration::from_millis(10)); }
        if outgoing.iter().any(|&w| visible(w)) {
            // Queue the inverse even for a window that has not processed SW_HIDE yet.
            for &w in &outgoing {
                if valid(w) { let _ = set_visibility(w, if w.minimized { SW_SHOWMINNOACTIVE } else { SW_SHOWNA }); }
            }
            self.blocked = true;
            return Err(std::io::Error::other("A window did not respond to the workspace switch"));
        }
        for &w in self.hidden.iter().filter(|w| w.desktop == target) { show(w); }
        let until = Instant::now() + Duration::from_millis(200);
        while Instant::now() < until && self.hidden.iter().any(|&w| w.desktop == target && valid(w) && !visible(w)) { std::thread::sleep(Duration::from_millis(10)); }
        if self.hidden.iter().any(|&w| w.desktop == target && valid(w) && !visible(w)) {
            // Bring everything back instead of leaving a window stranded on the target desktop.
            recover_at(&self.path);
            self.blocked = true;
            return Err(std::io::Error::other("A window could not be restored; restart Smooth before switching desktops again"));
        }
        self.hidden.retain(|&w| valid(w) && (w.desktop != target || !visible(w)));
        self.hidden.extend(outgoing);
        // If this update fails the previous journal is a safe superset.
        let _ = save(&self.path, &self.hidden);
        self.current = target;
        let focus = self.focused[target];
        if focus != 0 && self.hidden.iter().all(|w| w.handle != focus) && wins::exists(focus) { wins::activate(focus); }
        Ok(true)
    }
    /// Move a visible window to the other workspace, recording recovery before hiding it.
    pub fn move_window(&mut self, target: usize, win: &wins::Win) -> std::io::Result<bool> {
        self.move_window_excluding(target, win, std::process::id())
    }
    fn move_window_excluding(&mut self, target: usize, win: &wins::Win, self_pid: u32) -> std::io::Result<bool> {
        if self.blocked { return Err(std::io::Error::other("A previous workspace switch could not finish; restart Smooth to restore its windows")); }
        if !(1..=2).contains(&target) || target == self.current + 1 { return Ok(false); }
        let pid = wins::pid(util::hwnd(win.hwnd));
        if pid == 0 || pid == self_pid { return Ok(false); }
        let Some(created) = process_start(pid) else { return Ok(false) };
        let entry = Window { handle: win.hwnd, pid, created, minimized: win.minimized, desktop: target - 1 };
        if !visible(entry) { return Ok(false); }
        self.hidden.retain(|&w| valid(w) && !visible(w));
        if self.hidden.iter().any(|w| w.handle == entry.handle && w.pid == entry.pid) { return Ok(false); }
        let mut pending = self.hidden.clone();
        pending.push(entry);
        save(&self.path, &pending)?;
        let queued = set_visibility(entry, SW_HIDE);
        let until = Instant::now() + Duration::from_millis(200);
        while queued && Instant::now() < until && visible(entry) { std::thread::sleep(Duration::from_millis(10)); }
        if !queued || visible(entry) {
            if valid(entry) { let _ = set_visibility(entry, if entry.minimized { SW_SHOWMINNOACTIVE } else { SW_SHOWNA }); }
            self.blocked = true;
            return Err(std::io::Error::other("The window did not respond; restart Smooth to restore the workspace"));
        }
        self.hidden.push(entry);
        if self.focused[self.current] == entry.handle { self.focused[self.current] = 0; }
        Ok(true)
    }
    pub fn restore_all(&mut self) { recover_at(&self.path); self.hidden.clear(); }
    pub fn current(&self) -> usize { self.current + 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_downsampling_preserves_color_and_outputs_opaque_pixels() {
        use std::{mem::size_of, ptr::null_mut};
        use windows_sys::Win32::Graphics::Gdi::*;
        unsafe {
            let screen = GetDC(null_mut());
            assert!(!screen.is_null());
            let source = CreateCompatibleDC(screen);
            assert!(!source.is_null());
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 64, biHeight: -64, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null() && !bits.is_null());
            let words = std::slice::from_raw_parts_mut(bits.cast::<u32>(), 64 * 64);
            for (i, pixel) in words.iter_mut().enumerate() {
                // A fine red/green checkerboard: monochrome AND scaling turns this black.
                *pixel = if (i / 64 + i % 64) % 2 == 0 { 0x00ff0000 } else { 0x0000ff00 };
            }
            let old = SelectObject(source, bmp);
            assert!(!old.is_null());
            let pixels = snapshot(source, (0, 0, 64, 64), (16, 16)).expect("capture succeeds");
            assert!(pixels.chunks_exact(4).all(|p| p[3] == 255));
            let p = &pixels[(8 * 16 + 8) * 4..][..4];
            assert!(p[1] > 40 && p[2] > 40, "red and green survive downsampling: {p:?}");
            SelectObject(source, old);
            DeleteObject(bmp);
            DeleteDC(source);
            ReleaseDC(null_mut(), screen);
        }
    }
    #[test]
    fn recovery_journal_round_trips_and_rejects_malformed_entries() {
        let list = vec![Window { handle: 42, pid: 55, created: 1234, minimized: true, desktop: 1 }, Window { handle: 43, pid: 56, created: 1235, minimized: false, desktop: 0 }];
        assert_eq!(decode(&encode(&list)), Some(list));
        assert!(decode("42 55 1234 0 3\n").is_none());
        assert!(decode("42 55 1234 2 0\n").is_none());
        assert!(decode("42 55 1234 0 1 unexpected\n").is_none());
    }
    #[test]
    fn moving_a_window_journals_it_and_restores_it_on_the_target_desktop() {
        use windows::{core::w, Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE}};
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Smooth move test"), WS_POPUP | WS_VISIBLE, -30000, -30000, 100, 100, None, None, None, None).unwrap();
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("smooth-move-window-test-{pid}.txt"));
            let _ = std::fs::remove_file(&path);
            let win = wins::Win { hwnd: h.0 as isize, title: "test".into(), aumid: String::new(), exe: String::new(), pid, minimized: false, monitor: 0 };
            let mut spaces = Workspaces { path: path.clone(), ..Default::default() };
            assert!(!spaces.move_window_excluding(1, &win, 0).unwrap());
            assert!(spaces.move_window_excluding(2, &win, 0).unwrap());
            assert!(!IsWindowVisible(h).as_bool());
            let journal = decode(&std::fs::read_to_string(&path).unwrap()).unwrap();
            assert_eq!(journal.len(), 1);
            assert_eq!(journal[0].desktop, 1);
            recover_at(&path);
            assert!(IsWindowVisible(h).as_bool(), "recovery restores a moved window after a crash");
            assert!(spaces.move_window_excluding(2, &win, 0).unwrap());
            assert!(spaces.switch_excluding(true, &[], 0).unwrap());
            assert!(IsWindowVisible(h).as_bool());
            assert!(!path.exists());
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    fn moving_a_window_never_hides_it_if_the_journal_cannot_be_written() {
        use windows::{core::w, Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE}};
        unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Smooth move failure test"), WS_POPUP | WS_VISIBLE, -30000, -30000, 100, 100, None, None, None, None).unwrap();
            let pid = std::process::id();
            let file = std::env::temp_dir().join(format!("smooth-move-not-directory-{pid}.txt"));
            std::fs::write(&file, b"not a directory").unwrap();
            let win = wins::Win { hwnd: h.0 as isize, title: "test".into(), aumid: String::new(), exe: String::new(), pid, minimized: false, monitor: 0 };
            let mut spaces = Workspaces { path: file.join("journal"), ..Default::default() };
            assert!(spaces.move_window_excluding(2, &win, 0).is_err());
            assert!(IsWindowVisible(h).as_bool());
            std::fs::remove_file(file).unwrap();
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    fn switching_and_crash_recovery_restore_only_recorded_windows() {
        use windows::{core::w, Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE}};
        unsafe {
            // The test window is off screen and is the only window supplied to the workspace.
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Smooth workspace test"), WS_POPUP | WS_VISIBLE, -30000, -30000, 100, 100, None, None, None, None).unwrap();
            let id = h.0 as isize;
            let pid = std::process::id();
            let path = std::env::temp_dir().join(format!("smooth-workspace-test-{pid}.txt"));
            let _ = std::fs::remove_file(&path);
            let win = wins::Win { hwnd: id, title: "test".into(), aumid: String::new(), exe: String::new(), pid, minimized: false, monitor: 0 };
            let mut spaces = Workspaces { path: path.clone(), ..Default::default() };
            assert!(spaces.switch_excluding(true, &[win.clone()], 0).unwrap());
            assert!(!IsWindowVisible(h).as_bool());
            assert!(path.exists());
            spaces.focused[0] = 0;
            assert!(spaces.switch_excluding(false, &[], 0).unwrap());
            assert!(IsWindowVisible(h).as_bool());
            assert!(!path.exists());
            assert!(spaces.switch_excluding(true, &[win], 0).unwrap());
            assert!(!IsWindowVisible(h).as_bool());
            recover_at(&path);
            assert!(IsWindowVisible(h).as_bool());
            assert!(!path.exists());
            std::fs::write(&path, "not a directory").unwrap();
            let mut no_journal = Workspaces { path: path.join("journal"), ..Default::default() };
            let win = wins::Win { hwnd: id, title: "test".into(), aumid: String::new(), exe: String::new(), pid, minimized: false, monitor: 0 };
            assert!(no_journal.switch_excluding(true, &[win], 0).is_err());
            assert!(IsWindowVisible(h).as_bool(), "never hide without a recovery journal");
            std::fs::remove_file(path).unwrap();
            let _ = DestroyWindow(h);
        }
    }
    #[test]
    fn switching_works_with_a_window_on_another_message_thread() {
        use windows::{core::w, Win32::{Foundation::{LPARAM, WPARAM}, UI::WindowsAndMessaging::{CreateWindowExW, DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, MSG, WM_QUIT, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE}}};
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Smooth workspace test"), WS_POPUP | WS_VISIBLE, -30000, -30000, 100, 100, None, None, None, None).unwrap();
            tx.send((h.0 as isize, GetCurrentThreadId())).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
        });
        let (handle, tid) = rx.recv().unwrap();
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("smooth-workspace-thread-test-{pid}.txt"));
        let _ = std::fs::remove_file(&path);
        let win = wins::Win { hwnd: handle, title: "test".into(), aumid: String::new(), exe: String::new(), pid, minimized: false, monitor: 0 };
        let mut spaces = Workspaces { path: path.clone(), ..Default::default() };
        let result = spaces.switch_excluding(true, &[win], 0);
        let hidden = unsafe { !IsWindowVisible(util::hwnd(handle)).as_bool() };
        recover_at(&path);
        let restored = unsafe { IsWindowVisible(util::hwnd(handle)).as_bool() };
        unsafe { let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0)); }
        worker.join().unwrap();
        assert!(result.unwrap());
        assert!(hidden && restored);
        assert!(!path.exists());
    }
    #[test]
    fn recovery_reverses_a_hide_still_queued_on_a_window_thread() {
        use windows::{core::w, Win32::{Foundation::{LPARAM, WPARAM}, UI::WindowsAndMessaging::{CreateWindowExW, DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, MSG, WM_APP, WM_QUIT, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE}}};
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || unsafe {
            let h = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!("Smooth recovery test"), WS_POPUP | WS_VISIBLE, -30000, -30000, 100, 100, None, None, None, None).unwrap();
            ready_tx.send((h.0 as isize, GetCurrentThreadId())).unwrap();
            let _ = go_rx.recv();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == WM_APP + 13 { let _ = done_tx.send(()); }
                else { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
            }
        });
        let (handle, tid) = ready_rx.recv().unwrap();
        let pid = std::process::id();
        let entry = Window { handle, pid, created: process_start(pid).unwrap(), minimized: false, desktop: 0 };
        let path = std::env::temp_dir().join(format!("smooth-workspace-race-test-{pid}.txt"));
        let _ = std::fs::remove_file(&path);
        save(&path, &[entry]).unwrap();
        let queued = set_visibility(entry, SW_HIDE);
        recover_at(&path);
        let _ = go_tx.send(());
        unsafe { let _ = PostThreadMessageW(tid, WM_APP + 13, WPARAM(0), LPARAM(0)); }
        let processed = done_rx.recv_timeout(Duration::from_secs(5)).is_ok();
        let restored = visible(entry);
        unsafe { let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0)); }
        worker.join().unwrap();
        assert!(queued && processed && restored);
        assert!(!path.exists());
    }
}
