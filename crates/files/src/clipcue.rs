//! The files waiting on the clipboard to be pasted (#681): a cut file shows a dimmed icon (like Explorer), a copied one a thin
//! accent outline. The set is read again whenever the clipboard changes; the rows ask it while they are drawn, so the cue
//! also comes back after going to another folder and back.
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use std::{cell::Cell, collections::HashSet};

pub const NONE: u8 = 0;
pub const COPY: u8 = 1;
pub const CUT: u8 = 2;

thread_local! {
    static CLIP: RefCell<(HashSet<String>, bool)> = RefCell::new((HashSet::new(), false)); // normalised paths, cut?
}

/// A path as it is compared: lower case, one kind of slash, no `\\?\` prefix and no trailing slash.
pub fn key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    let s = s.strip_prefix("\\\\?\\").unwrap_or(&s);
    if s.len() > 3 { s.trim_end_matches('\\').to_string() } else { s.to_string() }
}

/// NONE, COPY or CUT for a file: is it one of the files on the clipboard?
pub fn state(p: &Path) -> u8 {
    CLIP.with_borrow(|(set, cut)| if set.is_empty() || !set.contains(&key(p)) { NONE } else if *cut { CUT } else { COPY })
}

pub fn any() -> bool { CLIP.with_borrow(|(set, _)| !set.is_empty()) }

/// Starts listening to the clipboard for this window.
pub unsafe fn listen(h: HWND) {
    windows_sys::Win32::System::DataExchange::AddClipboardFormatListener(h);
    PostMessageW(h, wm::WM_CLIPCUE, 0, 0); // once the window is there: another program may take its time to tell
}

/// The window closes and the program ends. Files it has put on the clipboard stay there, as in Explorer: until now the
/// clipboard only had a pointer to them in this program.
pub unsafe fn leave(h: HWND) {
    windows_sys::Win32::System::DataExchange::RemoveClipboardFormatListener(h);
    let _ = sh::when_free(|| windows::Win32::System::Ole::OleFlushClipboard()); // does nothing if they are someone else's
}

/// Takes the files on the clipboard and repaints the list when the cue changed.
pub unsafe fn refresh() { read(0); }

unsafe fn read(tries: u32) {
    let files = windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable(15 /* CF_HDROP */) != 0;
    match sh::clip_sure().filter(|_| files) {
        Some((paths, cut)) => show(&paths, cut),
        // another program has it open just now (the clipboard history reads every change): that is not "no files"
        None if files && tries < 40 => again(tries + 1),
        None => show(&[], false),
    }
}

/// Reads it once more in a moment, without waiting for it here.
unsafe fn again(tries: u32) {
    const AGAIN: usize = 0x5D08;
    thread_local!(static TRIES: Cell<u32> = const { Cell::new(0) });
    unsafe extern "system" fn step(list: HWND, _: u32, id: usize, _: u32) {
        KillTimer(list, id);
        read(TRIES.get());
    }
    TRIES.set(tries);
    let list = ST.with_borrow(|st| st.list);
    if !list.is_null() { SetTimer(list, AGAIN, 25, Some(step)); }
}

/// These files are on the clipboard now. After a copy or a cut of our own it is known without reading it.
pub unsafe fn show(paths: &[PathBuf], cut: bool) {
    let set: HashSet<String> = paths.iter().map(|p| key(p)).collect();
    let cut = cut && !set.is_empty();
    let changed = CLIP.with_borrow_mut(|c| if *c != (set.clone(), cut) { *c = (set, cut); true } else { false });
    if !changed { return; }
    let list = ST.with_borrow(|st| st.list);
    if list.is_null() { return; }
    if desk() { desk_alpha::request_render(list); } else { InvalidateRect(list, ptr::null(), 0); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_case_slashes_prefix_and_trailing_slash() {
        assert_eq!(key(Path::new(r"C:\Users\Bob\A.TXT")), key(Path::new("c:/users/bob/a.txt")));
        assert_eq!(key(Path::new(r"\\?\C:\Dir\")), key(Path::new(r"c:\dir")));
        assert_eq!(key(Path::new(r"C:\")), r"c:\");
        assert_ne!(key(Path::new(r"C:\a")), key(Path::new(r"C:\ab")));
    }

    #[test]
    fn state_follows_the_set_and_the_cut_flag() {
        CLIP.with_borrow_mut(|c| *c = ([key(Path::new(r"C:\x\a.txt"))].into_iter().collect(), true));
        assert_eq!(state(Path::new(r"c:\X\A.txt")), CUT);
        assert_eq!(state(Path::new(r"C:\x\b.txt")), NONE);
        CLIP.with_borrow_mut(|c| c.1 = false);
        assert_eq!(state(Path::new(r"C:\x\a.txt")), COPY);
        CLIP.with_borrow_mut(|c| *c = (HashSet::new(), false));
        assert_eq!(state(Path::new(r"C:\x\a.txt")), NONE);
    }
}
