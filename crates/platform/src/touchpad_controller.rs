//! Windows' foreground touchpad controller. Raw input remains necessary over other applications:
//! Windows routes controller events only to the foreground process.
use crate::{touchpad::{Direction, Gesture, Swipe, ENABLED}, Post};
use std::{collections::HashSet, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}}, time::{Duration, Instant}};
use windows::{Foundation::TypedEventHandler, UI::{Core::PointerEventArgs, Input::{GestureSettings, ManipulationCompletedEventArgs, ManipulationUpdatedEventArgs, PhysicalGestureRecognizer, TouchpadGesturesController, TouchpadGlobalAction, TouchpadGlobalActionEventArgs, TouchpadGlobalGestureKinds}}};

// Controller callbacks are delivered on the thread that created it; the recognizer is not Send.
thread_local! { static RECOGNIZER: std::cell::RefCell<Option<PhysicalGestureRecognizer>> = const { std::cell::RefCell::new(None) }; }

/// PhysicalGestureRecognizer uses device-relative units, 96 per inch. Track one interaction so
/// continued movement can advance the switcher and its eventual release commits the selection.
#[derive(Default)]
struct Interaction {
    contacts: HashSet<u32>,
    most: usize,
    joined: Option<Instant>,
    direction: Option<Direction>,
    step_from: f32,
}
impl Interaction {
    fn down(&mut self, id: u32, now: Instant) {
        if self.contacts.is_empty() { *self = Self::default(); }
        self.contacts.insert(id);
        if self.contacts.len() > self.most {
            self.most = self.contacts.len();
            self.joined = Some(now);
        }
    }
    fn up(&mut self, id: u32) { self.contacts.remove(&id); }
    fn motion(&mut self, x: f32, y: f32, now: Instant, complete: bool) -> Option<Gesture> {
        if !(3..=4).contains(&self.most) || !x.is_finite() || !y.is_finite() { return None; }
        if let Some(dir) = self.direction {
            let distance = along(dir, x, y);
            let steps = ((distance - self.step_from) / 28.0) as i32;
            if steps != 0 { self.step_from += steps as f32 * 28.0; return Some(Gesture::Step(steps)); }
            return None;
        }
        if !complete && self.joined.is_some_and(|t| now.duration_since(t) < Duration::from_millis(45)) { return None; }
        let (ax, ay) = (x.abs(), y.abs());
        let dir = if ax >= 24.0 && ax > ay * 1.25 { if x < 0.0 { Direction::Left } else { Direction::Right } }
            else if ay >= 24.0 && ay > ax * 1.25 { if y < 0.0 { Direction::Up } else { Direction::Down } }
            else { return None };
        self.direction = Some(dir);
        self.step_from = along(dir, x, y);
        Some(Gesture::Swipe(Swipe { fingers: self.most as u8, direction: dir }))
    }
}
fn along(dir: Direction, x: f32, y: f32) -> f32 {
    match dir { Direction::Left => -x, Direction::Right => x, Direction::Up => -y, Direction::Down => y }
}

pub(crate) fn middle_button(down: bool) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let flags = if down { MOUSEEVENTF_MIDDLEDOWN } else { MOUSEEVENTF_MIDDLEUP };
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } } };
    unsafe { let _ = SendInput(&[input], std::mem::size_of::<INPUT>() as i32); }
}

