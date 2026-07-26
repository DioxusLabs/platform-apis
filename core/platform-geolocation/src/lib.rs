//! Framework-agnostic access to the device's current position.
//!
//! This crate contains the platform logic previously embedded in
//! `tauri-plugin-geolocation`, restructured so it can be consumed by any
//! framework adapter (Tauri, Dioxus, ...) through the small
//! [`platform-host`](platform_host) runtime. Plain `cargo build` works — no
//! Tauri or `dx` CLI toolchain is required.

mod error;
mod models;

pub use error::{Error, Result};
pub use models::*;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod unsupported;

#[cfg(target_os = "android")]
use android as imp;
#[cfg(target_os = "ios")]
use ios as imp;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use unsupported as imp;

/// Identifier of a registered position watcher, for use with [`clear_watch`].
pub type WatchId = u32;

/// Get the device's current position.
///
/// Blocks until a position fix is available (or the platform reports an
/// error); do not call from the UI/main thread.
pub fn get_current_position(options: Option<PositionOptions>) -> Result<Position> {
    imp::get_current_position(options.unwrap_or_default())
}

/// Register a position watcher. The callback is invoked with every position
/// update (or watch error) until [`clear_watch`] is called with the returned
/// id.
pub fn watch_position<F: Fn(WatchEvent) + Send + Sync + 'static>(
    options: PositionOptions,
    callback: F,
) -> Result<WatchId> {
    imp::watch_position(options, Box::new(callback))
}

/// Stop the position watcher registered under `id`.
pub fn clear_watch(id: WatchId) -> Result<()> {
    imp::clear_watch(id)
}

/// Check the current state of the location permissions.
pub fn check_permissions() -> Result<PermissionStatus> {
    imp::check_permissions()
}

/// Request the location permissions from the user.
///
/// `permissions` limits the request to the given aliases; `None` requests
/// all location permissions.
pub async fn request_permissions(
    permissions: Option<Vec<PermissionType>>,
) -> Result<PermissionStatus> {
    imp::request_permissions(permissions).await
}
