//! Idiomatic Dioxus bindings for [`platform-geolocation`].
//!
//! No IPC, commands or ACLs — calls go straight into the core crate.
//!
//! ## Platform setup
//!
//! **Android** (`AndroidManifest.xml`):
//!
//! ```xml
//! <uses-permission android:name="android.permission.ACCESS_COARSE_LOCATION" />
//! <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
//! ```
//!
//! **iOS** (`Info.plist`):
//!
//! ```xml
//! <key>NSLocationWhenInUseUsageDescription</key>
//! <string>This app needs access to your location.</string>
//! ```
//!
//! The `dx` cargo feature is reserved for emitting manganis symbols so the
//! `dx` CLI can inject these entries automatically in the future.

use dioxus::prelude::*;

pub use platform_geolocation::{
    Coordinates, Error, PermissionState, PermissionStatus, PermissionType, Position,
    PositionOptions, Result, WatchEvent, WatchId,
};

/// Handle to the device's geolocation APIs.
///
/// All methods delegate to the `platform-geolocation` core crate. The
/// blocking methods (`get_current_position`, `request_permissions_blocking`)
/// should not be called from the render thread on mobile; prefer the async
/// variants inside `spawn`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Geolocation;

impl Geolocation {
    pub fn new() -> Self {
        Self
    }

    /// Get the current permission status.
    pub fn check_permissions(&self) -> Result<PermissionStatus> {
        platform_geolocation::check_permissions()
    }

    /// Prompt the user for the location permission.
    pub async fn request_permissions(
        &self,
        permissions: Option<Vec<PermissionType>>,
    ) -> Result<PermissionStatus> {
        platform_geolocation::request_permissions(permissions).await
    }

    /// Resolve the device location once. Blocks until a fix (or error/timeout).
    pub fn get_current_position(&self, options: Option<PositionOptions>) -> Result<Position> {
        platform_geolocation::get_current_position(options)
    }

    /// Register a position watcher; events are delivered to `callback`.
    /// Returns an id to pass to [`Geolocation::clear_watch`].
    pub fn watch_position<F: Fn(WatchEvent) + Send + Sync + 'static>(
        &self,
        options: PositionOptions,
        callback: F,
    ) -> Result<WatchId> {
        platform_geolocation::watch_position(options, callback)
    }

    /// Stop a watcher started with [`Geolocation::watch_position`].
    pub fn clear_watch(&self, id: WatchId) -> Result<()> {
        platform_geolocation::clear_watch(id)
    }
}

/// Hook returning a [`Geolocation`] handle.
pub fn use_geolocation() -> Geolocation {
    use_hook(Geolocation::new)
}

/// Hook that watches the device position for the lifetime of the component.
///
/// Returns a signal holding the latest [`WatchEvent`] (or `None` before the
/// first fix). The watcher is cleared when the component is dropped.
pub fn use_watch_position(options: PositionOptions) -> Signal<Option<WatchEvent>, SyncStorage> {
    let event = use_signal_sync(|| None);
    use_hook(move || {
        let id = platform_geolocation::watch_position(options, move |e| {
            let mut event = event;
            event.set(Some(e));
        });
        std::rc::Rc::new(WatchGuard(id.ok()))
    });
    event
}

struct WatchGuard(Option<WatchId>);

impl Drop for WatchGuard {
    fn drop(&mut self) {
        if let Some(id) = self.0.take() {
            let _ = platform_geolocation::clear_watch(id);
        }
    }
}
