//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Calendar { Jalali, Gregorian, Dual });
impl Calendar {
    pub fn is_jalali(self) -> bool {
        matches!(self, Calendar::Jalali | Calendar::Dual)
    }
    pub fn is_dual(self) -> bool {
        self == Calendar::Dual
    }
}
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(StartIconSize { Normal, Compact, Large });
choice!(StartLayout { Sidebar, TopTabs });
choice!(MagnifyLevel { Normal, Subtle, Strong });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl MagnifyLevel {
    pub fn factor(self) -> f32 {
        match self {
            MagnifyLevel::Subtle => 1.18,
            MagnifyLevel::Normal => 1.38,
            MagnifyLevel::Strong => 1.58,
        }
    }
}

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Notifications,
    Ai,
    Memory,
    Cpu,
    Disk,
    Network,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    #[serde(alias = "Desktop")]
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Notifications,
        Island::Ai,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

choice!(
    /// Action for a horizontal touchpad swipe.
    SwipeHorizontal { Desktops, Windows, Nothing }
);
choice!(
    /// Action for a vertical touchpad swipe.
    SwipeVertical { Overview, Windows, ShowDesktop, Nothing }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    /// Recognize touchpad swipes when Smooth is the standalone shell.
    pub touchpad_swipes: bool,
    pub three_finger_horizontal: SwipeHorizontal,
    pub three_finger_up: SwipeVertical,
    pub three_finger_down: SwipeVertical,
    pub four_finger_horizontal: SwipeHorizontal,
    pub four_finger_up: SwipeVertical,
    pub four_finger_down: SwipeVertical,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Folders and Win+E open the file manager in here.
    #[serde(alias = "own_apps")]
    pub own_files: bool,
    /// Ctrl+Shift+Esc and Ctrl+Alt+Del open the task manager in here.
    pub smooth_snip: Option<bool>,
    pub own_tasks: bool,
    /// A right click on the desktop opens the menu in here, and Ctrl+V there copies with us.
    pub own_desktop: bool,
    /// Alt+Space opens the quick search.
    pub find_key: bool,
    pub settings_key: u8,
    /// 0: off, 1: Win+N, 2: Win+Shift+N.
    pub notifications_key: u8,
    pub clock: Clock,
    pub calendar: Calendar,
    pub week_starts_monday: bool,
    /// New versions are fetched and put in place without a question.
    pub updates: bool,
    pub welcomed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub genie: bool,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartFolder {
    pub name: String,
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// The desktop island has been put on this bar once. Settings from before there was one lack this, and get it then.
    #[serde(default)]
    pub desktop_offered: bool,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    pub work_area_gap: u8,
    pub edge_gap: u8,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub magnify_level: MagnifyLevel,
    /// Continuous magnification strength (0.0 = subtle, 1.0 = strong macOS-style wave).
    pub magnify_strength: f32,
    pub middle_click_closes: bool,
    /// Pointing at the preview of a window shows the window itself, and at the desktop button the desktop.
    pub peek: bool,
    pub labels: bool,
    /// Show the language of the keyboard when there are several.
    pub language: bool,
    pub disk: DiskShows,
    pub desktop_expand: bool,
    pub recycle_bin: bool,
    pub downloads_folder: bool,
    pub recent_apps: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_on_left: bool,
    pub desktop_start_folders: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start_folders: Vec<StartFolder>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    pub all_tray_icons: bool,
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;

    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const GAP_MAX: u8 = 32;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub calendar_tab: bool,
    pub timeline: bool,
    pub event_alerts: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// Columns in Start pinned & all-apps grids (6–10).
    pub start_cols: u8,
    /// Columns inside Start folder & Library category popups (3–6).
    pub folder_popup_cols: u8,
    pub start_icon_size: StartIconSize,
    pub start_layout: StartLayout,
    /// Show category/folder tabs in Start.
    pub start_tabs: bool,
    /// Automatically categorize installed apps into Start tabs and App Library.
    pub auto_categories: bool,
    /// Show the App Library card tab inside Start.
    pub library_tab: bool,
    /// Show the Most Used apps section on Tab 1 of Start.
    pub most_used: bool,
    /// Show quick-action shortcut pills below the Start search box.
    pub quick_actions: bool,
    /// Auto-category names hidden from Start tabs and App Library.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_categories: Vec<String>,
    /// User overrides mapping `app_id -> category_name`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub app_categories: BTreeMap<String, String>,
    /// The Phone Link companion beside Start, while a phone is connected.
    pub phone_link: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub google_client_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub google_client_secret: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            touchpad_swipes: true,
            three_finger_horizontal: SwipeHorizontal::Desktops,
            three_finger_up: SwipeVertical::Overview,
            three_finger_down: SwipeVertical::ShowDesktop,
            four_finger_horizontal: SwipeHorizontal::Windows,
            four_finger_up: SwipeVertical::Windows,
            four_finger_down: SwipeVertical::ShowDesktop,
            media_keys: true,
            clips_key: true,
            own_files: true,
            smooth_snip: None,
            own_tasks: true,
            own_desktop: true,
            find_key: true,
            settings_key: 0,
            notifications_key: 1,
            clock: Clock::Auto,
            calendar: Calendar::Jalali,
            week_starts_monday: true,
            updates: true,
            welcomed: false,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            genie: false,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Notifications, Ai, ShowDesktop],
            desktop_offered: true,
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            work_area_gap: 8,
            edge_gap: 8,
            icon_size: 26.0,
            magnify: true,
            magnify_level: MagnifyLevel::Normal,
            magnify_strength: 0.45,
            middle_click_closes: false,
            peek: true,
            labels: true,
            language: true,
            disk: DiskShows::Free,
            desktop_expand: false,
            recycle_bin: false,
            downloads_folder: false,
            recent_apps: false,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_on_left: false,
            desktop_start_folders: BTreeMap::new(),
            start_pins: None,
            start_folders: vec![],
            tray_pins: vec![],
            all_tray_icons: false,
        }
    }
}
impl Bar {
    /// Maximum icon scale under the pointer (1.15x – 2.00x, matching macOS Dock range).
    pub fn magnify_factor(&self) -> f32 {
        1.15 + 0.85 * self.magnify_strength.clamp(0.0, 1.0)
    }
    /// Horizontal cosine-bell wave radius in logical pixels (110 – 185, covering ~5–7 icons).
    pub fn magnify_reach(&self) -> f32 {
        110.0 + 75.0 * self.magnify_strength.clamp(0.0, 1.0)
    }
}

impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, calendar_tab: true, timeline: false, event_alerts: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self {
            engine: Engine::Google,
            files: true,
            recent: true,
            all_apps: true,
            start_cols: 8,
            folder_popup_cols: 4,
            start_icon_size: StartIconSize::Normal,
            start_layout: StartLayout::Sidebar,
            start_tabs: true,
            auto_categories: true,
            library_tab: true,
            most_used: true,
            quick_actions: true,
            hidden_categories: vec![],
            app_categories: BTreeMap::new(),
            phone_link: true,
        }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, google_client_id: String::new(), google_client_secret: String::new() }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        // New islands are not forced on anyone, but this one is shown once: whoever takes it off keeps it off.
        if !std::mem::replace(&mut self.bar.desktop_offered, true) && !self.bar.order.contains(&Island::ShowDesktop) {
            self.bar.order.push(Island::ShowDesktop);
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.magnify_strength = if self.bar.magnify_strength.is_finite() { self.bar.magnify_strength.clamp(0.0, 1.0) } else { 0.45 };
        self.bar.work_area_gap = self.bar.work_area_gap.min(Bar::GAP_MAX);
        self.bar.edge_gap = self.bar.edge_gap.min(Bar::GAP_MAX);
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.search.start_cols = self.search.start_cols.clamp(6, 10);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn touchpad_actions_default_and_persist() {
        use super::*;
        let defaults = Config::parse("");
        assert_eq!(defaults.general.three_finger_horizontal, SwipeHorizontal::Desktops);
        assert_eq!(defaults.general.three_finger_up, SwipeVertical::Overview);
        let changed = Config::parse("[general]\nthree_finger_horizontal = \"windows\"\nthree_finger_up = \"nothing\"");
        assert_eq!(changed.general.three_finger_horizontal, SwipeHorizontal::Windows);
        assert_eq!(changed.general.three_finger_up, SwipeVertical::Nothing);
        assert_eq!(changed.general.four_finger_down, SwipeVertical::ShowDesktop);
    }
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn peeking_is_on_until_it_is_switched_off() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(c.bar.peek);
        c.bar.peek = false;
        assert!(!Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.peek);
    }

    #[test]
    fn the_desktop_island_comes_once_and_stays_away_when_taken_off() {
        assert_eq!(Config::default().bar.order.last(), Some(&Island::ShowDesktop));
        // Settings written before there was one.
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert_eq!(c.bar.order.last(), Some(&Island::ShowDesktop));
        c.bar.order.retain(|i| *i != Island::ShowDesktop);
        let again = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(!again.bar.order.contains(&Island::ShowDesktop));
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(c.bar.order.contains(&Island::ShowDesktop));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn bar_gaps_are_independent_and_old_settings_keep_the_edge_default() {
        let old = Config::parse("[bar]\nwork_area_gap = 19");
        assert_eq!((old.bar.edge_gap, old.bar.work_area_gap), (8, 19));
        let changed = Config::parse("[bar]\nedge_gap = 24\nwork_area_gap = 0");
        assert_eq!((changed.bar.edge_gap, changed.bar.work_area_gap), (24, 0));
        assert_eq!(Config::parse("[bar]\nedge_gap = 240").bar.edge_gap, Bar::GAP_MAX);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
        assert_eq!(Config::parse("[bar]\norder = [\"apps\", \"ai\", \"cpu\", \"status\", \"pill\"]").bar.order, [Island::Apps, Island::Ai, Island::Cpu, Island::Status, Island::Pill, Island::ShowDesktop]);
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
