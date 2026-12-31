//! The details list on its way after the wheel was turned. The list itself can only stand at whole rows, so it goes to
//! its new place at once, and what was seen and what is seen there are put together into one picture, which slides
//! by pixels. The picture lives only as long as it moves.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use smooth_motion::{Animated, Spring};
use std::time::Instant;

pub(crate) const TIMER: usize = 0x534E;
const WAY: Spring = Spring::new(28.0, 1.0);
/// The last pixels would come one by one, each for another number of frames, which looks like a tremble.
const NEAR: f32 = 1.5;

/// Pixels of the list from `top` on, counted from its first row.
pub(crate) struct Picture { pub(crate) dc: HDC, bmp: HGDIOBJ, old: HGDIOBJ, top: i32, pub(crate) w: i32, pub(crate) h: i32 }
impl Picture {
    pub(crate) unsafe fn new(like: HDC, top: i32, w: i32, h: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(like);
        let bmp = CreateCompatibleBitmap(like, w, h) as HGDIOBJ;
        if dc.is_null() || bmp.is_null() {
            DeleteDC(dc);
            DeleteObject(bmp);
            return None;
        }
        Some(Self { dc, bmp, old: SelectObject(dc, bmp), top, w, h })
    }
}
impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
/// `shown` is where it is on the screen: until the next frame every paint, also that of a single row, keeps to it.
struct Slide { list: isize, at: Animated, shown: i32, all: Picture, head: i32 }
thread_local! {
    static NOW: RefCell<Option<Slide>> = const { RefCell::new(None) };
    static CARRY: Cell<f32> = const { Cell::new(0.0) };
}

/// What the picture has to cover: from where it is seen now to where it will rest.
fn span(at: i32, to: i32, view: i32) -> (i32, i32) { (at.min(to), at.max(to) + view) }

unsafe fn head_h(list: HWND) -> i32 {
    let hdr = SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND;
    let mut r: RECT = std::mem::zeroed();
    if !hdr.is_null() { GetClientRect(hdr, &mut r); }
    r.bottom
}
/// The rows as the list paints them now.
unsafe fn view(list: HWND, dc: HDC, head: i32, w: i32, h: i32, top: i32) -> Option<Picture> {
    let p = Picture::new(dc, top, w, head + h)?;
    fill_rect_solid(p.dc, &rc(0, 0, w, head + h), listbg());
    SendMessageW(list, WM_PRINTCLIENT, p.dc as usize, 0x4 /* PRF_CLIENT */);
    Some(p)
}

/// What is on the screen now, or what the list would paint where that is not up to date.
unsafe fn seen_now(list: HWND, dc: HDC, head: i32, w: i32, h: i32, top: i32) -> Option<Picture> {
    if GetUpdateRect(list, ptr::null_mut(), 0) != 0 { return view(list, dc, head, w, h, top); }
    let p = Picture::new(dc, top, w, head + h)?;
    BitBlt(p.dc, 0, 0, w, head + h, dc, 0, 0, SRCCOPY);
    Some(p)
}

/// `rows` further down, or up. False: this list has to do it by itself.
pub(crate) unsafe fn turn(list: HWND, rows: f32, row_h: i32) -> bool {
    if !winrust_common::motion::enabled() || row_h <= 0 { return false; }
    let want = rows + if CARRY.get() * rows > 0.0 { CARRY.get() } else { 0.0 };
    let whole = want.trunc() as i32;
    CARRY.set(want - whole as f32); // a touchpad gives less than a row at a time
    let from = SendMessageW(list, LVM_GETTOPINDEX, 0, 0) as i32;
    let last = (SendMessageW(list, LVM_GETITEMCOUNT, 0, 0) - SendMessageW(list, LVM_GETCOUNTPERPAGE, 0, 0)).max(0) as i32;
    let by = (from + whole).clamp(0, last.max(from)) - from;
    if by != 0 { around(list, row_h, || SendMessageW(list, LVM_SCROLL, 0, (by * row_h) as isize)); }
    true
}

