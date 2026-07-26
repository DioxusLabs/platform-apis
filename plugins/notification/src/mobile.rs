// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use serde::de::DeserializeOwned;
use tauri::{plugin::PluginApi, AppHandle, Runtime};

use crate::models::*;
use crate::PermissionState;

// Initializes the plugin, backed by the `platform-notification` core crate.
pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Notification<R>> {
    Ok(Notification {
        app: app.clone(),
        core: crate::core_notification(app),
    })
}

impl<R: Runtime> crate::NotificationBuilder<R> {
    pub fn show(self) -> crate::Result<()> {
        let mut builder = self.core.builder();
        builder.data = self.data;
        builder.show()?;
        Ok(())
    }
}

/// Access to the notification APIs.
///
/// You can get an instance of this type via [`NotificationExt`](crate::NotificationExt)
pub struct Notification<R: Runtime> {
    app: AppHandle<R>,
    core: platform_notification::Notification,
}

impl<R: Runtime> Notification<R> {
    pub fn builder(&self) -> crate::NotificationBuilder<R> {
        crate::NotificationBuilder::new(self.app.clone(), self.core.clone())
    }

    pub fn request_permission(&self) -> crate::Result<PermissionState> {
        let state = futures_executor::block_on(self.core.request_permission())?;
        Ok(crate::convert_permission_state(state))
    }

    pub fn permission_state(&self) -> crate::Result<PermissionState> {
        Ok(crate::convert_permission_state(
            self.core.permission_state()?,
        ))
    }

    pub fn register_action_types(&self, types: Vec<ActionType>) -> crate::Result<()> {
        self.core.register_action_types(types).map_err(Into::into)
    }

    pub fn remove_active(&self, notifications: Vec<i32>) -> crate::Result<()> {
        self.core
            .remove_active(
                notifications
                    .into_iter()
                    .map(|id| (id, String::new()))
                    .collect(),
            )
            .map_err(Into::into)
    }

    pub fn active(&self) -> crate::Result<Vec<ActiveNotification>> {
        self.core.active().map_err(Into::into)
    }

    pub fn remove_all_active(&self) -> crate::Result<()> {
        self.core.remove_all_active().map_err(Into::into)
    }

    pub fn pending(&self) -> crate::Result<Vec<PendingNotification>> {
        self.core.pending().map_err(Into::into)
    }

    /// Cancel pending notifications.
    pub fn cancel(&self, notifications: Vec<i32>) -> crate::Result<()> {
        self.core.cancel(notifications).map_err(Into::into)
    }

    /// Cancel all pending notifications.
    pub fn cancel_all(&self) -> crate::Result<()> {
        self.core.cancel_all().map_err(Into::into)
    }

    #[cfg(target_os = "android")]
    pub fn create_channel(&self, channel: Channel) -> crate::Result<()> {
        self.core.create_channel(channel).map_err(Into::into)
    }

    #[cfg(target_os = "android")]
    pub fn delete_channel(&self, id: impl Into<String>) -> crate::Result<()> {
        self.core.delete_channel(id.into()).map_err(Into::into)
    }

    #[cfg(target_os = "android")]
    pub fn list_channels(&self) -> crate::Result<Vec<Channel>> {
        self.core.list_channels().map_err(Into::into)
    }
}
