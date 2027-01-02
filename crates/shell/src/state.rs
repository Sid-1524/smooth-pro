//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::google::{GoogleTask, GoogleTaskList};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::usage::Plan;
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{NetUsage, OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How a featured calendar event in the Pill relates to right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillEventKind {
    Ongoing,
    NextToday,
    AllDayToday,
}

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    /// Separate floating Phone Link companion glass panel beside Start.
    Phone,
    /// The quick search in the upper part of the screen.
    Find,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    StartAppCategories(String),
    StartFolder(usize),
    StartCategory(String),
    /// Bubbly floating popup showing all apps in a Start folder.
    FolderPop(usize),
    /// Bubbly floating popup showing all apps in an App Library category.
    CategoryPop(String),
    DesktopStartFolder(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    Keyboard,
    /// The languages to choose from.
    Language,
    Stash(u64),
    ClipCategory(String),
    RecycleBin,
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Calendar,
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StartTab {
    #[default]
    Pinned,
    Library,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Folder,
    Search,
    Todo,
    Agenda,
    Timer,
    Limits,
    WifiPassword,
    Town,
    Github,
    Calendar,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// Note on the selected clipboard item.
    ClipNote,
    /// Inline input for adding a new clipboard category.
    ClipCategory,
    /// Inline input for creating a new Start folder.
    StartFolder,
    /// Inline input for renaming a Start folder inside `FolderPop`.
    StartFolderRename,
    /// Google OAuth credentials in Settings.
    GoogleClientId,
    GoogleClientSecret,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    Magnify,
    IconSize,
    WorkAreaGap,
    EdgeGap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    Hibernate,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    StartTabSelect(StartTab),
    StartFolderRenameStart(usize),
    StartFolderMove(usize, i32),
    StartFolderDelete(usize),
    StartFolderAddApp(usize, String),
    StartFolderRemoveApp(usize, String),
    StartAppCategory(String, Option<String>),
    StartCategoryToggle(String),
    ChooseStartLayout,
    GroupPin(String, Option<String>),
    ViewFolder(Option<String>),
    RemoveFolder(String),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    EndResourceProcesses(String, Vec<os::stats::ProcessInstance>),
    Window(isize),
    ShowDesktop,
    SelectDesktop(usize),
    CloseWindow(isize),
    OpenPlayer,
    Media(os::media::Cmd),
    Timer(i64),
    /// So many seconds more or less on the timer about to be started.
    TimerPick(i64),
    /// Show or hide the hours, minutes and seconds of that timer.
    TimerExact,
    /// Set how long focus lasts, or be done with it.
    FocusLength,
    /// A column of those, in steps of so many seconds: the wheel turns it.
    TimerUnit(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    StashCategory(u64, Option<String>),
    ClipCategoryFilter(Option<String>),
    ClipCategoryAddStart,
    ClipCategoryDelete(String),
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    ToastNotifications,
    NoteSelect(Option<u32>),
    NoteGroup(String),
    NoteRead(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    Day(Date),
    Month,
    EventSelect(Option<(i64, String)>),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    /// Another language for the keyboard.
    Keyboard(isize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// A line as for the Run window, and whether as administrator.
    Run(String, bool),
    /// Our file manager and task manager, or those of Windows.
    Files,
    Tasks,
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    AgySetup,
    GoogleConnect,
    GoogleSync,
    GoogleDisconnect,
    GoogleList(Option<String>),
    TodoToggleDoneFilter,
    TodoSelect(Option<String>),
    GoogleTaskDone(usize),
    GoogleTaskDelete(usize),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    EmptyRecycleBin,
    /// Be the shell of Windows from the next sign-in on, or not any more.
    Permanent(bool),
    PermanentLater,
    /// Archives open in the built-in file manager, or in the program Windows has for them.
    HoldPreview(bool),
    OwnZip(bool),
    /// Ends what runs in the background for nothing.
    Clean,
    /// Look for a new version, or put the one that is ready in place.
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// Open the notifications panel.
    Notifications,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    Home,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Brightness,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    Next,
    Idle,
}

/// One event on a day's agenda (from `.ics`, Google Calendar, or a quick-added own event).
#[derive(Clone, Debug)]
pub struct AgendaItem {
    pub start: i64,
    pub end: i64,
    pub title: String,
    pub place: String,
    pub color: Option<Color>,
    pub description: String,
    pub link: String,
    pub all_day: bool,
    pub own: Option<usize>,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,
    pub downloads_dir: Option<String>,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    /// The program behind a player, as long as we run: it can be started again after its window was closed.
    pub player_files: HashMap<String, String>,
    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    /// Seconds the timer of the home panel would run.
    pub timer_pick: i64,
    pub timer_exact: bool,
    /// The timer card sets the length of focus.
    pub focus_set: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,
    pub keyboards: Vec<os::layouts::Layout>,
    /// The one of the window in front.
    pub keyboard: isize,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    /// Currently expanded notification id in the Notifications panel.
    pub selected_note: Option<u32>,
    pub expanded_note_groups: HashSet<String>,
    pub read_notes: HashSet<(u32, i64)>,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub brightness_hint: Option<f32>,
    pub volume_until: Option<Instant>,
    pub brightness_until: Option<Instant>,
    pub brightness_level: Option<f32>,
    pub layout_until: Option<Instant>,
    /// What Win+Space has come to while Win is still down.
    pub layout_choice: Option<isize>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub google_events: Vec<Event>,
    pub google_lists: Vec<GoogleTaskList>,
    pub google_tasks: Vec<GoogleTask>,
    pub google_connected: bool,
    pub google_list: Option<String>,
    pub todo_show_done: bool,
    /// Currently expanded task key (`"g:<id>"` or `"l:<idx>"`) in the To-do tab.
    pub selected_todo: Option<String>,
    pub selected_event: Option<(i64, String)>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub net_usage: NetUsage,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub folder_edit: Option<String>,
    pub folder_view: Option<String>,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    pub clip_cat: Option<String>,
    pub clip_cat_adding: bool,
    pub start_tab: StartTab,
    pub start_folder_adding: bool,
    /// Folder index currently being renamed inline inside `FolderPop`.
    pub start_folder_renaming: Option<usize>,
    /// Folder index currently shown in a `FolderPop` bubble (for context-menu "Remove from folder").
    pub popup_folder: Option<usize>,
    /// Key of the app or folder (`"folder:idx"`) currently being dragged live in Start / FolderPop.
    pub dragging_start: Option<String>,
    /// Folder tile currently highlighted as a drop target while dragging an app.
    pub drag_over_folder: Option<usize>,
    /// Pinned app currently being held over for hover-to-create-folder (before the delay fires).
    pub drag_merge_pending: Option<String>,
    /// Pinned app showing the live Windows 11 folder-creation preview ring around it.
    pub drag_merge_app: Option<String>,
    /// Pending side-edge reorder target `(target_app_id, insert_after)` while dragging a Start app.
    pub drag_reorder_pending: Option<(String, bool)>,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub desktop_overview: Option<usize>,
    pub desktop_previews: [Option<Rc<Bitmap>>; 2],
    pub desktop_drop: Option<usize>,
    pub desktop_drag: Option<(isize, f32, f32)>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub agy_ready: bool,
    pub autostart: bool,
    pub phone: PhoneState,
    pub permanent: Permanent,
    pub own_zip: bool,
    /// Cleaning up (`None`), or the memory that gave.
    pub freed: Option<Option<u64>>,
    pub update: crate::update::Stage,
}

/// One recent call, message or photo from the linked phone.
#[derive(Clone)]
pub struct PhoneRecent {
    pub kind: smooth_core::phone::RecentKind,
    pub title: String,
    pub sub: String,
    pub tip: String,
    pub url: String,
    pub round: bool,
    pub thumb: Option<Rc<Bitmap>>,
}

/// The Phone Link companion beside Start, as last read when Start opened.
#[derive(Clone)]
pub struct PhoneState {
    pub device_name: String,
    pub connected: bool,
    pub battery: Option<u8>,
    pub bluetooth: bool,
    pub screen_url: Option<String>,
    pub screen_thumb: Option<Rc<Bitmap>>,
    pub calls_url: String,
    pub messages_url: String,
    pub photos_url: String,
    pub files_url: String,
    pub open_url: String,
    pub settings_url: String,
    pub recent: Vec<PhoneRecent>,
}

impl Default for PhoneState {
    fn default() -> Self {
        Self::from_phone(os::phone::Phone::default())
    }
}

impl PhoneState {
    pub fn from_phone(phone: os::phone::Phone) -> Self {
        let bitmap = |pixels: Option<Pixels>| pixels.map(|p| Bitmap::new(p.w, p.h, p.bgra));
        let mut thumbs = phone.recent_thumbs.into_iter();
        Self {
            device_name: phone.link.device_name,
            connected: phone.link.connected,
            battery: phone.link.battery,
            bluetooth: phone.link.bluetooth,
            screen_url: phone.link.screen_url,
            screen_thumb: bitmap(phone.screen_thumb),
            calls_url: phone.link.calls_url,
            messages_url: phone.link.messages_url,
            photos_url: phone.link.photos_url,
            files_url: phone.link.files_url,
            open_url: phone.link.open_url,
            settings_url: phone.link.settings_url,
            recent: phone
                .link
                .recent
                .into_iter()
                .map(|item| PhoneRecent { kind: item.kind, title: item.title, sub: item.sub, tip: item.tip, url: item.url, round: item.round, thumb: bitmap(thumbs.next().flatten()) })
                .collect(),
        }
    }
}

/// Smooth Desktop instead of Explorer, for good.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Permanent {
    /// Set up in Windows.
    pub on: bool,
    /// So it is in this session. That follows with the next sign-in.
    pub active: bool,
    /// Windows is asking for permission, or it is being done.
    pub busy: bool,
    /// The question to sign out has been put off.
    pub later: bool,
}
impl Permanent {
    /// What makes no sense without Explorer is not shown: to quit, to start with Windows, and to take its place in parts.
    pub fn fixed(self) -> bool {
        self.on || self.active
    }
    pub fn asks(self) -> bool {
        self.on != self.active && !self.busy && !self.later
    }
}

impl State {
    /// The settings as they count: without Explorer there is nobody else for its work.
    pub fn general(&self) -> smooth_core::config::General {
        let g = self.cfg.general.clone();
        if self.permanent.active { smooth_core::config::General { replace_taskbar: true, own_files: true, own_tasks: true, own_desktop: false, ..g } } else { g }
    }
    /// What to call the user: the name from the settings, else the one Windows knows.
    pub fn name(&self) -> &str {
        Some(self.cfg.general.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&self.user)
    }
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            downloads_dir: None,
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            player_files: HashMap::new(),
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            timer_pick: 600,
            timer_exact: false,
            focus_set: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            keyboards: vec![],
            keyboard: 0,
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            selected_note: None,
            expanded_note_groups: HashSet::new(),
            read_notes: HashSet::new(),
            toast: None,
            code: None,
            shot: None,
            brightness_hint: None,
            volume_until: None,
            brightness_until: None,
            brightness_level: None,
            layout_until: None,
            layout_choice: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            google_events: vec![],
            google_lists: vec![],
            google_tasks: vec![],
            google_connected: false,
            google_list: None,
            todo_show_done: false,
            selected_todo: None,
            selected_event: None,
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            net_usage: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Calendar,
            day: Date::of(now),
            month: true,
            folder_edit: None,
            folder_view: None,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            clip_cat: None,
            clip_cat_adding: false,
            start_tab: StartTab::Pinned,
            start_folder_adding: false,
            start_folder_renaming: None,
            popup_folder: None,
            dragging_start: None,
            drag_over_folder: None,
            drag_merge_pending: None,
            drag_merge_app: None,
            drag_reorder_pending: None,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            desktop_overview: None,
            desktop_previews: [None, None],
            desktop_drop: None,
            desktop_drag: None,
            monitor: 0,
            main: 0,
            claude_ready: false,
            agy_ready: false,
            autostart: false,
            phone: PhoneState::default(),
            permanent: Permanent::default(),
            own_zip: true,
            freed: None,
            update: Default::default(),
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn open_start_folder(&self) -> Option<usize> {
        self.popup_folder
    }
    /// True when the user enabled desktop expansion and all normal windows are minimized.
    pub fn on_desktop(&self) -> bool {
        self.cfg.bar.desktop_expand && !self.wins.iter().any(|w| !w.minimized)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    /// The app that starts this file, given only by its name.
    pub fn program(&self, name: &str) -> Option<String> {
        let same = |p: &str| p.contains('\\') && p.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case(name));
        self.apps.iter().find(|a| same(&a.target)).map(|a| a.id.clone())
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        let vol = self.volume_until.filter(|t| *t > now);
        let br = self.brightness_until.filter(|t| *t > now);
        if br.is_some() && br >= vol {
            Pill::Brightness
        } else if vol.is_some() {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if self.pill_event().is_some() {
            Pill::Next
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// Event to feature in the Pill when idle, by strict user priority:
    /// 1. Ongoing timed event right now
    /// 2. Next upcoming timed event today
    /// 3. Today's all-day event
    /// 4. None (falls back to greeting)
    pub fn pill_event(&self) -> Option<(AgendaItem, PillEventKind)> {
        let list = self.agenda(self.today());
        if let Some(e) = list.iter().find(|e| !e.all_day && e.start <= self.now && e.end.max(e.start + 60) > self.now) {
            return Some((e.clone(), PillEventKind::Ongoing));
        }
        if let Some(e) = list.iter().find(|e| !e.all_day && e.start > self.now) {
            return Some((e.clone(), PillEventKind::NextToday));
        }
        list.into_iter().find(|e| e.all_day).map(|e| (e, PillEventKind::AllDayToday))
    }
    /// Events of one day, own ones included, in chronological order.
    pub fn agenda(&self, day: Date) -> Vec<AgendaItem> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<AgendaItem> = self
            .events
            .iter()
            .chain(self.google_events.iter())
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| AgendaItem {
                start: if e.all_day { a } else { e.start },
                end: if e.all_day { b } else { e.end },
                title: e.title.clone(),
                place: e.place.clone(),
                color: e.color,
                description: e.description.clone(),
                link: e.link.clone(),
                all_day: e.all_day || e.end - e.start >= 86400,
                own: None,
            })
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| AgendaItem {
            start: e.start,
            end: e.start,
            title: e.title.clone(),
            place: String::new(),
            color: None,
            description: String::new(),
            link: String::new(),
            all_day: smooth_core::date::minutes(e.start) == 0,
            own: Some(i),
        }));
        v.sort_by(|a, b| a.start.cmp(&b.start).then(a.title.cmp(&b.title)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.iter().filter(|n| !self.read_notes.contains(&(n.id, n.at))).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_chosen_name_goes_before_that_of_windows() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.user = "Ada Nowak".into();
        assert_eq!(st.name(), "Ada Nowak");
        st.cfg.general.name = "Ola".into();
        assert_eq!(st.name(), "Ola");
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), start: d.at(0), end: d.add(2).at(0), all_day: true, ..Default::default() }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].start, v[0].end), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn pill_event_priority_works() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 26);
        st.now = d.at(13 * 60); // 13:00
        let all_day = Event { title: "National Day".into(), start: d.at(0), end: d.add(1).at(0), all_day: true, ..Default::default() };
        let later = Event { title: "Web Class".into(), start: d.at(18 * 60), end: d.at(19 * 60 + 30), ..Default::default() };
        let ongoing = Event { title: "Standup".into(), start: d.at(12 * 60 + 45), end: d.at(13 * 60 + 15), ..Default::default() };

        // 1. All-day only -> AllDayToday
        st.events = vec![all_day.clone()];
        let (e, k) = st.pill_event().unwrap();
        assert_eq!((e.title.as_str(), k), ("National Day", PillEventKind::AllDayToday));

        // 2. Upcoming later today beats all-day
        st.events = vec![all_day.clone(), later.clone()];
        let (e, k) = st.pill_event().unwrap();
        assert_eq!((e.title.as_str(), k), ("Web Class", PillEventKind::NextToday));

        // 3. Ongoing right now beats upcoming and all-day
        st.events = vec![all_day, later, ongoing];
        let (e, k) = st.pill_event().unwrap();
        assert_eq!((e.title.as_str(), k), ("Standup", PillEventKind::Ongoing));

        // 4. Nothing today -> None (falls back to greeting)
        st.events.clear();
        assert!(st.pill_event().is_none());
    }
}
