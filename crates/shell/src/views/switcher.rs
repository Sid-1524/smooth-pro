//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const DESKTOPS: f32 = 166.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

/// Navigate by tiles, independent of how many controls each tile contains.
pub fn adjacent_row(n: usize, ctx: Ctx, selected: usize, down: bool) -> Option<usize> {
    if selected >= n {
        return None;
    }
    let cols = grid(n, ctx).0;
    if down {
        let next = (selected / cols + 1) * cols;
        (next < n).then(|| (selected + cols).min(n - 1))
    } else {
        selected.checked_sub(cols)
    }
}

/// Column and row of the `i`th of `n` windows. A last row that is not full stands in the middle.
fn cell(i: usize, n: usize, cols: usize) -> (f32, f32) {
    let row = i / cols;
    let free = cols - (n - row * cols).min(cols);
    ((i % cols) as f32 + free as f32 / 2.0, row as f32)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    let desktops = if st.desktop_overview.is_some() { DESKTOPS } else { 0.0 };
    if n == 0 {
        return (380.0, 130.0 + filter + desktops);
    }
    let mut available = ctx;
    available.h = (available.h - desktops / 0.74).max(200.0);
    let (cols, w, h) = grid(n, available);
    ((cols as f32 * w + 2.0 * PAD).max(if desktops > 0.0 { 380.0 } else { 260.0 }), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter + desktops)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if let Some(current) = st.desktop_overview {
        let mut header = a.cut_top(28.0);
        ui.icon_button(header.cut_right(28.0), g::CLOSE, tr("Close"), Act::Close);
        ui.text("Desktops", header, 14.0, 600, c.text);
        a.cut_top(6.0);
        let row = a.cut_top(DESKTOPS - 44.0);
        a.cut_top(10.0);
        let width = ((row.w - 12.0) / 2.0).min(190.0);
        let x = row.cx() - width - 6.0;
        for desktop in 1..=2 {
            let r = rect(x + (desktop - 1) as f32 * (width + 12.0), row.y, width, row.h);
            let image = rect(r.x + 3.0, r.y + 3.0, r.w - 6.0, r.h - 29.0);
            ui.p.fill(r, 12.0, c.track);
            if let Some(preview) = st.desktop_previews[desktop - 1].as_ref().or(st.wallpaper.as_ref()) {
                ui.p.image(preview, image, 8.0, 1.0);
            } else {
                ui.p.fill(image, 8.0, c.line);
            }
            if desktop == current || st.desktop_drop == Some(desktop) {
                ui.p.stroke(r, 12.0, if st.desktop_drop == Some(desktop) { 3.0 } else { 2.0 }, c.accent);
            }
            let label = format!("Desktop {desktop}");
            ui.spot(r, &label, 12.0, Act::SelectDesktop(desktop)).role = Role::Radio(desktop == current);
            ui.center(&label, rect(r.x, r.bottom() - 25.0, r.w, 25.0), 12.0, if desktop == current { 600 } else { 400 }, c.text);
        }
    }
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let mut available = ui.ctx;
    if st.desktop_overview.is_some() { available.h = (available.h - DESKTOPS / 0.74).max(200.0); }
    let (cols, w, h) = grid(st.switch.len(), available);
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let (x, y) = cell(i, st.switch.len(), cols);
        let r = rect(left + x * w, a.y + y * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let mut t = rect(r.x + 6.0, r.y + 3.0, (r.w - 10.0).max(0.0), 26.0);
        let close = t.cut_right(26.0);
        ui.icon_button(close, g::CLOSE, &format!("{} {}", tr("Close"), win.title), Act::CloseWindow(*hwnd));
        if t.w >= 25.0 {
            ui.picture(&IconRef::App(id.clone()), t.cut_left(25.0).center(17.0, 17.0));
            t.cut_left(4.0);
        }
        if i < 9 && t.w >= 18.0 {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        if win.minimized {
            // The window manager keeps the last picture of it, which covers this. One that was never open has none.
            ui.picture(&IconRef::App(id), shot.center(48.0, 48.0));
        }
        ui.out.thumbs.push((*hwnd, shot));
    }
    if let Some((handle, x, y)) = st.desktop_drag {
        if let Some(win) = st.wins.iter().find(|w| w.hwnd == handle) {
            let r = rect((x - 75.0).max(0.0), (y - 22.0).max(0.0), 150.0, 44.0);
            ui.p.fill(r, 11.0, c.track);
            ui.p.stroke(r, 11.0, 2.0, c.accent);
            let id = st.owner.get(&handle).cloned().unwrap_or_default();
            ui.picture(&IconRef::App(id), rect(r.x + 8.0, r.y + 12.0, 20.0, 20.0));
            ui.text(&win.title, rect(r.x + 34.0, r.y, r.w - 40.0, r.h), 12.0, 600, c.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimized_windows_have_a_picture_too() {
        use windows::Win32::System::WinRT::*;
        // The compositor wants one on its thread.
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for (hwnd, minimized) in [(1, false), (2, true)] {
            st.wins.push(smooth_platform::wins::Win { hwnd, title: "Files".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized, monitor: 0 });
            st.switch.push(hwnd);
        }
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let mut shown = vec![];
        let gfx = smooth_compose::Gfx::new().unwrap();
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                shown = ui.out.thumbs.iter().map(|t| t.0).collect();
            })
        })
        .unwrap();
        assert_eq!(shown, [1, 2]);
    }

    #[test]
    fn desktop_overview_has_two_clickable_drop_targets_and_window_cards() {
        use windows::Win32::System::WinRT::*;
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.desktop_overview = Some(1);
        st.wins.push(smooth_platform::wins::Win { hwnd: 17, title: "Test".into(), aumid: String::new(), exe: String::new(), pid: 1, minimized: false, monitor: 0 });
        st.switch.push(17);
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let (w, h) = size(&st, ctx);
        let gfx = smooth_compose::Gfx::new().unwrap();
        let mut targets = Vec::new();
        let mut windows = Vec::new();
        let mut close = false;
        gfx.offscreen(w.ceil() as u32, h.ceil() as u32, 1.0, |p| {
            p.inner(rect(0.0, 0.0, w, h), |p| {
                let mut ui = Ui::new(p, &st, ctx);
                draw(&mut ui);
                for spot in &ui.out.spots {
                    match spot.act { Act::SelectDesktop(d) => targets.push(d), Act::Window(h) => windows.push(h), Act::Close => close = true, _ => {} }
                }
            })
        }).unwrap();
        assert_eq!(targets, [1, 2]);
        assert_eq!(windows, [17]);
        assert!(close, "the desktop overview has a close button");
        assert!(h < ctx.h);
    }

    #[test]
    fn every_window_can_be_closed() {
        let ctx = Ctx { apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        assert!((1..=20).all(|n| grid(n, ctx).1 - 8.0 >= 120.0));
    }

    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn arrows_skip_close_buttons_and_handle_a_short_last_row() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        assert_eq!(grid(5, ctx).0, 3);
        assert_eq!(adjacent_row(5, ctx, 0, true), Some(3));
        assert_eq!(adjacent_row(5, ctx, 2, true), Some(4));
        assert_eq!(adjacent_row(5, ctx, 4, false), Some(1));
        assert_eq!(adjacent_row(5, ctx, 3, true), None);
        assert_eq!(adjacent_row(5, ctx, 0, false), None);
        assert_eq!(adjacent_row(0, ctx, 0, true), None);
    }

    #[test]
    fn a_short_last_row_stands_in_the_middle() {
        let cells = |n, cols| (0..n).map(|i| cell(i, n, cols)).collect::<Vec<_>>();
        assert_eq!(cells(5, 3), [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0), (0.5, 1.0), (1.5, 1.0)]);
        assert_eq!(cells(4, 2), [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
        assert_eq!(cells(1, 1), [(0.0, 0.0)]);
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
