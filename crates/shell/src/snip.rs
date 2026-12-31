use smooth_platform::clipboard;
use std::{
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
use crate::ui::{g, Ui};
use smooth_compose::{Align, Bitmap, Painter};
use smooth_core::{
    color::{rgb, Palette},
    i18n::tr,
    rect,
};

const W: f32 = 368.;
const H: f32 = 76.;
pub fn draw(p: &Painter, c: &Palette, back: Option<&Bitmap>, y: f32, hover: i32) {
    let a = rect(10., y + 10., 348., 56.);
    for i in 1..=8 {
        let d = i as f32;
        p.fill(rect(a.x - d, a.y + 2. - d, a.w + 2. * d, a.h + 2. * d), 22. + d, rgb(0).alpha(0.026));
    }
    if let Some(b) = back {
        p.image(b, a, 22., 1.);
    }
    let alpha = if back.is_none() {
        0.94
    } else if c.dark {
        0.66
    } else {
        0.78
    };
    p.fill_gradient(a, 22., &[(0., c.tint.0.alpha(alpha)), (1., c.tint.1.alpha(alpha + 0.04))], false);
    p.stroke(a.inset(0.5, 0.5), 21.5, 1., c.text.alpha(0.17));
    let area = rect(18., y + 18., 154., 40.);
    let gap = 5.;
    let full = rect(area.right() + gap, area.y, 128., area.h);
    let close = rect(full.right() + gap, area.y, 40., area.h);
    // Match the five-unit space on either side of the close separator.
    let selected = rect(area.x + 3., area.y + 3., area.w - 3., area.h - 6.);
    p.fill(selected, 12., c.accent.alpha(0.23));
    p.stroke(selected.inset(0.5, 0.5), 11.5, 1., c.accent.alpha(0.42));
    if hover == 1 {
        p.fill(rect(full.x, full.y + 3., full.w - 3., full.h - 6.), 12., c.glow);
    }
    if hover == 2 {
        p.fill(close.inset(3., 3.), 12., c.glow);
    }
    for (r, icon, label, ink) in [(area, '\u{E8C6}', tr("Drag to capture"), c.accent), (full, g::SCREEN, tr("Full screen"), c.text)] {
        p.icon_mid(icon, rect(r.x + 11., r.y, 19., r.h), 15., ink);
        p.text(label, rect(r.x + 34., r.y, r.w - 42., r.h), Ui::style(13., 600, c.text, Align::Center));
    }
    p.fill(rect(full.right() + (gap - 1.) / 2., y + 28., 1., 20.), 0.5, c.line);
    p.cross(close.cx(), close.cy(), 4.7, 1.35, c.text);
}
struct Toolbar {
    left: i32,
    top: i32,
    w: i32,
    h: i32,
    k: f32,
    atlas: Vec<u8>,
}
impl Toolbar {
    fn hit(&self, x: i32, y: i32) -> i32 {
        let (x, y) = (x as f32 / self.k, y as f32 / self.k);
        if !(10.0..66.0).contains(&y) || !(10.0..358.0).contains(&x) {
            -1
        } else if x >= 307.5 {
            2
        } else if x >= 174.5 {
            1
        } else {
            0
        }
    }
}
pub fn start(app: &crate::app::App) {
    if ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let Some(s) = app.screen(app.here()) else { return };
    let k = s.m.scale.min(s.m.w as f32 / W);
    let (w, h) = ((W * k).round() as i32, (H * k).round() as i32);
    let left = s.m.x + (s.m.w - w) / 2;
    let top = s.m.y + (14. * k).round() as i32;
    let pad = (10. * k).round() as i32;
    let back = crate::win::panel_background(left + pad, top + pad, w - 2 * pad, h - 2 * pad).map(|p| Bitmap::new(p.w, p.h, p.bgra));
    let Ok(atlas) = app.gfx.offscreen(w as u32, h as u32 * 3, k, |p| {
        for i in 0..3 {
            draw(p, &app.st.pal, back.as_deref(), i as f32 * h as f32 / k, i);
        }
    }) else {
        return;
    };
    let bar = Toolbar { left, top, w, h, k, atlas };
    ACTIVE.store(true, Ordering::Release);
    smooth_platform::util::thread("capture", move || {
        unsafe { run(bar) }
        ACTIVE.store(false, Ordering::Release);
    });
}

fn selection(a: (i32, i32), b: (i32, i32)) -> RECT {
    RECT { left: a.0.min(b.0), top: a.1.min(b.1), right: a.0.max(b.0), bottom: a.1.max(b.1) }
}

// FrameRect can paint a line for a collapsed selection. Such a line
// lies outside the empty dirty region and survives the next mouse move.
fn outline(r: RECT, mut draw: impl FnMut(RECT)) {
    if r.left >= r.right || r.top >= r.bottom { return; }
    draw(RECT { bottom: r.top + 1, ..r });
    if r.bottom - r.top == 1 { return; }
    draw(RECT { top: r.bottom - 1, ..r });
    if r.bottom - r.top > 2 {
        let middle = RECT { top: r.top + 1, bottom: r.bottom - 1, ..r };
        draw(RECT { right: r.left + 1, ..middle });
        if r.right - r.left > 1 {
            draw(RECT { left: r.right - 1, ..middle });
        }
    }
}

fn update_edges(a: RECT, b: RECT, dim: impl Fn(RECT), copy: impl Fn(RECT)) {
    // Unchanged edges (including the anchor) already have their final pixels.
    let l = a.left.max(b.left) + i32::from(a.left != b.left);
    let r = a.right.min(b.right) - i32::from(a.right != b.right);
    let t = a.top.max(b.top) + i32::from(a.top != b.top);
    let bot = a.bottom.min(b.bottom) - i32::from(a.bottom != b.bottom);
    let strips = |q: RECT, paint: &dyn Fn(RECT)| {
        if q.left >= q.right || q.top >= q.bottom {
            return;
        }
        if l >= r || t >= bot {
            paint(q);
            return;
        }
        if q.top < t { paint(selection((q.left, q.top), (q.right, t))); }
        if q.bottom > bot { paint(selection((q.left, bot), (q.right, q.bottom))); }
        if q.left < l { paint(selection((q.left, t), (l, bot))); }
        if q.right > r { paint(selection((r, t), (q.right, bot))); }
    };
    strips(a, &dim);
    strips(b, &copy);
}

unsafe fn run(mut bar: Toolbar) {
    unsafe {
        let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        if w <= 0 || h <= 0 {
            return;
        }
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return;
        }
        let mem = CreateCompatibleDC(screen);
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let old = SelectObject(mem, bmp);
        let ok = !old.is_null() && !bits.is_null() && BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0;
        ReleaseDC(null_mut(), screen);
        if ok {
            let hwnd =
                CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, w!("STATIC"), w!("Smooth Screenshot"), WS_POPUP | 0x100 /* SS_NOTIFY */, x, y, w, h, null_mut(), null_mut(), null_mut(), null());
            if !hwnd.is_null() {
                let (left, top, bw, bh) = (bar.left - x, bar.top - y, bar.w, bar.h);
                let rise = (12. * bar.k).round() as i32;
                let strip = selection((left, top - rise), (left + bw, top + bh));
                let whole = selection((0, 0), (w, h));
                let mut origin = None;
                let mut last = RECT::default();
                let edge = CreateSolidBrush(0x00ffd786);
                let atlas_dc = CreateCompatibleDC(mem);
                let mut tile = info;
                tile.bmiHeader.biWidth = bw;
                tile.bmiHeader.biHeight = -bh * 3;
                let mut pixels = null_mut();
                let sheet = CreateDIBSection(mem, &tile, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
                let prev = SelectObject(atlas_dc, sheet);
                if prev.is_null() || pixels.is_null() {
                    DeleteDC(atlas_dc);
                    DeleteObject(sheet);
                    DeleteObject(edge);
                    DestroyWindow(hwnd);
                    SelectObject(mem, old);
                    DeleteObject(bmp);
                    DeleteDC(mem);
                    return;
                }
                std::ptr::copy_nonoverlapping(bar.atlas.as_ptr(), pixels.cast(), bar.atlas.len());
                drop(std::mem::take(&mut bar.atlas));
                let mut hover = 0;
                // Keep the STATIC control's initial erase off screen until the full dimmed frame is ready.
                SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
                UpdateWindow(hwnd);
                let dc = GetDC(hwnd);
                SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                // Dim the frozen desktop once. Subsequent mouse moves update only the selection.

                let dark = CreateCompatibleDC(dc);
                let pixel = CreateCompatibleBitmap(dc, 1, 1);
                let save = SelectObject(dark, pixel);
                SetPixel(dark, 0, 0, 0x00140c08);
                let dim = |r: RECT| {
                    let (rw, rh) = (r.right - r.left, r.bottom - r.top);
                    if rw > 0 && rh > 0 {
                        BitBlt(dc, r.left, r.top, rw, rh, mem, r.left, r.top, SRCCOPY);
                        AlphaBlend(dc, r.left, r.top, rw, rh, dark, 0, 0, 1, 1, BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 99, AlphaFormat: 0 });
                    }
                };
                dim(whole);
                GdiFlush();
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
                let intro = std::time::Instant::now();
                // Compose the whole toolbar strip off-screen. A monitor never sees
                // the undimmed source between erasing and drawing the next frame.
                let scratch = CreateCompatibleDC(mem);
                let buffer = CreateCompatibleBitmap(mem, bw, bh + rise);
                let old_buffer = SelectObject(scratch, buffer);
                let toolbar = |hover: i32| {
                    let t = (intro.elapsed().as_secs_f32() / 0.19).min(1.0);
                    let dy = rise - (rise as f32 * (1. - t).powi(3)).round() as i32;
                    let (out, x, y) = if old_buffer.is_null() { (dc, left, strip.top) } else { (scratch, 0, 0) };
                    BitBlt(out, x,y,bw,bh+rise,mem,left,strip.top,SRCCOPY);
                    AlphaBlend(out,x,y,bw,bh+rise,dark,0,0,1,1,BLENDFUNCTION { BlendOp:0, BlendFlags:0, SourceConstantAlpha:99, AlphaFormat:0 });
                    AlphaBlend(out,x,y+dy,bw,bh,atlas_dc,0,bh*hover,bw,bh,BLENDFUNCTION { BlendOp:0, BlendFlags:0, SourceConstantAlpha:(255.*t) as u8, AlphaFormat:1 });
                    if out != dc { BitBlt(dc,left,strip.top,bw,bh+rise,out,0,0,SRCCOPY); }
                    t < 1.0
                };
                let mut animating = true;
                SetTimer(hwnd, 1, 250, None);
                let mut msg = MSG::default();
                let chosen = loop {
                    if animating && PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) == 0 {
                        animating = toolbar(hover);
                        GdiFlush();
                        if windows::Win32::Graphics::Dwm::DwmFlush().is_err() {
                            std::thread::sleep(std::time::Duration::from_millis(6));
                        }
                        continue;
                    }
                    if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 || GetForegroundWindow() != hwnd {
                        break None;
                    }
                    match msg.message {
                        WM_TIMER if intro.elapsed().as_secs() < 90 => continue,
                        WM_TIMER | WM_RBUTTONDOWN | WM_CLOSE => break None,
                        WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => break None,
                        WM_KEYDOWN if msg.wParam == VK_RETURN as usize => break Some(whole),
                        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
                            // Skip stale mouse samples without pulling a move past button-up.
                            if msg.message == WM_MOUSEMOVE {
                                let mut next = MSG::default();
                                while PeekMessageW(&mut next, hwnd, WM_MOUSEFIRST, WM_MOUSELAST, PM_NOREMOVE) != 0
                                    && next.message == WM_MOUSEMOVE {
                                    if PeekMessageW(&mut msg, hwnd, WM_MOUSEMOVE, WM_MOUSEMOVE, PM_REMOVE) == 0 { break; }
                                }
                            }
                            let pos = ((msg.pt.x - x).clamp(0, w), (msg.pt.y - y).clamp(0, h));
                            let hit = bar.hit(pos.0 - left, pos.1 - top);
                            if origin.is_none() && msg.message == WM_MOUSEMOVE && hover != hit.max(0) {
                                hover = hit.max(0);
                                animating = toolbar(hover);
                            }
                            if msg.message == WM_LBUTTONDOWN {
                                match hit {
                                    2 => break None,
                                    1 => break Some(whole),
                                    0 => continue,
                                    _ => {}
                                }
                                animating = false;
                                origin = Some(pos);
                                SetCapture(hwnd);
                                dim(strip);
                            }
                            if let Some(a) = origin {
                                let r = selection(a, pos);
                                if msg.message == WM_LBUTTONUP {
                                    break (r.right > r.left && r.bottom > r.top).then_some(r);
                                }
                                // The unchanged centre can span several 4K monitors. Restore only the
                                // strips exposed by movement and the previous one-pixel outline.
                                let copy = |q: RECT| {
                                    BitBlt(dc, q.left, q.top, q.right - q.left, q.bottom - q.top, mem, q.left, q.top, SRCCOPY);
                                };
                                if r.left == last.left && r.right == last.right && r.top == last.top && r.bottom == last.bottom { continue; }
                                if old_buffer.is_null() {
                                    update_edges(last, r, dim, copy);
                                    outline(r, |q| { FillRect(dc, &q, edge); });
                                } else {
                                    // Reuse the toolbar buffer for dirty tiles. Only present the final
                                    // selection pixels, including the border, never a cleared strip.
                                    let paint = |q: RECT| {
                                        for y in (q.top..q.bottom).step_by((bh + rise) as usize) {
                                            for x in (q.left..q.right).step_by(bw as usize) {
                                                let (tw, th) = ((q.right-x).min(bw), (q.bottom-y).min(bh+rise));
                                                BitBlt(scratch,0,0,tw,th,mem,x,y,SRCCOPY);
                                                let (l,t) = (x.max(r.left), y.max(r.top));
                                                let (right,bottom) = ((x+tw).min(r.right),(y+th).min(r.bottom));
                                                if l>x || t>y || right<x+tw || bottom<y+th {
                                                    AlphaBlend(scratch,0,0,tw,th,dark,0,0,1,1,BLENDFUNCTION { BlendOp:0, BlendFlags:0, SourceConstantAlpha:99, AlphaFormat:0 });
                                                    if right>l && bottom>t {
                                                        BitBlt(scratch,l-x,t-y,right-l,bottom-t,mem,l,t,SRCCOPY);
                                                    }
                                                }
                                                outline(r, |line| {
                                                    if line.right > x && line.left < x + tw && line.bottom > y && line.top < y + th {
                                                        FillRect(scratch, &RECT { left: line.left-x, top: line.top-y, right: line.right-x, bottom: line.bottom-y }, edge);
                                                    }
                                                });
                                                BitBlt(dc,x,y,tw,th,scratch,0,0,SRCCOPY);
                                            }
                                        }
                                    };
                                    update_edges(last,r,paint,paint);
                                    GdiFlush();
                                }
                                last = r;
                            }
                        }
                        WM_PAINT => {
                            ValidateRect(hwnd, null());
                            dim(whole);
                            if origin.is_none() {
                                animating = toolbar(hover);
                            } else {
                                BitBlt(dc, last.left, last.top, last.right - last.left, last.bottom - last.top, mem, last.left, last.top, SRCCOPY);
                                outline(last, |q| { FillRect(dc, &q, edge); });
                            }
                        }
                        WM_SETCURSOR => {
                            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
                        }
                        _ => {
                            DispatchMessageW(&msg);
                        }
                    }
                };
                if !old_buffer.is_null() { SelectObject(scratch, old_buffer); }
                DeleteObject(buffer);
                DeleteDC(scratch);
                ReleaseCapture();
                SelectObject(dark, save);
                DeleteObject(pixel);
                DeleteDC(dark);
                ReleaseDC(hwnd, dc);
                SelectObject(atlas_dc, prev);
                DeleteDC(atlas_dc);
                DeleteObject(sheet);
                DeleteObject(edge);
                ShowWindow(hwnd, SW_HIDE);
                if let Some(r) = chosen {
                    GdiFlush();
                    let stride = w as usize * 4;
                    let data = std::slice::from_raw_parts(bits as *const u8, stride * h as usize);
                    let start = r.top as usize * stride + r.left as usize * 4;
                    smooth_platform::keys::mark_snip();
                    clipboard::write_crop(hwnd as isize, &data[start..], stride, (r.right - r.left) as u32, (r.bottom - r.top) as u32);
                }
                DestroyWindow(hwnd);
            }
        }
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_edges_do_not_repaint_the_centre() {
        let old = selection((20, 30), (1800, 1020));
        let new = selection((20, 30), (1802, 1023));
        let pixels = std::cell::Cell::new(0);
        let count = |r: RECT| pixels.set(pixels.get() + (r.right - r.left) * (r.bottom - r.top));
        update_edges(old, new, count, count);
        assert!(pixels.get() > 0 && pixels.get() < 30000);
    }
    #[test]
    fn reversing_drag_leaves_no_lines_at_the_anchor() {
        use std::collections::BTreeSet;
        let mut last = RECT::default();
        let pixels = std::cell::RefCell::new(BTreeSet::new());
        for pos in [(9, 8), (5, 9), (4, 9), (1, 5), (1, 4), (8, 2), (5, 5)] {
            let next = selection((5, 5), pos);
            let clear = |q: RECT| pixels.borrow_mut().retain(|&(x,y)| x < q.left || x >= q.right || y < q.top || y >= q.bottom);
            update_edges(last, next, clear, clear);
            outline(next, |q| {
                for y in q.top..q.bottom {
                    for x in q.left..q.right { pixels.borrow_mut().insert((x,y)); }
                }
            });
            let mut expected = BTreeSet::new();
            for y in next.top..next.bottom {
                for x in next.left..next.right {
                    if x == next.left || x == next.right-1 || y == next.top || y == next.bottom-1 {
                        expected.insert((x,y));
                    }
                }
            }
            assert_eq!(*pixels.borrow(), expected);
            last = next;
        }
    }
    #[test]
    fn stationary_edges_are_not_repainted() {
        let start = (0, 0);
        let before = selection(start, (3800, 2000));
        let after = selection(start, (3801, 2000));
        let strip = |r: RECT| assert!(r.left >= 3799 && r.right <= 3801);
        update_edges(before, after, strip, strip);
        update_edges(after, after, |_| panic!(), |_| panic!());
    }
    #[test]
    fn crop_in_any_direction() {
        for (a, b) in [((3, 4), (30, 40)), ((30, 4), (3, 40)), ((30, 40), (3, 4)), ((3, 40), (30, 4))] {
            let r = selection(a, b);
            assert_eq!((r.left, r.top, r.right, r.bottom), (3, 4, 30, 40));
        }
    }
}
