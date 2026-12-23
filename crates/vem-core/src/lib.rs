//! Mail logic for Vorige Eeuw Mail. No Tauri dependency: testable headless, reused on Android.

pub mod actions;
pub mod agent;
pub mod apk_update;
pub mod backup;
pub mod compose;
pub mod contacts_sync;
pub mod engine;
pub mod error;
pub mod handoff;
pub mod imap;
pub mod import;
pub mod invite;
pub mod lan;
pub mod lists;
pub mod log;
pub mod lookup;
pub mod net;
pub mod model;
pub mod oauth;
pub mod parse;
pub mod pcscan;
pub mod qr;
pub mod report;
pub mod rich;
pub mod sanitize;
pub mod secrets;
pub mod smtp;
pub mod store;

pub use error::{Code, Result, VemError};

/// The iPhone build names its version itself (scripts/iphone.sh); the release workflow writes it in
/// Cargo.toml.
pub fn version() -> &'static str {
    option_env!("VEM_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
