//! The box a name is typed in, in the details list: as wide as the name and growing with it, where the name stood
//! before, with a thin accent line round it and the selection in the accent colour. The edit control does all the
//! work; only its picture is ours, because Windows gives the selection of an edit no colour of its own.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::cell::Cell;
use thumb_rename::{EDIT_RECT, EDIT_ROW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, VK_DOWN, VK_ESCAPE, VK_PRIOR, VK_RETURN};

const EM_POSFROMCHAR: u32 = 0x00D6;
const EM_GETCARETINDEX_: u32 = 0x1512;
const EM_UNDO_: u32 = 0x00C7;
const ROOM: i32 = 48; // the edit goes on unseen after the text, so that it never scrolls before the box has grown

thread_local! {
    static RIGHT: Cell<i32> = const { Cell::new(0) }; // as far as the box may grow
    static OWN: Cell<i32> = const { Cell::new(0) }; // what the edit leaves free before the text
    static SEEN: Cell<i32> = const { Cell::new(0) }; // how much of the edit is seen
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// A name is being edited in the details list of a folder window.
fn here() -> bool { EDIT_ROW.get() >= 0 && !desk() }

/// The box as it is drawn, round the edit control at `er`.
pub(super) fn frame(er: RECT) -> RECT { rc(er.left - sc(4), er.top - sc(3), er.left + SEEN.get() + sc(2), er.bottom + sc(3)) }

pub(super) unsafe fn draw_frame(dc: HDC, er: RECT) {
    let (r, line) = (frame(er), sc(1).max(1));
    fill(dc, r, pal().accent, sc(6));
    fill(dc, rc(r.left + line, r.top + line, r.right - line, r.bottom - line), pill(), sc(6) - line);
}

/// Where the edit control goes: its text exactly where the name `text` was drawn, from `left`, in the row `top..bottom`.
pub(super) unsafe fn place(list: HWND, text: &[u16], left: i32, own: i32, right: i32, top: i32, bottom: i32) -> RECT {
    RIGHT.set(right);
    OWN.set(own);
    let (w, h, sides) = measure(list, text);
    let y = (top + bottom - h) / 2;
    let er = rc(left - own, y, width(left - own, w), y + h);
    SEEN.set(seen(er, w, sides));
    er
}

/// The line stands as far behind the caret after the last letter as before the first; `sides`: what those two leave free themselves.
fn seen(er: RECT, text: i32, sides: (i32, i32)) -> i32 { (2 * OWN.get() + text + sides.0 - sides.1 + sc(3)).max(sc(20)).min(er.right - er.left) }

/// Leaves of the edit only what is seen.
pub(super) unsafe fn cut(edit: HWND) {
    let er = EDIT_RECT.get();
    SetWindowRgn(edit, CreateRectRgn(0, 0, SEEN.get(), er.bottom - er.top), 0);
}

fn width(left: i32, text: i32) -> i32 { (left + text + sc(ROOM)).min(RIGHT.get()).max(left + sc(40)) }

unsafe fn measure(h: HWND, text: &[u16]) -> (i32, i32, (i32, i32)) {
    let dc = GetDC(h);
    let old = SelectObject(dc, list_fonts().0 as HGDIOBJ);
    let mut tm: TEXTMETRICW = std::mem::zeroed();
    GetTextMetricsW(dc, &mut tm);
    let (w, sides) = (extent(dc, text), paint::bearings(dc, text));
    SelectObject(dc, old);
    ReleaseDC(h, dc);
    (w, tm.tmHeight, sides)
}

unsafe fn extent(dc: HDC, text: &[u16]) -> i32 {
    let mut s = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut s);
    s.cx
}

unsafe fn typed(edit: HWND) -> Vec<u16> {
    let mut b = vec![0u16; GetWindowTextLengthW(edit).max(0) as usize + 1];
    let n = GetWindowTextW(edit, b.as_mut_ptr(), b.len() as i32).max(0) as usize;
    b.truncate(n);
    b
}

