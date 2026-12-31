//! A window that takes other colours fades over to them: a picture of how it was lies on it for a moment and dissolves.
//! There is nothing here before and after that.
#![allow(unsafe_op_in_unsafe_fn)]
use std::ptr;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const TIME: f32 = 260.0;
const SINCE: *const u16 = windows_sys::core::w!("SmoothFadeSince");
const ON_IT: *const u16 = windows_sys::core::w!("SmoothFade");

/// How much of the old picture is left.
fn left(ms: u64) -> f32 {
    let t = (ms as f32 / TIME).min(1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Call it before the window takes its new colours.
/// # Safety
/// `h` is a window of the calling thread, which runs a message loop.
pub unsafe fn over(h: HWND) {
    // One is on its way already: the picture on it is the right one.
    if !crate::motion::enabled() || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || !GetPropW(h, ON_IT).is_null() { return; }
    let (mut all, mut seen) = (RECT::default(), RECT::default());
    GetWindowRect(h, &mut all);
    if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut seen as *mut RECT).cast(), size_of::<RECT>() as u32) != 0 || seen.left < all.left || seen.right > all.right { seen = all; }
    let (w, t) = (seen.right - seen.left, seen.bottom - seen.top);
    if w <= 0 || t <= 0 { return; }
    let Some(picture) = shoot(h, &all, &seen) else { return };
    const SS_BITMAP: u32 = 0xE;
    let o = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, windows_sys::core::w!("STATIC"), ptr::null(), WS_POPUP | SS_BITMAP, seen.left, seen.top, w, t, h, ptr::null_mut(), ptr::null_mut(), ptr::null());
    if o.is_null() { DeleteObject(picture); return; }
    SendMessageW(o, STM_SETIMAGE, IMAGE_BITMAP as usize, picture as isize);
    if IsZoomed(h) == 0 {
        let d = (16 * GetDpiForWindow(h).max(96) / 96) as i32;
        SetWindowRgn(o, CreateRoundRectRgn(0, 0, w + 1, t + 1, d, d), 0);
    }
    SetPropW(o, SINCE, (GetTickCount64() | 1) as _);
    SetPropW(h, ON_IT, o);
    SetLayeredWindowAttributes(o, 0, 255, LWA_ALPHA);
    ShowWindow(o, SW_SHOWNOACTIVATE);
    UpdateWindow(o);
    if SetTimer(o, 1, 10, Some(step)) == 0 { end(o); }
}

/// The part of the window that is seen, without the invisible border around it.
unsafe fn shoot(h: HWND, all: &RECT, seen: &RECT) -> Option<HBITMAP> {
    const FULL: u32 = 2; // PW_RENDERFULLCONTENT
    let screen = GetDC(ptr::null_mut());
    let make = |w: i32, t: i32| {
        // Without transparency, or the picture would be mixed with what it holds there.
        let mut i: BITMAPINFO = std::mem::zeroed();
        i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -t, biPlanes: 1, biBitCount: 24, ..std::mem::zeroed() };
        CreateDIBSection(screen, &i, DIB_RGB_COLORS, &mut ptr::null_mut(), ptr::null_mut(), 0)
    };
    let (a, b) = (CreateCompatibleDC(screen), CreateCompatibleDC(screen));
    let (w, t) = (seen.right - seen.left, seen.bottom - seen.top);
    let (whole, part) = (make(all.right - all.left, all.bottom - all.top), make(w, t));
    let mut done = false;
    if !whole.is_null() && !part.is_null() {
        let (x, y) = (SelectObject(a, whole), SelectObject(b, part));
        done = PrintWindow(h, a, FULL) != 0 && BitBlt(b, 0, 0, w, t, a, seen.left - all.left, seen.top - all.top, SRCCOPY) != 0;
        SelectObject(a, x);
        SelectObject(b, y);
    }
    DeleteDC(a);
    DeleteDC(b);
    ReleaseDC(ptr::null_mut(), screen);
    if !whole.is_null() { DeleteObject(whole); }
    if !done && !part.is_null() { DeleteObject(part); }
    done.then_some(part)
}

