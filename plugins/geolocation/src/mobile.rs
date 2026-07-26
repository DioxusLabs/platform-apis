// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

use std::collections::HashMap;
use std::sync::Mutex;

use serde::de::DeserializeOwned;
use tauri::{
    ipc::{Channel, InvokeResponseBody},
    plugin::PluginApi,
    AppHandle, Runtime,
};

use crate::models::*;

// Initializes the plugin, backed by the `platform-geolocation` core crate.
pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Geolocation<R>> {
    Ok(Geolocation {
        _app: app.clone(),
        watchers: Mutex::new(HashMap::new()),
    })
}

/// Access to the geolocation APIs.
pub struct Geolocation<R: Runtime> {
    _app: AppHandle<R>,
    /// Maps the JS channel id (used as the watcher id by the guest-js API)
    /// to the core crate's watch id.
    watchers: Mutex<HashMap<u32, platform_geolocation::WatchId>>,
}

impl<R: Runtime> Geolocation<R> {
    pub fn get_current_position(
        &self,
        options: Option<PositionOptions>,
    ) -> crate::Result<Position> {
        platform_geolocation::get_current_position(options).map_err(Into::into)
    }

    /// Register a position watcher. This method returns an id to use in `clear_watch`.
    pub fn watch_position<F: Fn(WatchEvent) + Send + Sync + 'static>(
        &self,
        options: PositionOptions,
        callback: F,
    ) -> crate::Result<u32> {
        let channel = Channel::new(move |event| {
            let payload = match event {
                InvokeResponseBody::Json(payload) => serde_json::from_str::<WatchEvent>(&payload)
                    .unwrap_or_else(|error| {
                        WatchEvent::Error(format!(
                            "Couldn't deserialize watch event payload: `{error}`"
                        ))
                    }),
                _ => WatchEvent::Error("Unexpected watch event payload.".to_string()),
            };

            callback(payload);

            Ok(())
        });
        let id = channel.id();

        self.watch_position_inner(options, channel)?;

        Ok(id)
    }

    pub(crate) fn watch_position_inner(
        &self,
        options: PositionOptions,
        channel: Channel,
    ) -> crate::Result<()> {
        let id = channel.id();
        let watch_id = platform_geolocation::watch_position(options, move |event| {
            if let Ok(payload) = serde_json::to_string(&event) {
                let _ = channel.send(InvokeResponseBody::Json(payload));
            }
        })?;
        self.watchers.lock().unwrap().insert(id, watch_id);
        Ok(())
    }

    pub fn clear_watch(&self, channel_id: u32) -> crate::Result<()> {
        if let Some(watch_id) = self.watchers.lock().unwrap().remove(&channel_id) {
            platform_geolocation::clear_watch(watch_id)?;
        }
        Ok(())
    }

    pub fn check_permissions(&self) -> crate::Result<PermissionStatus> {
        platform_geolocation::check_permissions().map_err(Into::into)
    }

    pub fn request_permissions(
        &self,
        permissions: Option<Vec<PermissionType>>,
    ) -> crate::Result<PermissionStatus> {
        futures_executor::block_on(platform_geolocation::request_permissions(permissions))
            .map_err(Into::into)
    }
}