unsafe fn selection(edit: HWND) -> (usize, usize) {
    let (mut a, mut b) = (0u32, 0u32);
    SendMessageW(edit, EM_GETSEL, &mut a as *mut u32 as usize, &mut b as *mut u32 as isize);
    (a as usize, b as usize)
}

/// Left edge of letter `i`, which has to exist.
unsafe fn letter(edit: HWND, i: usize) -> i32 { SendMessageW(edit, EM_POSFROMCHAR, i, 0) as i16 as i32 }

/// As wide as what is typed.
unsafe fn fit(edit: HWND) {
    let (text, was) = (typed(edit), EDIT_RECT.get());
    let (w, _, sides) = measure(edit, &text);
    let now = RECT { right: width(was.left, w), ..was };
    let (old, new) = (frame(was), seen(now, w, sides));
    if now.right != was.right || new != SEEN.get() {
        EDIT_RECT.set(now);
        SEEN.set(new);
        cut(edit);
        SetWindowPos(edit, ptr::null_mut(), now.left, now.top, now.right - now.left, now.bottom - now.top, SWP_NOZORDER | SWP_NOACTIVATE);
        let list = GetParent(edit);
        let (a, b) = (old, frame(now));
        InvalidateRect(list, &rc(a.left, a.top, a.right.max(b.right), a.bottom), 0);
        UpdateWindow(list);
    }
    // it had scrolled before there was room for all of it
    let mut inner: RECT = std::mem::zeroed();
    SendMessageW(edit, EM_GETRECT, 0, &mut inner as *mut _ as isize);
    if !text.is_empty() && letter(edit, 0) < inner.left && w < now.right - now.left {
        let (a, b) = selection(edit);
        SendMessageW(edit, EM_SETSEL, 0, 0);
        SendMessageW(edit, EM_SCROLLCARET, 0, 0);
        SendMessageW(edit, EM_SETSEL, a, b as isize);
    }
}

/// Scripts whose letters join or run the other way are left to Windows.
fn plain(text: &[u16]) -> bool { !text.iter().any(|c| matches!(c, 0x0590..=0x109F | 0x1780..=0x17FF | 0xFB1D..=0xFEFC)) }

unsafe fn paint(edit: HWND, text: &[u16]) {
    thread_local!(static FRAME: winrust_common::backbuf::BackBuffer = const { winrust_common::backbuf::BackBuffer::new() });
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(edit, &mut ps);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(edit, &mut cr);
    let dc = FRAME.with(|f| f.get(wdc, cr.right, cr.bottom));
    if !dc.is_null() {
        fill_rect_solid(dc, &cr, pill());
        let old = SelectObject(dc, list_fonts().0 as HGDIOBJ);
        let x = if text.is_empty() { 0 } else { letter(edit, 0) };
        let (a, b) = selection(edit);
        if a < b && b <= text.len() {
            let to = if b == text.len() { x + extent(dc, text) } else { letter(edit, b) };
            fill(dc, rc(letter(edit, a), 0, to, cr.bottom), mix(pill(), pal().accent, 0.45), sc(3));
        }
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, pal().text);
        TextOutW(dc, x, 0, text.as_ptr(), text.len() as i32);
        SelectObject(dc, old);
        BitBlt(wdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    }
    EndPaint(edit, &ps);
}

/// The accent line round the box of the other views, in place of the black one.
unsafe fn line(edit: HWND) {
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(edit, &mut r);
    let dc = GetWindowDC(edit);
    let prev = SetDCBrushColor(dc, pal().accent);
    FrameRect(dc, &rc(0, 0, r.right - r.left, r.bottom - r.top), GetStockObject(DC_BRUSH) as HBRUSH);
    SetDCBrushColor(dc, prev);
    ReleaseDC(edit, dc);
}

/// Messages after which the edit paints at once, without a WM_PAINT.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Draws { Not, Selection, Text }

