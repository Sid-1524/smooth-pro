//! What moves from one state to the next: highlights, switches, the marker of the page, a new page. A value goes to where
//! it should on a spring, those of the bar, so it can turn back at any moment without a jump, and only the places it is seen at are painted meanwhile. At rest nothing runs.
use super::R;
use smooth_motion::{Animated, Spring};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;
use winapi::shared::windef::HWND;

pub const TIMER: usize = 80;

/// Highlights come at once and leave a little slower.
const LIGHT: (Spring, Spring) = (Spring::new(32.0, 1.0), Spring::new(20.0, 1.0));
/// A marker or a switch on its way.
const FOLLOW: Spring = Spring::new(22.0, 0.82);
/// What must not go too far: a page, a width, the wheel.
const CALM: Spring = Spring::new(24.0, 1.0);

#[derive(Default)]
struct Stage {
    moves: HashMap<u64, Animated>,
    again: Vec<R>,
}

impl Stage {
    fn go(&mut self, key: u64, first: f32, to: f32, spring: Spring, now: Instant, area: R) -> f32 {
        let m = match self.moves.get_mut(&key) {
            Some(m) => m,
            None if first == to => {
                if to != 0.0 {
                    self.moves.insert(key, Animated::new(to));
                }
                return to;
            }
            None => self.moves.entry(key).or_insert(Animated::new(first)),
        };
        if m.target() != to {
            m.go(now, to, Some(spring));
        }
        if m.settled(now) {
            m.set(to);
            if to == 0.0 {
                self.moves.remove(&key); // as if it had never been
            }
            return to;
        }
        self.again.push(area);
        m.value(now)
    }
}

thread_local!(static STAGE: RefCell<Stage> = RefCell::default());

fn number(what: impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    what.hash(&mut h);
    h.finish()
}

fn go(key: u64, first: f32, to: f32, spring: Spring, area: R) -> f32 {
    if !winrust_common::motion::enabled() {
        STAGE.with_borrow_mut(|s| s.moves.remove(&key));
        return to;
    }
    STAGE.with_borrow_mut(|s| s.go(key, first, to, spring, Instant::now(), area))
}

/// 0 to 1 while `on`, and back. `area` is where it shows.
pub fn glow(what: impl Hash, on: bool, area: R) -> f32 {
    go(number(what), 0.0, on as u8 as f32, if on { LIGHT.0 } else { LIGHT.1 }, area).clamp(0.0, 1.0)
}

fn glide_on(key: u64, to: f32, spring: Spring, area: R) -> f32 {
    // one more, for a value at rest at 0 is not kept
    go(key, to + 1.0, to + 1.0, spring, area) - 1.0
}
/// A value that glides to its new place. The first time it is simply there.
pub fn glide(what: impl Hash, to: f32, area: R) -> f32 {
    glide_on(number(what), to, FOLLOW, area)
}
/// The same without going too far.
pub fn slide(what: impl Hash, to: f32, area: R) -> f32 {
    glide_on(number(what), to, CALM, area)
}
/// The top and the bottom of a marker. The edge in front hurries, the other one follows, so it stretches on its way.
pub fn marker(what: impl Hash, top: f32, bottom: f32, area: R) -> (f32, f32) {
    let (a, b) = (number((&what, 0)), number((&what, 1)));
    let down = STAGE.with_borrow(|s| s.moves.get(&a).is_some_and(|m| m.value(Instant::now()) - 1.0 < top));
    let (front, back) = (Spring::new(30.0, 0.9), Spring::new(20.0, 0.9));
    (glide_on(a, top, if down { back } else { front }, area), glide_on(b, bottom, if down { front } else { back }, area))
}
/// One highlight for several places: where it is and how bright. It glides from one to the next, and appears where the
/// pointer comes in.
pub fn follow(what: impl Hash, at: Option<f32>, area: R) -> Option<(f32, f32)> {
    let (place, light) = (number((&what, "at")), number((&what, "lit")));
    let known = STAGE.with_borrow_mut(|s| {
        if at.is_some() && !s.moves.contains_key(&light) {
            s.moves.remove(&place);
        }
        s.moves.get(&place).map(|m| m.target() - 1.0)
    });
    let lit = go(light, 0.0, at.is_some() as u8 as f32, if at.is_some() { LIGHT.0 } else { LIGHT.1 }, area).clamp(0.0, 1.0);
    let to = at.or(known)?;
    (lit > 0.0).then(|| (glide_on(place, to, FOLLOW, area), lit))
}