pub struct Controller { controller: TouchpadGesturesController, recognizer: PhysicalGestureRecognizer, pressed: Arc<AtomicBool>, interaction: Arc<Mutex<Interaction>> }
impl Controller {
    pub fn new(post: Post<Gesture>) -> windows::core::Result<Option<Self>> {
        if !TouchpadGesturesController::IsSupported().unwrap_or(false) { return Ok(None); }
        let recognizer = PhysicalGestureRecognizer::new()?;
        recognizer.SetGestureSettings(GestureSettings::ManipulationTranslateX | GestureSettings::ManipulationTranslateY)?;
        recognizer.SetTranslationMinContactCount(3)?;
        recognizer.SetTranslationMaxContactCount(4)?;
        RECOGNIZER.with_borrow_mut(|r| *r = Some(recognizer.clone()));
        let controller = TouchpadGesturesController::CreateForProcess()?;
        controller.SetEnabled(false)?;
        controller.SetSupportedGestures(TouchpadGlobalGestureKinds::ThreeFingerManipulations | TouchpadGlobalGestureKinds::FourFingerManipulations | TouchpadGlobalGestureKinds::ThreeFingerActions)?;
        let state = Arc::new(Mutex::new(Interaction::default()));

        let s = state.clone();
        controller.PointerPressed(&TypedEventHandler::<TouchpadGesturesController, PointerEventArgs>::new(move |_, e| {
            if let Some(e) = e.as_ref() { if let Ok(p) = e.CurrentPoint() { if let Ok(id) = p.PointerId() { s.lock().unwrap().down(id, Instant::now()); } RECOGNIZER.with_borrow(|r| { if let Some(r) = r { let _ = r.ProcessDownEvent(&p); } }); } }
            Ok(())
        }))?;
        controller.PointerMoved(&TypedEventHandler::<TouchpadGesturesController, PointerEventArgs>::new(move |_, e| {
            if let Some(e) = e.as_ref() { if let Ok(points) = e.GetIntermediatePoints() { RECOGNIZER.with_borrow(|r| { if let Some(r) = r { let _ = r.ProcessMoveEvents(&points); } }); } }
            Ok(())
        }))?;
        let s = state.clone();
        controller.PointerReleased(&TypedEventHandler::<TouchpadGesturesController, PointerEventArgs>::new(move |_, e| {
            if let Some(e) = e.as_ref() { if let Ok(p) = e.CurrentPoint() { RECOGNIZER.with_borrow(|r| { if let Some(r) = r { let _ = r.ProcessUpEvent(&p); } }); if let Ok(id) = p.PointerId() { s.lock().unwrap().up(id); } } }
            Ok(())
        }))?;
        let (s, out) = (state.clone(), post.clone());
        recognizer.ManipulationUpdated(&TypedEventHandler::<PhysicalGestureRecognizer, ManipulationUpdatedEventArgs>::new(move |_, e| {
            if ENABLED.load(Relaxed) && !crate::touchpad::raw_in_progress() { if let Some(e) = e.as_ref() { if let Ok(m) = e.Cumulative() { if let Some(g) = s.lock().unwrap().motion(m.Translation.X, m.Translation.Y, Instant::now(), false) { out(g); } } } }
            Ok(())
        }))?;
        let (s, out) = (state.clone(), post);
        recognizer.ManipulationCompleted(&TypedEventHandler::<PhysicalGestureRecognizer, ManipulationCompletedEventArgs>::new(move |_, e| {
            let mut s = s.lock().unwrap();
            if ENABLED.load(Relaxed) && !crate::touchpad::raw_in_progress() {
                if let Some(e) = e.as_ref() { if let Ok(m) = e.Cumulative() { if let Some(g) = s.motion(m.Translation.X, m.Translation.Y, Instant::now(), true) { out(g); } } }
                if s.direction.is_some() { out(Gesture::Lift); }
            }
            s.direction = None;
            Ok(())
        }))?;
        let pressed = Arc::new(AtomicBool::new(false));
        let held = pressed.clone();
        controller.GlobalActionPerformed(&TypedEventHandler::<TouchpadGesturesController, TouchpadGlobalActionEventArgs>::new(move |_, e| {
            let action = e.as_ref().and_then(|e| e.Action().ok());
            if action == Some(TouchpadGlobalAction::ThreeFingerPressUp) && held.swap(false, Relaxed) {
                middle_button(false);
                return Ok(());
            }
            if ENABLED.load(Relaxed) && !crate::touchpad::raw_in_progress() {
                match action {
                    Some(TouchpadGlobalAction::ThreeFingerTap) if !held.load(Relaxed) => { middle_button(true); middle_button(false); }
                    Some(TouchpadGlobalAction::ThreeFingerPressDown) if !held.swap(true, Relaxed) => middle_button(true),
                    _ => {}
                }
            }
            Ok(())
        }))?;
        controller.SetEnabled(ENABLED.load(Relaxed))?;
        Ok(Some(Self { controller, recognizer, pressed, interaction: state }))
    }
    pub fn set_enabled(&self, on: bool) -> bool {
        if !on { self.cancel_interaction(); }
        self.controller.SetEnabled(on).is_ok()
    }
    pub fn release_if_unfocused(&self) {
        let mut pid = 0;
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow(), Some(&mut pid)); }
        if pid != std::process::id() { self.cancel_interaction(); }
    }
    fn cancel_interaction(&self) {
        if self.pressed.swap(false, Relaxed) { middle_button(false); }
        let active = {
            let mut state = self.interaction.lock().unwrap();
            let active = !state.contacts.is_empty() || state.direction.is_some();
            if active { *state = Interaction::default(); }
            active
        };
        if active { let _ = self.recognizer.CompleteGesture(); }
    }
}
impl Drop for Controller {
    fn drop(&mut self) { if self.pressed.swap(false, Relaxed) { middle_button(false); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_swipes_count_fingers_step_and_reject_diagonals() {
        let now = Instant::now();
        let mut s = Interaction::default();
        for id in 0..3 { s.down(id, now); }
        assert_eq!(s.motion(50.0, 50.0, now + Duration::from_millis(80), false), None);
        assert_eq!(s.motion(30.0, 2.0, now + Duration::from_millis(90), false), Some(Gesture::Swipe(Swipe { fingers: 3, direction: Direction::Right })));
        assert_eq!(s.motion(90.0, 2.0, now + Duration::from_millis(100), false), Some(Gesture::Step(2)));
        assert_eq!(s.motion(30.0, 2.0, now + Duration::from_millis(110), false), Some(Gesture::Step(-2)));
        for id in 0..3 { s.up(id); }
        for id in 0..4 { s.down(id, now + Duration::from_secs(1)); }
        assert_eq!(s.motion(-35.0, 0.0, now + Duration::from_millis(1020), false), None);
        assert_eq!(s.motion(-35.0, 0.0, now + Duration::from_millis(1020), true), Some(Gesture::Swipe(Swipe { fingers: 4, direction: Direction::Left })));
        for (y, dir) in [(-35.0, Direction::Up), (35.0, Direction::Down)] {
            let mut vertical = Interaction::default();
            for id in 0..4 { vertical.down(id, now); }
            assert_eq!(vertical.motion(0.0, y, now + Duration::from_millis(90), false), Some(Gesture::Swipe(Swipe { fingers: 4, direction: dir })));
        }
    }
    #[test]
    fn controller_can_be_created_when_windows_reports_support() {
        unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
        if TouchpadGesturesController::IsSupported().unwrap_or(false) {
            let controller = Controller::new(Arc::new(|_| {})).unwrap().expect("supported controller");
            assert!(controller.set_enabled(false));
        }
    }
}
