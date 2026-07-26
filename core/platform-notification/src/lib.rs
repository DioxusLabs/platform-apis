//! Framework-agnostic desktop and mobile notifications.
//!
//! This crate contains the platform logic previously embedded in
//! `tauri-plugin-notification`, restructured so it can be consumed by any
//! framework adapter (Tauri, Dioxus, ...) through the small
//! [`platform-host`](platform_host) runtime. Plain `cargo build` works — no
//! Tauri or `dx` CLI toolchain is required.

mod error;
mod models;

pub use error::{Error, Result};
pub use models::*;
pub use platform_host::PermissionState;

#[cfg(target_os = "android")]
mod android;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod desktop;
#[cfg(target_os = "ios")]
mod ios;

#[cfg(target_os = "android")]
use android as imp;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use desktop as imp;
#[cfg(target_os = "ios")]
use ios as imp;

/// Identity of the application sending notifications.
///
/// Replaces the identifier/config lookups the Tauri plugin performed on the
/// `AppHandle`.
#[derive(Debug, Clone, Default)]
pub struct AppIdentity {
    /// The application identifier (e.g. `com.example.app`). Used as the
    /// AppUserModel ID on Windows and the bundle identifier on macOS.
    pub identifier: String,
    /// The product name, used as the fallback notification title.
    pub product_name: Option<String>,
    /// Whether the application is running in development mode (affects the
    /// notifying application resolution on macOS).
    pub is_dev: bool,
}

/// Access to the notification APIs.
#[derive(Debug, Clone)]
pub struct Notification {
    identity: AppIdentity,
}

impl Notification {
    pub fn new(identity: AppIdentity) -> Self {
        Self { identity }
    }

    pub fn identity(&self) -> &AppIdentity {
        &self.identity
    }

    /// Create a new notification builder.
    pub fn builder(&self) -> NotificationBuilder {
        NotificationBuilder::new(self.identity.clone())
    }

    /// Check the current state of the notification permission.
    pub fn permission_state(&self) -> Result<PermissionState> {
        imp::permission_state()
    }

    /// Request the notification permission from the user.
    pub async fn request_permission(&self) -> Result<PermissionState> {
        imp::request_permission().await
    }

    /// Register notification action types (mobile only).
    pub fn register_action_types(&self, types: Vec<ActionType>) -> Result<()> {
        imp::register_action_types(types)
    }

    /// Cancel pending (scheduled) notifications (mobile only).
    pub fn cancel(&self, notifications: Vec<i32>) -> Result<()> {
        imp::cancel(notifications)
    }

    /// Cancel all pending (scheduled) notifications (mobile only).
    pub fn cancel_all(&self) -> Result<()> {
        imp::cancel_all()
    }

    /// List pending (scheduled) notifications (mobile only).
    pub fn pending(&self) -> Result<Vec<PendingNotification>> {
        imp::pending()
    }

    /// List active (delivered) notifications (mobile only).
    pub fn active(&self) -> Result<Vec<ActiveNotification>> {
        imp::active()
    }

    /// Remove active (delivered) notifications (mobile only).
    pub fn remove_active(&self, notifications: Vec<(i32, String)>) -> Result<()> {
        imp::remove_active(notifications)
    }

    /// Remove all active (delivered) notifications (mobile only).
    pub fn remove_all_active(&self) -> Result<()> {
        imp::remove_all_active()
    }

    /// Create a notification channel (Android only).
    pub fn create_channel(&self, channel: Channel) -> Result<()> {
        imp::create_channel(channel)
    }

    /// Delete a notification channel (Android only).
    pub fn delete_channel(&self, id: impl AsRef<str>) -> Result<()> {
        imp::delete_channel(id.as_ref())
    }

    /// List notification channels (Android only).
    pub fn list_channels(&self) -> Result<Vec<Channel>> {
        imp::list_channels()
    }
}

/// The notification builder.
#[derive(Debug)]
pub struct NotificationBuilder {
    identity: AppIdentity,
    pub data: NotificationData,
}