unsafe extern "system" fn step(o: HWND, _: u32, _: usize, _: u32) {
    let ms = GetTickCount64().saturating_sub(GetPropW(o, SINCE) as u64);
    if ms as f32 >= TIME { return end(o); }
    SetLayeredWindowAttributes(o, 0, (left(ms) * 255.0) as u8, LWA_ALPHA);
}
unsafe fn end(o: HWND) {
    KillTimer(o, 1);
    let h = GetWindow(o, GW_OWNER);
    if !h.is_null() { RemovePropW(h, ON_IT); }
    RemovePropW(o, SINCE);
    let picture = SendMessageW(o, STM_SETIMAGE, IMAGE_BITMAP as usize, 0);
    DestroyWindow(o);
    if picture != 0 { DeleteObject(picture as _); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_dissolves_evenly_and_ends() {
        assert_eq!((left(0), left(TIME as u64), left(9999)), (1.0, 0.0, 0.0));
        assert!((left(130) - 0.5).abs() < 0.01);
        assert!((0..26).all(|i| left(i * 10) >= left(i * 10 + 10)));
    }
}


/// Animates a foreground window into a point on the bar while the requested
/// close or minimize takes place. The frame lives only in memory.
pub fn genie(window: isize, target: (i32, i32), action: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        let window = window as HWND;
        let mut frame = RECT::default();
        if GetForegroundWindow() != window || IsIconic(window) != 0
            || DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&mut frame as *mut RECT).cast(), size_of::<RECT>() as u32) != 0
        {
            return action();
        }
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        if width <= 0 || height <= 0 || i64::from(width) * i64::from(height) > 24_000_000 {
            return action();
        }
        let screen = GetDC(ptr::null_mut());
        let source = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(source, bitmap);
        let captured = !bitmap.is_null() && !source.is_null()
            && BitBlt(source, 0, 0, width, height, screen, frame.left, frame.top, SRCCOPY) != 0;
        ReleaseDC(ptr::null_mut(), screen);
        if captured {
            sweep(&frame, target, source, action);
        } else {
            action();
        }
        if !source.is_null() {
            if !old.is_null() { SelectObject(source, old); }
            DeleteDC(source);
        }
        if !bitmap.is_null() { DeleteObject(bitmap); }
    });
}

unsafe fn sweep(frame: &RECT, target: (i32, i32), source: HDC, action: impl FnOnce()) {
    let (left, top) = (frame.left.min(target.0 - 8), frame.top.min(target.1 - 8));
    let (width, height) = (frame.right.max(target.0 + 8) - left, frame.bottom.max(target.1 + 8) - top);
    if i64::from(width) * i64::from(height) > 24_000_000 { return action(); }
    let overlay = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        windows_sys::core::w!("STATIC"), ptr::null(), WS_POPUP,
        left, top, width, height, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null(),
    );
    if overlay.is_null() { return action(); }
    let dc = GetDC(overlay);
    let buffer = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, width, height);
    let old = SelectObject(buffer, bitmap);
    const KEY: u32 = 0x00ff00ff;
    let brush = CreateSolidBrush(KEY);
    let area = RECT { left: 0, top: 0, right: width, bottom: height };
    if !buffer.is_null() && !bitmap.is_null() && !brush.is_null() {
        let origin = POINT { x: left, y: top };
        let size = SIZE { cx: width, cy: height };
        let zero = POINT::default();
        let (sw, sh) = (frame.right - frame.left, frame.bottom - frame.top);
        let draw = |t: f32| {
            FillRect(buffer, &area, brush);
            let lerp = |a: i32, b: i32, k: f32| (a as f32 + (b - a) as f32 * k).round() as i32;
            for strip in 0..96 {
                let (y0, y1) = (sh * strip / 96, sh * (strip + 1) / 96);
                if y0 == y1 { continue; }
                let row = strip as f32 / 95.0;
                let near = if target.1 >= frame.bottom { row } else { 1.0 - row };
                let pull = (t + t * (1.0 - t) * (near - 0.5)).clamp(0.0, 1.0);
                let x0 = lerp(frame.left, target.0 - 5, pull);
                let x1 = lerp(frame.right, target.0 + 5, pull);
                let a = lerp(frame.top + y0, target.1, t);
                let b = lerp(frame.top + y1, target.1 + 2, t);
                StretchBlt(buffer, x0 - left, a - top, (x1 - x0).max(1), (b - a).max(1),
                    source, 0, y0, sw, y1 - y0, SRCCOPY);
            }
            UpdateLayeredWindow(overlay, dc, &origin, &size, buffer, &zero, KEY, ptr::null(), ULW_COLORKEY);
        };
        draw(0.0);
        ShowWindow(overlay, SW_SHOWNOACTIVATE);
        action();
        let start = std::time::Instant::now();
        loop {
            let time = (start.elapsed().as_secs_f32() / 0.24).min(1.0);
            if time >= 1.0 { break; }
            draw(time * time * (3.0 - 2.0 * time));
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    } else {
        action();
    }
    if !brush.is_null() { DeleteObject(brush); }
    if !buffer.is_null() {
        if !old.is_null() { SelectObject(buffer, old); }
        DeleteDC(buffer);
    }
    if !bitmap.is_null() { DeleteObject(bitmap); }
    ReleaseDC(overlay, dc);
    DestroyWindow(overlay);
}
