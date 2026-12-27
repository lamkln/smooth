//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod activity;
pub mod agents;
pub mod bubble;
pub mod calc;
pub mod codes;
pub mod commands;
pub mod config;
pub mod convert;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod layout_wm;
pub mod looks;
pub mod netfmt;
pub mod profiles;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod snap;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod theme_io;
pub mod thermal;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