fn draws(m: u32, wp: WPARAM) -> Draws {
    match m {
        WM_KEYDOWN if (VK_PRIOR as usize..=VK_DOWN as usize).contains(&wp) => Draws::Selection, // Page Up to the arrows
        WM_KEYDOWN | WM_CHAR if wp != VK_RETURN as usize && wp != VK_ESCAPE as usize => Draws::Text, // those two end it
        WM_MOUSEMOVE if wp & 1 != 0 => Draws::Selection,
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | EM_SETSEL => Draws::Selection,
        WM_TIMER | WM_PASTE | WM_CUT | WM_CLEAR | WM_UNDO | WM_SETTEXT | WM_IME_CHAR | WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION
        | EM_REPLACESEL | EM_UNDO_ | WM_SETFOCUS | WM_ENABLE => Draws::Text,
        _ => Draws::Not,
    }
}

/// The caret where the edit has it: it does not move it while its drawing is off.
unsafe fn caret(edit: HWND) {
    let (text, i) = (typed(edit), SendMessageW(edit, EM_GETCARETINDEX_, 0, 0) as usize);
    if GetFocus() != edit || text.is_empty() { return; }
    SetCaretPos(if i < text.len() { letter(edit, i) } else { letter(edit, 0) + measure(edit, &text).0 }, 0);
}

/// Hands a message to the edit control's own procedure, and sees to its looks.
pub(crate) unsafe fn message(edit: HWND, m: u32, wp: WPARAM, own: &dyn Fn(u32, WPARAM, LPARAM) -> LRESULT, lp: LPARAM) -> LRESULT {
    if !here() {
        let r = own(m, wp, lp);
        if m == WM_NCPAINT && !desk() && GetWindowLongPtrW(edit, GWL_STYLE) & WS_BORDER as isize != 0 { line(edit); }
        return r;
    }
    match m {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let text = typed(edit);
            if !plain(&text) { return own(m, wp, lp); }
            paint(edit, &text);
            return 0;
        }
        _ => {}
    }
    let how = if QUIET.get() || GetWindowLongPtrW(edit, GWL_STYLE) & WS_VISIBLE as isize == 0 { Draws::Not } else { draws(m, wp) };
    if how == Draws::Not { return own(m, wp, lp); }
    // Windows' colour of the selection is never seen. Not while the text changes: with its drawing off the edit does not
    // tell the list of a change, and the new name would be lost.
    let hold = how == Draws::Selection;
    QUIET.set(true);
    if hold { own(WM_SETREDRAW, 0, 0); }
    let r = own(m, wp, lp);
    if IsWindow(edit) != 0 {
        if hold { own(WM_SETREDRAW, 1, 0); }
        if here() {
            fit(edit);
            if hold { caret(edit); }
            InvalidateRect(edit, ptr::null(), 0);
            UpdateWindow(edit);
        }
    }
    QUIET.set(false);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_scripts_are_left_to_windows() {
        let t = |s: &str| plain(&s.encode_utf16().collect::<Vec<_>>());
        assert!(t("smooth żółć 日本 😀.txt"));
        assert!(!t("مجلد") && !t("תיקייה") && !t("हिन्दी"));
    }

    #[test]
    fn keys_that_end_the_editing_are_left_alone() {
        assert_eq!([draws(WM_CHAR, 13), draws(WM_KEYDOWN, 27), draws(WM_MOUSEMOVE, 0)], [Draws::Not; 3]);
    }

    #[test]
    fn a_change_of_the_text_is_never_held_back() {
        assert_eq!([draws(WM_CHAR, 'a' as usize), draws(WM_KEYDOWN, 0x2E), draws(WM_PASTE, 0), draws(WM_CUT, 0)], [Draws::Text; 4]); // 2E: Delete
        assert_eq!([draws(WM_KEYDOWN, 0x25), draws(WM_MOUSEMOVE, 1), draws(EM_SETSEL, 0)], [Draws::Selection; 3]);
    }
}