impl NotificationBuilder {
    fn new(identity: AppIdentity) -> Self {
        Self {
            identity,
            data: Default::default(),
        }
    }

    /// Sets the notification identifier.
    pub fn id(mut self, id: i32) -> Self {
        self.data.id = id;
        self
    }

    /// Identifier of the {@link Channel} this notification will be delivered to.
    pub fn channel_id(mut self, id: impl Into<String>) -> Self {
        self.data.channel_id.replace(id.into());
        self
    }

    /// Sets the notification title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.data.title.replace(title.into());
        self
    }

    /// Sets the notification body.
    pub fn body(mut self, body: impl Into<String>) -> Self {
        self.data.body.replace(body.into());
        self
    }

    /// Schedule this notification to fire on a later time or a fixed interval.
    pub fn schedule(mut self, schedule: Schedule) -> Self {
        self.data.schedule.replace(schedule);
        self
    }

    /// Multiline text.
    /// Changes the notification style to big text.
    /// Cannot be used with `inbox_line`.
    pub fn large_body(mut self, large_body: impl Into<String>) -> Self {
        self.data.large_body.replace(large_body.into());
        self
    }

    /// Detail text for the notification with `large_body` or `inbox_line`.
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.data.summary.replace(summary.into());
        self
    }

    /// Defines an action type for this notification.
    pub fn action_type_id(mut self, action_type_id: impl Into<String>) -> Self {
        self.data.action_type_id.replace(action_type_id.into());
        self
    }

    /// Identifier used to group multiple notifications.
    ///
    /// <https://developer.apple.com/documentation/usernotifications/unmutablenotificationcontent/1649872-threadidentifier>
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.data.group.replace(group.into());
        self
    }

    /// Instructs the system that this notification is the summary of a group on Android.
    pub fn group_summary(mut self) -> Self {
        self.data.group_summary = true;
        self
    }

    /// The sound resource name. Only available on mobile.
    pub fn sound(mut self, sound: impl Into<String>) -> Self {
        self.data.sound.replace(sound.into());
        self
    }

    /// Append an inbox line to the notification.
    /// Changes the notification style to inbox.
    /// Cannot be used with `large_body`.
    ///
    /// Only supports up to 5 lines.
    pub fn inbox_line(mut self, line: impl Into<String>) -> Self {
        self.data.inbox_lines.push(line.into());
        self
    }

    /// Notification icon.
    ///
    /// On Android the icon must be placed in the app's `res/drawable` folder.
    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.data.icon.replace(icon.into());
        self
    }

    /// Notification large icon (Android).
    ///
    /// The icon must be placed in the app's `res/drawable` folder.
    pub fn large_icon(mut self, large_icon: impl Into<String>) -> Self {
        self.data.large_icon.replace(large_icon.into());
        self
    }

    /// Icon color on Android.
    pub fn icon_color(mut self, icon_color: impl Into<String>) -> Self {
        self.data.icon_color.replace(icon_color.into());
        self
    }

    /// Append an attachment to the notification.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.data.attachments.push(attachment);
        self
    }

    /// Adds an extra payload to store in the notification.
    pub fn extra(mut self, key: impl Into<String>, value: impl Into<serde_json::Value>) -> Self {
        self.data.extra.insert(key.into(), value.into());
        self
    }

    /// If true, the notification cannot be dismissed by the user on Android.
    ///
    /// An application service must manage the dismissal of the notification.
    /// It is typically used to indicate a background task that is pending (e.g. a file download)
    /// or the user is engaged with (e.g. playing music).
    pub fn ongoing(mut self) -> Self {
        self.data.ongoing = true;
        self
    }

    /// Automatically cancel the notification when the user clicks on it.
    pub fn auto_cancel(mut self) -> Self {
        self.data.auto_cancel = true;
        self
    }

    /// Changes the notification presentation to be silent on iOS (no badge, no sound, not listed).
    pub fn silent(mut self) -> Self {
        self.data.silent = true;
        self
    }

    /// Shows the notification.
    pub fn show(self) -> Result<()> {
        imp::show(self.identity, self.data)?;
        Ok(())
    }
}
