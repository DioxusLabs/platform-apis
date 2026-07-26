// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

//! Desktop implementation on top of `notify-rust`, adapted from
//! `tauri-plugin-notification`'s `desktop.rs` with the `tauri::Runtime`
//! generic and `AppHandle` lookups replaced by [`AppIdentity`].

#[cfg(windows)]
use std::path::MAIN_SEPARATOR as SEP;

use crate::models::*;
use crate::{AppIdentity, Error, PermissionState, Result};

pub fn show(identity: AppIdentity, data: NotificationData) -> Result<()> {
    let mut notification = notify_rust::Notification::new();
    if let Some(body) = &data.body {
        notification.body(body);
    }
    if let Some(title) = data.title.as_ref().or(identity.product_name.as_ref()) {
        notification.summary(title);
    }
    if let Some(icon) = &data.icon {
        notification.icon(icon);
    } else {
        notification.auto_icon();
    }
    if let Some(sound) = &data.sound {
        notification.sound_name(sound);
    }
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| Error::Platform(e.to_string()))?;
        let exe_dir = exe.parent().expect("failed to get exe directory");
        let curr_dir = exe_dir.display().to_string();
        // set the notification's System.AppUserModel.ID only when running the installed app
        if !(curr_dir.ends_with(format!("{SEP}target{SEP}debug").as_str())
            || curr_dir.ends_with(format!("{SEP}target{SEP}release").as_str()))
        {
            notification.app_id(&identity.identifier);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = notify_rust::set_application(if identity.is_dev {
            "com.apple.Terminal"
        } else {
            &identity.identifier
        });
    }

    std::thread::spawn(move || {
        let _ = notification.show();
    });

    Ok(())
}

/// Shows the notification on Windows 7.
///
/// `icon` is the raw RGBA data (with dimensions) to use as the notification
/// icon. Must be called on the main thread.
#[cfg(all(windows, feature = "windows7-compat"))]
pub fn show_win7(
    identity: AppIdentity,
    data: NotificationData,
    icon: Option<(Vec<u8>, u32, u32)>,
) -> Result<()> {
    fn is_windows_7() -> bool {
        let v = windows_version::OsVersion::current();
        // windows 7 is 6.1
        v.major == 6 && v.minor == 1
    }

    if !is_windows_7() {
        return show(identity, data);
    }

    let mut notification = win7_notifications::Notification::new();
    if let Some(body) = &data.body {
        notification.body(body);
    }
    if let Some(title) = data.title.as_ref().or(identity.product_name.as_ref()) {
        notification.summary(title);
    }
    if let Some((rgba, width, height)) = icon {
        notification.icon(rgba, width, height);
    }
    let _ = notification.show();
    Ok(())
}

pub fn permission_state() -> Result<PermissionState> {
    Ok(PermissionState::Granted)
}

pub async fn request_permission() -> Result<PermissionState> {
    Ok(PermissionState::Granted)
}

pub fn register_action_types(_types: Vec<ActionType>) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn cancel(_notifications: Vec<i32>) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn cancel_all() -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn pending() -> Result<Vec<PendingNotification>> {
    Err(Error::UnsupportedOperation)
}

pub fn active() -> Result<Vec<ActiveNotification>> {
    Err(Error::UnsupportedOperation)
}

pub fn remove_active(_notifications: Vec<(i32, String)>) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn remove_all_active() -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn create_channel(_channel: Channel) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn delete_channel(_id: &str) -> Result<()> {
    Err(Error::UnsupportedOperation)
}

pub fn list_channels() -> Result<Vec<Channel>> {
    Err(Error::UnsupportedOperation)
}