/// 0 to 1 each time `what` in this `place` is another one than before.
pub fn fresh(place: &'static str, what: impl Hash, area: R) -> f32 {
    thread_local!(static SEEN: RefCell<HashMap<&'static str, (u64, f32)>> = RefCell::default());
    let id = number(what);
    // every change goes one further, so the way from one whole number to the next is the way in
    let goal = SEEN.with_borrow_mut(|s| {
        let e = s.entry(place).or_insert((id, 1.0));
        if e.0 != id {
            *e = (id, if e.1 >= 1000.0 { 1.0 } else { e.1 + 1.0 });
        }
        e.1
    });
    let v = go(number(place), goal, goal, CALM, area);
    (1.0 - (goal - v).abs()).clamp(0.0, 1.0)
}

/// A page on its way after the wheel was turned.
pub struct Wheel {
    way: Animated,
    /// Where it was put last. Whoever puts the page elsewhere ends the way.
    shown: f64,
}
impl Wheel {
    /// `by` further than where it is heading, within 0 and `max`.
    pub fn turn(on: &mut Option<Wheel>, scroll: &mut f64, by: f64, max: f64) {
        let was = on.take().filter(|w| w.shown == *scroll).unwrap_or_else(|| Wheel { way: Animated::new(*scroll as f32), shown: *scroll });
        let to = (was.way.target() as f64 + by).clamp(0.0, max.max(0.0));
        if !winrust_common::motion::enabled() {
            *scroll = to;
            return;
        }
        let mut w = was;
        w.way.go(Instant::now(), to as f32, Some(Spring::new(28.0, 1.0)));
        *on = Some(w);
    }
    /// Before a paint.
    pub fn step(on: &mut Option<Wheel>, scroll: &mut f64, area: R) {
        let now = Instant::now();
        let Some(w) = on.as_mut().filter(|w| w.shown == *scroll) else {
            *on = None;
            return;
        };
        if w.way.left(now, 1.5).is_zero() {
            *scroll = w.way.target() as f64;
            *on = None;
            return;
        }
        w.shown = w.way.value(now) as f64;
        *scroll = w.shown;
        STAGE.with_borrow_mut(|s| s.again.push(area));
    }
}

/// After a paint: another frame, if something still moves.
pub fn painted(h: HWND) {
    if STAGE.with_borrow(|s| !s.again.is_empty()) {
        unsafe { winrust_common::frames::next(h as _, TIMER) };
    }
}

/// The next frame is due: only what moves is painted.
pub fn tick(h: HWND) {
    for r in STAGE.with_borrow_mut(|s| std::mem::take(&mut s.again)) {
        crate::sys::invalidate(h, &r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_value_arrives_turns_back_and_rests() {
        let (mut s, t, r, sp) = (Stage::default(), Instant::now(), R::new(0, 0, 1, 1), LIGHT.0);
        let at = |ms| t + Duration::from_millis(ms);
        assert_eq!(s.go(1, 0.0, 0.0, sp, t, r), 0.0);
        assert!(s.moves.is_empty() && s.again.is_empty(), "nothing to do");
        assert_eq!(s.go(1, 0.0, 1.0, sp, t, r), 0.0);
        let half = s.go(1, 0.0, 1.0, sp, at(50), r);
        assert!(half > 0.3 && half < 1.0);
        let back = s.go(1, 0.0, 0.0, sp, at(50), r);
        assert!((back - half).abs() < 0.01, "it turns where it is");
        assert_eq!(s.go(1, 0.0, 0.0, sp, at(400), r), 0.0);
        assert!(s.moves.is_empty());
        // a switch that is on when the page opens does not move
        s.again.clear();
        assert_eq!((s.go(2, 1.0, 1.0, sp, t, r), s.again.len()), (1.0, 0));
        assert_eq!(s.go(2, 0.0, 0.0, sp, at(5), r), 1.0);
        assert_eq!(s.again.len(), 1);
    }

    #[test]
    fn the_wheel_adds_up_and_stops_at_the_ends() {
        let (mut w, mut at, r) = (None, 0.0, R::new(0, 0, 1, 1));
        Wheel::turn(&mut w, &mut at, 100.0, 150.0);
        Wheel::turn(&mut w, &mut at, 100.0, 150.0);
        if let Some(w) = &w {
            assert_eq!(w.way.target(), 150.0);
            at = 20.0; // the scrollbar was taken
        }
        let mut other = w;
        Wheel::step(&mut other, &mut at, r);
        assert!(other.is_none());
    }
}
