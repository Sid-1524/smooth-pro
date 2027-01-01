//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod bt;
pub mod bubble;
pub mod calc;
pub mod categories;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod google;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod peek;
pub mod phone;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod start_layout;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The existing application identity, retained for settings, tasks and update compatibility.
pub const APP: &str = "Smooth Desktop";
/// The name shown for this fork; unlike APP it does not change persisted identifiers.
pub const DISPLAY_APP: &str = "Smooth Meridian";
/// What it was called before.
pub const WAS: &str = "Smooth";
