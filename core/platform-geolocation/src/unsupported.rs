//! Stub implementation for platforms without a geolocation backend.

use crate::models::*;
use crate::{Error, Result, WatchId};

type WatchCallback = Box<dyn Fn(WatchEvent) + Send + Sync + 'static>;

pub fn get_current_position(_options: PositionOptions) -> Result<Position> {
    Err(Error::UnsupportedPlatform)
}

pub fn watch_position(_options: PositionOptions, _callback: WatchCallback) -> Result<WatchId> {
    Err(Error::UnsupportedPlatform)
}

pub fn clear_watch(_id: WatchId) -> Result<()> {
    Err(Error::UnsupportedPlatform)
}

pub fn check_permissions() -> Result<PermissionStatus> {
    Err(Error::UnsupportedPlatform)
}

pub async fn request_permissions(
    _permissions: Option<Vec<PermissionType>>,
) -> Result<PermissionStatus> {
    Err(Error::UnsupportedPlatform)
}
