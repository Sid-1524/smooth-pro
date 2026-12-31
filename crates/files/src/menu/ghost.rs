//! What stays of a picked row for a moment: its highlight, and nothing round it. Windows fades out a copy of the whole
//! row instead, with the ground of the menu at both ends of it, so its own way is off while one of our menus is open.
use super::*;
use std::time::Instant;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;

const GO_MS: f32 = 190.0;

#[derive(Clone, Copy)]
struct Row { id: u32, data: usize, state: u32, at: RECT }
thread_local! { static LAST: Cell<Option<Row>> = const { Cell::new(None) }; }

/// The highlighted row was drawn: it may be the one that is picked.
pub(super) unsafe fn note(di: &DRAWITEMSTRUCT) {
    let m = di.hwndItem as HMENU;
    let pos = (0..GetMenuItemCount(m).max(0) as u32).find(|&pos| {
        let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_ID | MIIM_DATA, ..Default::default() };
        GetMenuItemInfoW(m, pos, 1, &mut mi) != 0 && mi.wID == di.itemID && mi.dwItemData == di.itemData
    });
    let mut at = RECT::default();
    if pos.is_some_and(|pos| GetMenuItemRect(ptr::null_mut(), m, pos, &mut at) != 0) {
        LAST.set(Some(Row { id: di.itemID, data: di.itemData, state: di.itemState, at }));
    }
}

/// Shows a menu through `track`, which returns the picked id, and lets the picked row fade out.
pub unsafe fn picked(track: impl FnOnce() -> i32) -> i32 {
    LAST.set(None);
    let mut fades = 0i32;
    SystemParametersInfoW(SPI_GETSELECTIONFADE, 0, (&raw mut fades).cast(), 0);
    if fades != 0 { SystemParametersInfoW(SPI_SETSELECTIONFADE, 0, ptr::null_mut(), 0); }
    let id = track();
    if fades != 0 { SystemParametersInfoW(SPI_SETSELECTIONFADE, 0, 1 as _, 0); }
    if let Some(row) = LAST.take().filter(|r| id != 0 && r.id == id as u32 && winrust_common::motion::enabled()) { fade(row); }
    id
}

/// A bitmap to draw into, and its pixels.
pub(crate) unsafe fn canvas<T>(w: i32, h: i32, draw: impl FnOnce(HDC, &mut [u32]) -> T) -> Option<T> {
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..std::mem::zeroed() };
    let dc = CreateCompatibleDC(ptr::null_mut());
    let mut bits = ptr::null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    let done = (!bmp.is_null()).then(|| {
        let old = SelectObject(dc, bmp);
        let done = draw(dc, std::slice::from_raw_parts_mut(bits.cast(), (w * h) as usize));
        SelectObject(dc, old);
        DeleteObject(bmp);
        done
    });
    DeleteDC(dc);
    done
}

/// Cuts what was drawn on a `w` wide canvas out with round corners. `line`: the colour (as in the pixels) of a thin rim.
pub(crate) fn cut(bits: &mut [u32], w: i32, r: f32, line: Option<u32>) {
    let h = bits.len() as i32 / w;
    for (i, p) in bits.iter_mut().enumerate() {
        let d = halo::outside(i as i32 % w, i as i32 / w, w, h, r);
        let (a, rim) = ((0.5 - d).clamp(0.0, 1.0), (1.0 - (d + 0.5).abs()).clamp(0.0, 1.0));
        let to = line.unwrap_or(*p);
        let c = |s: u32| {
            let (from, to) = ((*p >> s & 255) as f32, (to >> s & 255) as f32);
            (((from + (to - from) * rim) * a).round() as u32) << s
        };
        *p = ((a * 255.0).round() as u32) << 24 | c(16) | c(8) | c(0);
    }
}

pub(crate) unsafe fn put(win: HWND, dc: HDC, at: POINT, (w, h): (i32, i32), alpha: u8) {
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    UpdateLayeredWindow(win, ptr::null_mut(), &at, &SIZE { cx: w, cy: h }, dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
}

unsafe fn fade(row: Row) {
    let side = sc(draw::PAD);
    let (w, h) = (row.at.right - row.at.left - 2 * side, row.at.bottom - row.at.top);
    if w <= 0 || h <= 0 { return; }
    let r = draw::hover_r() as f32 / 2.0;
    let shot = canvas(w, h, |dc, bits| {
        let mut di: DRAWITEMSTRUCT = std::mem::zeroed();
        (di.CtlType, di.itemID, di.itemData, di.itemState, di.hDC) = (ODT_MENU, row.id, row.data, row.state, dc);
        di.rcItem = RECT { left: -side, top: 0, right: w + side, bottom: h };
        if !message(ptr::null_mut(), WM_DRAWITEM, &di as *const _ as LPARAM) { return None; }
        GdiFlush();
        cut(bits, w, r, None);
        Some(bits.to_vec())
    });
    LAST.set(None);
    let Some(shot) = shot.flatten() else { return };
    let at = POINT { x: row.at.left + side, y: row.at.top };
    // on its own: what was picked may keep this thread busy
    let _ = std::thread::Builder::new().name("menu-fade".into()).spawn(move || unsafe {
        let class = crate::w("STATIC");
        let win = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, class.as_ptr(), ptr::null(),
            WS_POPUP, at.x, at.y, w, h, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), ptr::null());
        if win.is_null() { return; }
        canvas(w, h, |dc, bits| {
            bits.copy_from_slice(&shot);
            put(win, dc, at, (w, h), 255);
            ShowWindow(win, SW_SHOWNOACTIVATE);
            let since = Instant::now();
            loop {
                let t = since.elapsed().as_secs_f32() * 1000.0 / GO_MS;
                if t >= 1.0 { break; }
                put(win, dc, at, (w, h), (255.0 * (1.0 - t * t * (3.0 - 2.0 * t))) as u8);
                let frame = Instant::now();
                if DwmFlush() < 0 || frame.elapsed().as_millis() < 1 { std::thread::sleep(std::time::Duration::from_millis(5)); }
            }
        });
        DestroyWindow(win);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_corners_go() {
        let mut p = vec![0x0020_4060; 40 * 20];
        cut(&mut p, 40, 6.0, None);
        let at = |x: usize, y: usize| p[y * 40 + x];
        assert_eq!((at(0, 0), at(39, 19)), (0, 0));
        assert_eq!((at(20, 0), at(0, 10), at(20, 10)), (0xFF20_4060, 0xFF20_4060, 0xFF20_4060));
        let mut p = vec![0; 40 * 20];
        cut(&mut p, 40, 6.0, Some(0x00FF_FFFF));
        assert_eq!((p[20], p[20 + 40]), (0xFFFF_FFFF, 0xFF00_0000));
    }
}
