//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
pub fn bar_depth(st: &State) -> f32 {
    bar::PILL_H.max(bar::rest_height(st)) + f32::from(st.cfg.bar.edge_gap)
}

/// The full strip that maximised windows leave clear.
pub fn reserved_depth(st: &State) -> f32 {
    bar_depth(st) + f32::from(st.cfg.bar.work_area_gap)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    let slot = bar::app_slot(st);
    let extras = bar::app_extras_width(st);
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| {
            let w = grown.filter(|g| g.0 == i.kind).map_or(i.w, |g| g.1.0.max(i.w));
            w + GAP
        }).sum();
        let (least, room) = (10.0 + slot + extras, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed() && grown.is_none_or(|g| g.0 != i.kind)).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own. The rest stays in the middle.
    let corner = items.pop_if(|i| i.kind == Island::ShowDesktop).map(|i| Placed { kind: i.kind, x: (ctx.w - MARGIN - i.w).floor(), w: i.w });
    let mut placed = row(&items, ctx.w, GAP);
    let corner = corner.filter(|c| {
        let room = placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x);
        if !room {
            items.push(Item { kind: c.kind, w: c.w });
            placed = row(&items, ctx.w, GAP);
        }
        room
    });
    if let Some((i, s)) = grown {
        // Keep the panel centered on its own pill, unless the edge of the screen prevents it.
        placed = grow_keeping_fixed(&items, &placed, i, s.0, ctx.w);
    }
    // Like everything next to a panel, it leaves when there is no room for both.
    placed.extend(corner.filter(|c| placed.last().is_none_or(|p| p.x + p.w + GAP <= c.x)));
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let rest = bar::rest_height(st);
    let edge = f32::from(st.cfg.bar.edge_gap) + rest / 2.0;
    let line = if bottom { ctx.h - edge } else { edge };
    let place = |p: Placed<Island>| {
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if matches!(p.kind, Island::Pill | Island::Apps | Island::Notifications) => bar::size(st, sh, *ctx, p.kind).1,
            _ => rest,
        };
        // A taller pill, with a notification, keeps to the edge of its neighbours.
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// When an expanded panel crowds the row, keep the Start/apps pill and other
/// essential islands visible before optional widgets. Preserve the panel's
/// normal anchor whenever everything already fits.
fn grow_keeping_fixed(items: &[Item<Island>], initial: &[Placed<Island>], who: Island, width: f32, screen: f32) -> Vec<Placed<Island>> {
    let mut remaining = items.to_vec();
    let mut base = initial.to_vec();
    loop {
        let result = grow(&base, who, width, 0.5, screen, GAP, MARGIN);
        let missing = remaining.iter().find(|item| item.kind.fixed() && !result.iter().any(|p| p.kind == item.kind)).map(|item| item.kind);
        let Some(missing) = missing else { return result };
        let target = remaining.iter().position(|item| item.kind == who).unwrap_or(0);
        let side = remaining.iter().position(|item| item.kind == missing).unwrap_or(target) < target;
        let candidate = remaining.iter().enumerate()
            .filter(|(_, item)| !item.kind.fixed() && item.kind != who)
            .max_by_key(|(idx, _)| ((*idx < target) == side, idx.abs_diff(target)))
            .map(|(idx, _)| idx);
        if let Some(idx) = candidate {
            remaining.remove(idx);
            base = row(&remaining, screen, GAP);
            continue;
        }
        // No optional widgets remain. Shift the grown panel only as far as
        // needed to keep both sides visible, if the fixed islands fit at all.
        let Some(at) = base.iter().position(|p| p.kind == who) else { return result };
        let left: f32 = base[..at].iter().map(|p| p.w + GAP).sum();
        let right: f32 = base[at + 1..].iter().map(|p| p.w + GAP).sum();
        let min = MARGIN + left;
        let max = screen - MARGIN - width - right;
        if min > max { return result; }
        let x = (base[at].x + (base[at].w - width) * 0.5).clamp(min, max);
        base[at].x = x - (base[at].w - width) * 0.5;
        return grow(&base, who, width, 0.5, screen, GAP, MARGIN);
    }
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = f32::from(st.cfg.bar.edge_gap) + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let depth = bar_depth(st);
    let bottom = ctx.h - depth;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(depth - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let depth = reserved_depth(st);
    if if bottom { y > ctx.h - depth } else { y < depth } {
        return above(st, ctx, rect(x, if bottom { ctx.h - depth } else { depth }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

/// The quick search: its line stays where it is while the list under it grows.
pub fn upper(ctx: Ctx, s: (f32, f32)) -> Rect {
    let y = (ctx.h * 0.2).min(ctx.h - s.1 - MARGIN).max(MARGIN);
    rect(((ctx.w - s.0) / 2.0).round(), y.round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn resting_pills_keep_their_shared_edge_and_main_pill_size() {
        let sh = shared();
        for edge in [Edge::Top, Edge::Bottom] {
            for (size, height) in [(smooth_core::config::Size::Small, 40.0), (smooth_core::config::Size::Normal, 46.0), (smooth_core::config::Size::Large, 46.0)] {
              for desktop_expand in [false, true] {
                let (mut ctx, mut st) = screen(1920.0, 1080.0);
                st.cfg.bar.edge = edge;
                st.cfg.general.size = size;
                st.cfg.bar.desktop_expand = desktop_expand;
                let placed = islands(&st, &sh, &mut ctx, None);
                let first = placed.first().unwrap().1;
                for (kind, r) in placed {
                    assert_eq!(r.h, if kind == Island::Pill { bar::PILL_H } else { height }, "{kind:?}");
                    match edge {
                        Edge::Bottom => assert_eq!(r.bottom(), first.bottom(), "{kind:?}"),
                        Edge::Top => assert_eq!(r.y, first.y, "{kind:?}"),
                    }
                }
              }
            }
        }
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn each_expanded_panel_stays_centered_on_its_own_pill() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.order.push(Island::Github);
        let row = islands(&st, &sh, &mut ctx, None);
        for island in [Island::Pill, Island::Apps, Island::Status, Island::Github] {
            let original = row.iter().find(|(i, _)| *i == island).unwrap().1;
            let expanded = islands(&st, &sh, &mut ctx, Some((island, (400.0, 500.0))));
            let panel = expanded.iter().find(|(i, _)| *i == island).unwrap().1;
            assert!((panel.cx() - original.cx()).abs() <= 1.0, "{island:?}: {original:?} -> {panel:?}");
        }
    }
    #[test]
    fn full_month_calendar_fits_a_short_screen_without_panicking() {
        let sh = shared();
        let (ctx, st) = screen(900.0, 500.0);
        assert!(st.month);
        let (_, h) = crate::views::home::size(&st, &sh, ctx);
        assert!(h <= ctx.h - 24.0);
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::rest_height(&st) - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.order.retain(|i| *i != Island::ShowDesktop);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn growing_memory_keeps_start_and_apps_visible() {
        let items = [
            Item { kind: Island::Apps, w: 360.0 },
            Item { kind: Island::Github, w: 170.0 },
            Item { kind: Island::Memory, w: 100.0 },
            Item { kind: Island::Pill, w: 250.0 },
            Item { kind: Island::Status, w: 190.0 },
        ];
        let screen = 1200.0;
        let before = row(&items, screen, GAP);
        let after = grow_keeping_fixed(&items, &before, Island::Memory, 340.0, screen);
        for required in [Island::Apps, Island::Pill, Island::Status, Island::Memory] {
            assert!(after.iter().any(|p| p.kind == required), "missing {required:?}: {after:?}");
        }
        assert!(after.iter().all(|p| p.x >= MARGIN && p.x + p.w <= screen - MARGIN));
        assert!(after.windows(2).all(|p| p[0].x + p[0].w + GAP <= p[1].x));
    }

    #[test]
    fn expanded_memory_preserves_apps_with_many_open_windows() {
        let sh = shared();
        for screen_width in [1024.0, 1366.0, 1536.0, 1920.0] {
            let (mut ctx, mut st) = screen(screen_width, 900.0);
            st.cfg.bar.order = vec![Island::Apps, Island::Github, Island::Memory, Island::Pill, Island::ScreenTime, Island::Ai, Island::Network, Island::Status];
            st.tasks = (0..20).map(|i| smooth_core::tasks::Task { id: format!("test:{i}"), windows: vec![i + 1], pinned: false }).collect();
            let laid_out = islands(&st, &sh, &mut ctx, Some((Island::Memory, (340.0, 500.0))));
            for required in [Island::Apps, Island::Memory, Island::Pill, Island::Status] {
                assert!(laid_out.iter().any(|(island, _)| *island == required), "{required:?} missing at {screen_width}: {laid_out:?}");
            }
        }
    }

    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn the_quick_search_keeps_its_line_in_place() {
        let ctx = screen(1920.0, 1080.0).0;
        let (line, list) = (upper(ctx, (680.0, 60.0)), upper(ctx, (680.0, 520.0)));
        assert_eq!((line.x, line.y), (list.x, list.y));
        let r = upper(screen(1024.0, 560.0).0, (680.0, 520.0));
        assert!(r.y >= MARGIN && r.bottom() <= 560.0);
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
