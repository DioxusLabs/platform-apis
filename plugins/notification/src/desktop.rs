// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use serde::de::DeserializeOwned;
use tauri::{plugin::PluginApi, AppHandle, Runtime};

use crate::PermissionState;

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Notification<R>> {
    Ok(Notification {
        app: app.clone(),
        core: crate::core_notification(app),
    })
}

/// Access to the notification APIs.
///
/// You can get an instance of this type via [`NotificationExt`](crate::NotificationExt)
pub struct Notification<R: Runtime> {
    #[allow(dead_code)]
    app: AppHandle<R>,
    core: platform_notification::Notification,
}

impl<R: Runtime> crate::NotificationBuilder<R> {
    pub fn show(self) -> crate::Result<()> {
        let mut builder = self.core.builder();
        builder.data = self.data;

        #[cfg(all(windows, feature = "windows7-compat"))]
        {
            let identity = self.core.identity().clone();
            let data = builder.data;
            let app = self.app.clone();
            let _ = self.app.run_on_main_thread(move || {
                let icon = app
                    .default_window_icon()
                    .map(|icon| (icon.rgba().to_vec(), icon.width(), icon.height()));
                let _ = platform_notification::desktop::show_win7(identity, data, icon);
            });
            return Ok(());
        }

        #[cfg(not(all(windows, feature = "windows7-compat")))]
        {
            builder.show()?;
            Ok(())
        }
    }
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
}
