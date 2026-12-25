//! The app's domain logic. Knows nothing about windows, pipes or Tauri.

pub mod backup;
pub mod calendar;
pub mod quick_add;
pub mod recurrence;
pub mod settings;
pub mod store;
pub mod sync;

mod cx;
mod db;
mod entities;
mod history;
mod import;
mod reminders;
mod repeat;
mod tasks;
mod timer;
mod views;

pub use cx::Now;
pub use reminders::{Notice, Tick};
pub use timer::CHECKPOINT_MS;
