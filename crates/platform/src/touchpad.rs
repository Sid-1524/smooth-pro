//! Three- and four-finger precision-touchpad gestures for the standalone shell.
//! Raw contacts stay on this thread; only recognized gestures leave it.
use crate::Post;
use std::{cell::RefCell, collections::HashMap, mem::{offset_of, size_of}, ptr::null_mut, sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}, time::{Duration, Instant}};
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub static ENABLED: AtomicBool = AtomicBool::new(true);
static CONTROLLER_ACTIVE: AtomicBool = AtomicBool::new(false);
static RAW_ACTIVE: AtomicBool = AtomicBool::new(false);
static RAW_LAST: AtomicU64 = AtomicU64::new(0);
pub(crate) fn raw_in_progress() -> bool {
    if RAW_ACTIVE.load(Relaxed) && unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }.saturating_sub(RAW_LAST.load(Relaxed)) > 3000 {
        RAW_ACTIVE.store(false, Relaxed);
    }
    RAW_ACTIVE.load(Relaxed)
}
#[cfg(debug_assertions)]
static DIAG: [std::sync::atomic::AtomicUsize; 9] = [const { std::sync::atomic::AtomicUsize::new(0) }; 9];
#[cfg(debug_assertions)]
pub fn diagnostic() -> [usize; 9] { std::array::from_fn(|i| DIAG[i].load(Relaxed)) }
macro_rules! count { ($i:expr) => { #[cfg(debug_assertions)] { DIAG[$i].fetch_add(1, Relaxed); } }; }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction { Left, Right, Up, Down }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swipe { pub fingers: u8, pub direction: Direction }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture { Swipe(Swipe), Step(i32), Lift, ThreeFingerTap }
/// Keep the same source through the whole gesture even if opening the switcher changes focus.
fn forward_raw(gesture: Gesture, ignore: &mut bool, controller: bool, own_foreground: bool) -> bool {
    // The foreground controller already handles its own three-finger actions.
    if gesture == Gesture::ThreeFingerTap { return !(controller && own_foreground); }
    if matches!(gesture, Gesture::Swipe(_)) { *ignore = controller && own_foreground; }
    let forward = !*ignore;
    if gesture == Gesture::Lift { *ignore = false; }
    forward
}
#[derive(Clone, Copy, Debug)]
struct Contact { id: u32, x: f32, y: f32, down: bool }

/// A swipe fires once, only when the same contacts move together far enough.
#[derive(Default)]
struct Recognizer {
    start: Option<(Instant, Vec<u32>, f32, f32)>,
    fired: bool,
    active: Option<(Direction, f32)>,
    last: Option<Instant>,
    tap: Option<(Instant, Vec<Contact>)>,
    tap_rejected: bool,
    most: usize,
}
impl Recognizer {
    fn frame(&mut self, contacts: &[Contact], now: Instant) -> Option<Gesture> {
        let mut down: Vec<_> = contacts.iter().filter(|c| c.down).copied().collect();
        down.sort_by_key(|c| c.id);
        down.dedup_by_key(|c| c.id);
        let gap = self.last.is_some_and(|t| now.duration_since(t) >= Duration::from_millis(750));
        self.last = Some(now);
        self.most = self.most.max(down.len());
        if down.len() < 3 {
            let lifted = self.active.take().is_some();
            let tap = !lifted && !self.fired && !self.tap_rejected && self.most == 3
                && self.tap.take().is_some_and(|(at, initial)| {
                    now.duration_since(at) <= Duration::from_millis(300)
                        && down.iter().all(|c| initial.iter().any(|a| a.id == c.id && (a.x - c.x).hypot(a.y - c.y) <= 0.035))
                });
            if tap { self.fired = true; }
            // A partial lift ends the tap attempt; a finger joining again is not a new tap.
            if self.most >= 3 { self.tap = None; self.tap_rejected = true; }
            if down.is_empty() {
                self.start = None;
                self.fired = false;
                self.tap = None;
                self.tap_rejected = false;
                self.most = 0;
            }
            return if lifted { Some(Gesture::Lift) } else if tap { Some(Gesture::ThreeFingerTap) } else { None };
        }
        if self.most > 3 { self.tap = None; self.tap_rejected = true; }
        if gap && self.active.is_none() { self.start = None; self.fired = false; self.tap = None; self.tap_rejected = true; }
        if down.len() > 4 { self.start = None; self.fired = true; return None; }
        if down.len() == 3 && !self.fired && !self.tap_rejected {
            match &self.tap {
                None => self.tap = Some((now, down.clone())),
                Some((_, initial)) if initial.iter().zip(&down).any(|(a, b)| a.id != b.id || (a.x - b.x).hypot(a.y - b.y) > 0.035) => {
                    self.tap = None;
                    self.tap_rejected = true;
                }
                _ => {}
            }
        }
        let ids: Vec<_> = down.iter().map(|c| c.id).collect();
        let x = down.iter().map(|c| c.x).sum::<f32>() / down.len() as f32;
        let y = down.iter().map(|c| c.y).sum::<f32>() / down.len() as f32;
        let Some((at, old, x0, y0)) = &self.start else {
            self.start = Some((now, ids, x, y));
            return None;
        };
        if *old != ids {
            if self.active.is_some() { return None; }
            self.start = Some((now, ids, x, y));
            return None;
        }
        if self.active.is_none() && (self.fired || now.duration_since(*at) > Duration::from_millis(1600)) {
            // A stationary hand should not turn into a late swipe.
            self.fired = true;
            return None;
        }
        let (dx, dy) = (x - *x0, y - *y0);
        if let Some((dir, last)) = self.active.as_mut() {
            let distance = match dir { Direction::Left => -dx, Direction::Right => dx, Direction::Up => -dy, Direction::Down => dy };
            let steps = ((distance - *last) / 0.075) as i32;
            if steps != 0 { *last += steps as f32 * 0.075; return Some(Gesture::Step(steps)); }
            return None;
        }
        let (ax, ay) = (dx.abs(), dy.abs());
        // Give a fourth finger time to join before deciding which gesture it is.
        if now.duration_since(*at) < Duration::from_millis(45) { return None; }
        let direction = if ax >= 0.07 && ax > ay * 1.25 {
            if dx < 0.0 { Direction::Left } else { Direction::Right }
        } else if ay >= 0.07 && ay > ax * 1.25 {
            if dy < 0.0 { Direction::Up } else { Direction::Down }
        } else { return None };
        self.fired = true;
        let distance = match direction { Direction::Left => -dx, Direction::Right => dx, Direction::Up => -dy, Direction::Down => dy };
        self.active = Some((direction, distance));
        Some(Gesture::Swipe(Swipe { fingers: down.len() as u8, direction }))
    }
}

#[derive(Default)]
struct Frame {
    scan: Option<u32>,
    expected: usize,
    contacts: Vec<Contact>,
    done: bool,
}
struct Axis { link: u16, xmin: i32, xmax: i32, ymin: i32, ymax: i32 }
struct Device {
    data: Vec<u64>,
    axes: Vec<Axis>,
    frame: Frame,
    recognizer: Recognizer,
    ignore_gesture: bool,
}
impl Device {
    unsafe fn new(h: HANDLE) -> Option<Self> {
        let mut info = RID_DEVICE_INFO::default();
        info.cbSize = size_of::<RID_DEVICE_INFO>() as u32;
        let mut n = info.cbSize;
        if GetRawInputDeviceInfoW(h, RIDI_DEVICEINFO, &mut info as *mut _ as _, &mut n) == u32::MAX || info.dwType != RIM_TYPEHID { return None; }
        let hid = info.Anonymous.hid;
        if hid.usUsagePage != 0x0d || hid.usUsage != 0x05 { return None; }
        let mut n = 0;
        if GetRawInputDeviceInfoW(h, RIDI_PREPARSEDDATA, null_mut(), &mut n) == u32::MAX || n == 0 || n > 1024 * 1024 { return None; }
        let mut data = vec![0u64; (n as usize).div_ceil(8)];
        if GetRawInputDeviceInfoW(h, RIDI_PREPARSEDDATA, data.as_mut_ptr() as _, &mut n) == u32::MAX { return None; }
        let pp = data.as_mut_ptr() as PHIDP_PREPARSED_DATA;
        let mut caps = HIDP_CAPS::default();
        if HidP_GetCaps(pp, &mut caps) < 0 || caps.NumberInputValueCaps > 1024 { return None; }
        let mut values = vec![HIDP_VALUE_CAPS::default(); caps.NumberInputValueCaps as usize];
        let mut n = caps.NumberInputValueCaps;
        if HidP_GetValueCaps(HidP_Input, values.as_mut_ptr(), &mut n, pp) < 0 { return None; }
        values.truncate(n as usize);
        let usage = |c: &HIDP_VALUE_CAPS| if c.IsRange { c.Anonymous.Range.UsageMin } else { c.Anonymous.NotRange.Usage };
        let mut axes = vec![];
        for x in values.iter().filter(|c| c.UsagePage == 1 && usage(c) == 0x30) {
            if let Some(y) = values.iter().find(|c| c.UsagePage == 1 && usage(c) == 0x31 && c.LinkCollection == x.LinkCollection && c.ReportID == x.ReportID) {
                if x.LogicalMax > x.LogicalMin && y.LogicalMax > y.LogicalMin {
                    axes.push(Axis { link: x.LinkCollection, xmin: x.LogicalMin, xmax: x.LogicalMax, ymin: y.LogicalMin, ymax: y.LogicalMax });
                }
            }
        }
        (!axes.is_empty()).then_some(Self { data, axes, frame: Frame::default(), recognizer: Recognizer::default(), ignore_gesture: false })
    }
    unsafe fn report(&mut self, bytes: &[u8], now: Instant) -> Option<Gesture> {
        count!(2);
        if bytes.is_empty() || bytes.len() > 65536 { return None; }
        let pp = self.data.as_mut_ptr() as PHIDP_PREPARSED_DATA;
        let get = |page, link, usage| {
            let mut value = 0;
            (HidP_GetUsageValue(HidP_Input, page, link, usage, &mut value, pp, bytes.as_ptr(), bytes.len() as u32) >= 0).then_some(value)
        };
        let count = get(0x0d, 0, 0x54)? as usize;
        count!(3);
        if count >= 3 { count!(4); }
        let scan = get(0x0d, 0, 0x56);
        if self.frame.scan != scan || (scan.is_none() && (count > 0 || self.frame.done)) {
            self.frame = Frame { scan, ..Default::default() };
        }
        if count > 5 { self.frame = Frame::default(); return None; }
        if count > 0 { self.frame.expected = count; }
        if self.frame.done { return None; }
        for axis in &self.axes {
            let Some(id) = get(0x0d, axis.link, 0x51) else { continue };
            let (Some(x), Some(y)) = (get(1, axis.link, 0x30), get(1, axis.link, 0x31)) else { continue };
            count!(5);
            let mut usages = [USAGE_AND_PAGE::default(); 32];
            let mut n = usages.len() as u32;
            if HidP_GetUsagesEx(HidP_Input, axis.link, usages.as_mut_ptr(), &mut n, pp, bytes.as_ptr(), bytes.len() as u32) < 0 { continue; }
            count!(6);
            let down = usages[..(n as usize).min(usages.len())].iter().any(|u| u.UsagePage == 0x0d && u.Usage == 0x42);
            if down { count!(7); }
            let norm = |v: u32, min: i32, max: i32| ((v as f32 - min as f32) / (max - min) as f32).clamp(0.0, 1.0);
            let c = Contact { id, x: norm(x, axis.xmin, axis.xmax), y: norm(y, axis.ymin, axis.ymax), down };
            if let Some(old) = self.frame.contacts.iter_mut().find(|old| old.id == id) { *old = c; } else { self.frame.contacts.push(c); }
        }
        if self.frame.expected == 0 {
            // A zero-count frame with a released contact closes the previous gesture.
            if self.frame.contacts.iter().all(|c| !c.down) {
                self.frame.done = true;
                return self.recognizer.frame(&[], now);
            }
            return None;
        }
        if self.frame.contacts.len() < self.frame.expected { return None; }
        self.frame.done = true;
        count!(8);
        self.recognizer.frame(&self.frame.contacts, now)
    }
}

struct Reader { devices: HashMap<isize, Option<Device>>, post: Post<Gesture> }
thread_local! {
    static READER: RefCell<Option<Reader>> = const { RefCell::new(None) };
    static CONTROLLER: RefCell<Option<crate::touchpad_controller::Controller>> = const { RefCell::new(None) };
    static CONTROLLER_ENABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
unsafe extern "system" fn window(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_TIMER {
        let enabled = ENABLED.load(Relaxed);
        CONTROLLER.with_borrow(|slot| { if let Some(c) = slot { c.release_if_unfocused(); } });
        if !enabled && RAW_ACTIVE.swap(false, Relaxed) {
            READER.with_borrow(|r| { if let Some(r) = r { (r.post)(Gesture::Lift); } });
        }
        if CONTROLLER_ENABLED.with(|v| v.get()) != enabled {
            CONTROLLER.with_borrow_mut(|slot| {
                if slot.as_ref().is_some_and(|c| !c.set_enabled(enabled)) {
                    *slot = None;
                    CONTROLLER_ACTIVE.store(false, Relaxed);
                }
            });
            CONTROLLER_ENABLED.with(|v| v.set(enabled));
        }
    }
    if msg == WM_INPUT && ENABLED.load(Relaxed) {
        READER.with_borrow_mut(|slot| {
            if let Some(reader) = slot.as_mut() { reader.input(l as HRAWINPUT); }
        });
    }
    DefWindowProcW(h, msg, w, l)
}
impl Reader {
    unsafe fn input(&mut self, raw: HRAWINPUT) {
        count!(0);
        let mut bytes = 0;
        if GetRawInputData(raw, RID_INPUT, null_mut(), &mut bytes, size_of::<RAWINPUTHEADER>() as u32) != 0
            || bytes < (size_of::<RAWINPUTHEADER>() + 8) as u32 || bytes > 1024 * 1024 { return; }
        let mut data = vec![0u64; (bytes as usize).div_ceil(8)];
        if GetRawInputData(raw, RID_INPUT, data.as_mut_ptr() as _, &mut bytes, size_of::<RAWINPUTHEADER>() as u32) != bytes { return; }
        let input = &*(data.as_ptr() as *const RAWINPUT);
        if input.header.dwType != RIM_TYPEHID { return; }
        let raw_hid = input.data.hid;
        let offset = offset_of!(RAWINPUT, data) + offset_of!(RAWHID, bRawData);
        let Some(total) = (raw_hid.dwSizeHid as usize).checked_mul(raw_hid.dwCount as usize) else { return };
        if raw_hid.dwSizeHid == 0 || offset.checked_add(total).is_none_or(|n| n > bytes as usize) { return; }
        let Some(device) = self.devices.entry(input.header.hDevice as isize).or_insert_with(|| Device::new(input.header.hDevice)).as_mut() else { return };
        count!(1);
        let payload = std::slice::from_raw_parts((data.as_ptr() as *const u8).add(offset), total);
        for report in payload.chunks_exact(raw_hid.dwSizeHid as usize) {
            let gesture = device.report(report, Instant::now());
            if let Some(gesture) = gesture {
                let mut foreground = 0u32;
                GetWindowThreadProcessId(GetForegroundWindow(), &mut foreground);
                let forward = forward_raw(gesture, &mut device.ignore_gesture, CONTROLLER_ACTIVE.load(Relaxed), foreground == std::process::id());
                if matches!(gesture, Gesture::Swipe(_)) && forward { RAW_ACTIVE.store(true, Relaxed); }
                if forward {
                    if gesture == Gesture::ThreeFingerTap {
                        crate::touchpad_controller::middle_button(true);
                        crate::touchpad_controller::middle_button(false);
                    } else {
                        (self.post)(gesture);
                    }
                }
                if gesture == Gesture::Lift { RAW_ACTIVE.store(false, Relaxed); }
            }
            if RAW_ACTIVE.load(Relaxed) && device.recognizer.active.is_some() && !device.ignore_gesture {
                RAW_LAST.store(windows::Win32::System::SystemInformation::GetTickCount64(), Relaxed);
            }
        }
    }
}

/// Runs on its own message thread. It does not suppress mouse, keyboard, or system touchpad input.
pub fn start(post: Post<Gesture>) {
    crate::util::thread("touchpad", move || unsafe {
        let status = |message: &str| {
            let _ = std::fs::write(crate::util::data_dir().join("touchpad-status.txt"), format!("pid={} {message}\n", std::process::id()));
        };
        status("starting");
        READER.with_borrow_mut(|r| *r = Some(Reader { devices: HashMap::new(), post: post.clone() }));
        let name: Vec<u16> = "SmoothTouchpadInput\0".encode_utf16().collect();
        let wc = WNDCLASSW { lpfnWndProc: Some(window), lpszClassName: name.as_ptr(), ..Default::default() };
        if RegisterClassW(&wc) == 0 { status("window class registration failed"); return; }
        let h = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), null_mut(), null_mut());
        if h.is_null() { status("window creation failed"); return; }
        let device = RAWINPUTDEVICE { usUsagePage: 0x0d, usUsage: 0x05, dwFlags: RIDEV_INPUTSINK, hwndTarget: h };
        if RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 { status("raw input registration failed"); return; }
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
        match crate::touchpad_controller::Controller::new(post) {
            Ok(Some(controller)) => {
                CONTROLLER_ENABLED.with(|v| v.set(ENABLED.load(Relaxed)));
                CONTROLLER.with_borrow_mut(|slot| *slot = Some(controller));
                CONTROLLER_ACTIVE.store(true, Relaxed);
                status("listening; foreground controller active");
            }
            Ok(None) => status("listening; foreground controller unsupported"),
            Err(e) => status(&format!("listening; foreground controller unavailable ({:#010x})", e.code().0)),
        }
        let _ = SetTimer(h, 1, 250, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn contacts(n: u32, x: f32, y: f32) -> Vec<Contact> {
        (0..n).map(|id| Contact { id, x: x + id as f32 * 0.02, y, down: true }).collect()
    }
    #[test]
    fn swipes_fire_once_and_rearm_after_release() {
        let now = Instant::now();
        for (x, y, expected) in [(0.2, 0.0, Direction::Right), (-0.2, 0.0, Direction::Left), (0.0, -0.2, Direction::Up), (0.0, 0.2, Direction::Down)] {
            let mut r = Recognizer::default();
            assert_eq!(r.frame(&contacts(3, 0.4, 0.4), now), None);
            assert_eq!(r.frame(&contacts(3, 0.4 + x, 0.4 + y), now + Duration::from_millis(100)), Some(Gesture::Swipe(Swipe { fingers: 3, direction: expected })));
            assert_eq!(r.frame(&contacts(3, 0.4 + x, 0.4 + y), now + Duration::from_millis(120)), None);
            assert_eq!(r.frame(&[], now + Duration::from_millis(130)), Some(Gesture::Lift));
            assert_eq!(r.frame(&contacts(3, 0.4, 0.4), now + Duration::from_millis(140)), None);
            assert_eq!(r.frame(&contacts(3, 0.4 + x, 0.4 + y), now + Duration::from_millis(150)), None);
            r.frame(&[], now + Duration::from_millis(160));
            r.frame(&contacts(4, 0.4, 0.4), now + Duration::from_millis(320));
            assert_eq!(r.frame(&contacts(4, 0.4 + x, 0.4 + y), now + Duration::from_millis(420)), Some(Gesture::Swipe(Swipe { fingers: 4, direction: expected })));
        }
    }
    #[test]
    fn resting_fingers_and_diagonal_movement_do_not_fire() {
        let now = Instant::now();
        let mut r = Recognizer::default();
        r.frame(&contacts(3, 0.4, 0.4), now);
        assert_eq!(r.frame(&contacts(3, 0.6, 0.6), now + Duration::from_millis(100)), None);
        assert_eq!(r.frame(&contacts(3, 0.7, 0.4), now + Duration::from_secs(2)), None);
    }
    #[test]
    fn further_movement_steps_both_ways_until_the_fingers_lift() {
        let now = Instant::now();
        let mut r = Recognizer::default();
        r.frame(&contacts(3, 0.2, 0.4), now);
        assert_eq!(r.frame(&contacts(3, 0.3, 0.4), now + Duration::from_millis(80)), Some(Gesture::Swipe(Swipe { fingers: 3, direction: Direction::Right })));
        assert_eq!(r.frame(&contacts(3, 0.46, 0.4), now + Duration::from_millis(100)), Some(Gesture::Step(2)));
        assert_eq!(r.frame(&contacts(3, 0.28, 0.4), now + Duration::from_millis(120)), Some(Gesture::Step(-2)));
        assert_eq!(r.frame(&contacts(2, 0.28, 0.4), now + Duration::from_millis(140)), Some(Gesture::Lift));
        assert_eq!(r.frame(&[], now + Duration::from_millis(160)), None);
    }
    #[test]
    fn short_three_finger_tap_fires_once_after_lifting() {
        let now = Instant::now();
        let mut r = Recognizer::default();
        assert_eq!(r.frame(&contacts(3, 0.4, 0.4), now), None);
        assert_eq!(r.frame(&contacts(3, 0.405, 0.4), now + Duration::from_millis(70)), None);
        assert_eq!(r.frame(&contacts(2, 0.405, 0.4), now + Duration::from_millis(110)), Some(Gesture::ThreeFingerTap));
        assert_eq!(r.frame(&[], now + Duration::from_millis(130)), None);
    }

    #[test]
    fn long_moving_and_four_finger_contacts_are_not_taps() {
        let now = Instant::now();
        let mut long = Recognizer::default();
        long.frame(&contacts(3, 0.4, 0.4), now);
        assert_eq!(long.frame(&[], now + Duration::from_millis(350)), None);
        let mut moving = Recognizer::default();
        moving.frame(&contacts(3, 0.4, 0.4), now);
        moving.frame(&contacts(3, 0.445, 0.4), now + Duration::from_millis(80));
        assert_eq!(moving.frame(&[], now + Duration::from_millis(120)), None);
        let mut moving_on_lift = Recognizer::default();
        moving_on_lift.frame(&contacts(3, 0.4, 0.4), now);
        assert_eq!(moving_on_lift.frame(&contacts(2, 0.5, 0.4), now + Duration::from_millis(90)), None);
        let mut rejoin = Recognizer::default();
        rejoin.frame(&contacts(3, 0.4, 0.4), now);
        rejoin.frame(&contacts(2, 0.5, 0.4), now + Duration::from_millis(90));
        rejoin.frame(&contacts(3, 0.5, 0.4), now + Duration::from_millis(120));
        assert_ne!(rejoin.frame(&[], now + Duration::from_millis(150)), Some(Gesture::ThreeFingerTap));
        let mut four = Recognizer::default();
        four.frame(&contacts(3, 0.4, 0.4), now);
        four.frame(&contacts(4, 0.4, 0.4), now + Duration::from_millis(20));
        four.frame(&contacts(3, 0.4, 0.4), now + Duration::from_millis(50));
        assert_eq!(four.frame(&[], now + Duration::from_millis(100)), None);
    }

    #[test]
    fn foreground_controller_and_raw_tap_do_not_both_fire() {
        let mut ignore = false;
        assert!(!forward_raw(Gesture::ThreeFingerTap, &mut ignore, true, true));
        assert!(forward_raw(Gesture::ThreeFingerTap, &mut ignore, true, false));
        assert!(forward_raw(Gesture::ThreeFingerTap, &mut ignore, false, true));
    }

    #[test]
    fn a_fourth_finger_can_join_without_triggering_a_three_finger_swipe() {
        let now = Instant::now();
        let mut r = Recognizer::default();
        r.frame(&contacts(3, 0.2, 0.4), now);
        assert_eq!(r.frame(&contacts(3, 0.3, 0.4), now + Duration::from_millis(20)), None);
        assert_eq!(r.frame(&contacts(4, 0.3, 0.4), now + Duration::from_millis(30)), None);
        assert_eq!(r.frame(&contacts(4, 0.4, 0.4), now + Duration::from_millis(90)), Some(Gesture::Swipe(Swipe { fingers: 4, direction: Direction::Right })));
    }
    #[test]
    fn switching_focus_does_not_duplicate_or_lose_the_rest_of_a_swipe() {
        let swipe = Gesture::Swipe(Swipe { fingers: 3, direction: Direction::Left });
        let mut ignore = false;
        assert!(forward_raw(swipe, &mut ignore, true, false));
        assert!(forward_raw(Gesture::Step(1), &mut ignore, true, true));
        assert!(forward_raw(Gesture::Lift, &mut ignore, true, true));
        assert!(!forward_raw(swipe, &mut ignore, true, true));
        assert!(!forward_raw(Gesture::Step(1), &mut ignore, true, false));
        assert!(!forward_raw(Gesture::Lift, &mut ignore, true, false));
        assert!(forward_raw(swipe, &mut ignore, false, true));
    }
}
