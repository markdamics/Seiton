//! The part of Seiton that every app shares: the data model, local storage,
//! repeating events, the free-slot planner, quick add and search.
//!
//! This crate must stay free of platform code. D-Bus, systemd, Hyprland and
//! Apple APIs belong in the apps, because the iPhone app uses this crate too.
//! It also never reads the clock or the system time zone: callers pass both in,
//! which keeps every result repeatable. The store gets a clock when it is
//! opened, to note when each change was made.

pub mod error;
pub mod model;
pub mod planner;
pub mod quick_add;
pub mod recurrence;
pub mod settings;
pub mod store;

pub use error::{Error, Result};
pub use model::*;
pub use planner::Interval;
pub use quick_add::QuickAdd;
pub use recurrence::Recurrence;
pub use settings::Settings;
pub use store::{
    DeletedCalendar, DeletedList, Delta, DueReminder, ItemKind, SearchHit, SearchKind, Seen, Store,
};
