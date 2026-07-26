//! Idiomatic Dioxus bindings for [`platform-notification`].
//!
//! No IPC, commands or ACLs — calls go straight into the core crate.
//!
//! ## Platform setup
//!
//! **Android** (`AndroidManifest.xml`, required on API 33+):
//!
//! ```xml
//! <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
//! ```
//!
//! iOS needs no Info.plist entry for notifications; the permission prompt is
//! triggered by [`Notification::request_permission`].
//!
//! The `dx` cargo feature is reserved for emitting manganis symbols so the
//! `dx` CLI can inject these entries automatically in the future.

use dioxus::prelude::*;

pub use platform_notification::{
    Action, ActionType, ActiveNotification, AppIdentity, Attachment, Channel, ChannelBuilder,
    Error, Importance, Notification, NotificationBuilder, NotificationData, PendingNotification,
    PermissionState, Result, Schedule, ScheduleEvery, ScheduleInterval, Visibility,
};

/// Hook returning a [`Notification`] handle for the given app identifier
/// (e.g. `"com.example.app"`, used for desktop notification attribution).
pub fn use_notification(identifier: impl Into<String>) -> Notification {
    let identifier = identifier.into();
    use_hook(move || {
        Notification::new(AppIdentity {
            identifier,
            product_name: None,
            is_dev: cfg!(debug_assertions),
        })
    })
}