/// Does `act`, which may take the list to other rows, and lets them slide there.
pub(crate) unsafe fn around(list: HWND, row_h: i32, act: impl FnOnce() -> LRESULT) -> LRESULT {
    let head = head_h(list);
    let mut cr: RECT = std::mem::zeroed();
    GetClientRect(list, &mut cr);
    let (w, h) = (cr.right, cr.bottom - head);
    if !winrust_common::motion::enabled() || row_h <= 0 || w <= 0 || h <= 0 || IsWindowVisible(list) == 0 { return act(); }
    let top = || SendMessageW(list, LVM_GETTOPINDEX, 0, 0) as i32 * row_h;
    let from = top();
    let dc = GetDC(list);
    let was = NOW.take().filter(|s| s.list == list as isize && s.all.w == w && s.head == head);
    let moving = was.is_some();
    let (mut at, shown) = was.as_ref().map_or_else(|| (Animated::new(from as f32), from), |s| (s.at, s.shown));
    // the old picture, and where its first row is in it
    let old = match was { Some(s) => Some((s.all, 0)), None => seen_now(list, dc, head, w, h, from).map(|p| (p, head)) };
    // Not the list's own answer to this message, which still moves what is on the screen: for the system nothing of the
    // window can be seen for a moment, so the jump stays out of sight.
    DefWindowProcW(list, WM_SETREDRAW, 0, 0);
    let result = act();
    DefWindowProcW(list, WM_SETREDRAW, 1, 0);
    let to = top();
    let (a, b) = span(shown, to, h);
    if moving || to != from {
        let done = (|| {
            let (old, skip) = old?;
            if b - a > 4 * h { return None; } // too far: it is simply there
            let new = view(list, dc, head, w, h, to)?;
            let all = Picture::new(dc, a, w, b - a)?;
            fill_rect_solid(all.dc, &rc(0, 0, w, b - a), listbg());
            BitBlt(all.dc, 0, old.top - a, w, old.h - skip, old.dc, 0, skip, SRCCOPY);
            BitBlt(all.dc, 0, to - a, w, h, new.dc, 0, head, SRCCOPY);
            Some(all)
        })();
        if let Some(all) = done {
            if at.target() != to as f32 { at.go(Instant::now(), to as f32, Some(WAY)); }
            NOW.set(Some(Slide { list: list as isize, at, shown, all, head }));
            winrust_common::frames::next(list, TIMER);
        }
    }
    ReleaseDC(list, dc);
    RedrawWindow(list, ptr::null(), ptr::null_mut(), RDW_INVALIDATE | RDW_FRAME | RDW_NOERASE | RDW_UPDATENOW);
    result
}

/// It is on its way.
pub(crate) fn moving(list: HWND) -> bool { NOW.with_borrow(|s| s.as_ref().is_some_and(|s| s.list == list as isize)) }

/// Paints the picture instead of the list while it slides.
pub(crate) unsafe fn paint(list: HWND) -> bool {
    NOW.with_borrow(|s| {
        let Some(s) = s.as_ref().filter(|s| s.list == list as isize) else { return false };
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(list, &mut ps);
        let from = (s.shown - s.all.top).max(0);
        BitBlt(dc, 0, s.head, s.all.w, s.all.h - from, s.all.dc, 0, from, SRCCOPY);
        EndPaint(list, &ps);
        true
    })
}

pub(crate) unsafe fn tick(list: HWND) {
    KillTimer(list, TIMER);
    let now = Instant::now();
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(list, &mut r);
    let head = head_h(list);
    let over = NOW.with_borrow_mut(|s| s.as_mut().is_none_or(|s| {
        // turned back at speed it would run past what the picture covers, and old rows would stay at the edge
        let last = s.all.top + (s.all.h - (r.bottom - head)).max(0);
        s.shown = (s.at.value(now).round() as i32).clamp(s.all.top, last);
        s.at.left(now, NEAR).is_zero()
    }));
    if over { return cancel(list); }
    r.top = head;
    InvalidateRect(list, &r, 0);
    UpdateWindow(list);
    winrust_common::frames::next(list, TIMER);
}

/// The list itself again, where it already is.
pub(crate) unsafe fn cancel(list: HWND) {
    if NOW.with_borrow(|s| s.as_ref().is_none_or(|s| s.list != list as isize)) { return; }
    drop(NOW.take());
    InvalidateRect(list, ptr::null(), 0);
    // another row is under the pointer now
    let mut p: POINT = std::mem::zeroed();
    if GetCursorPos(&mut p) != 0 && WindowFromPoint(p) == list {
        ScreenToClient(list, &mut p);
        PostMessageW(list, WM_MOUSEMOVE, 0, (p.x & 0xFFFF | (p.y & 0xFFFF) << 16) as isize);
    }
}

#[cfg(test)]
mod tests {
    use super::span;
    #[test]
    fn the_picture_covers_the_way() {
        assert_eq!(span(0, 90, 300), (0, 390));
        assert_eq!(span(90, 0, 300), (0, 390));
        assert_eq!(span(45, 180, 300), (45, 480));
    }
}
