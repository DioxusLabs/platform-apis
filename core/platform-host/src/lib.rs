//! Framework-agnostic host runtime shared by the `platform-*` core crates.
//!
//! This crate replaces the pieces of Tauri's plugin machinery
//! (`PluginApi`/`PluginHandle`/`TauriActivity`) that the platform core crates
//! need, without depending on Tauri, the `dx` CLI or any UI framework:
//!
//! - On Android it provides JNI access to the current `Activity`
//!   ([`android::with_activity`]), a generic Kotlin→Rust callback channel
//!   ([`android::CallbackSystem`]) and a permission-request bridge backed by
//!   the `NativeHost` Kotlin class (see `android/` in this crate's source
//!   directory).
//! - On macOS/iOS it provides main-thread dispatch helpers ([`darwin`]).
//! - Everywhere it provides the shared [`PermissionState`] model and the
//!   [`HostContext`] hooks.

use std::collections::HashMap;
use std::fmt::Display;

use serde::{Deserialize, Serialize};

#[cfg(target_os = "android")]
pub mod android;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod darwin;

/// Permission state of a single platform permission.
///
/// Serialized in the same representation as Tauri's
/// `tauri::plugin::PermissionState` so that adapters can pass values through
/// unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionState {
    /// Permission access has been granted.
    Granted,
    /// Permission access has been denied.
    Denied,
    /// Permission must be requested first.
    #[default]
    Prompt,
    /// Permission must be requested first, showing a rationale to the user.
    PromptWithRationale,
}

impl Display for PermissionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Granted => write!(f, "granted"),
            Self::Denied => write!(f, "denied"),
            Self::Prompt => write!(f, "prompt"),
            Self::PromptWithRationale => write!(f, "prompt-with-rationale"),
        }
    }
}

/// Errors produced by the host runtime.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[cfg(target_os = "android")]
    #[error(transparent)]
    Jni(#[from] jni::errors::Error),
    #[error("the current activity is unavailable")]
    ActivityUnavailable,
    #[error("the permission request was cancelled by the host")]
    PermissionRequestCancelled,
    #[error("{0}")]
    Platform(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Check the state of the given raw platform permissions
/// (e.g. `android.permission.ACCESS_FINE_LOCATION`).
///
/// On non-Android platforms this returns [`PermissionState::Granted`] for
/// every permission; platform-specific permission checks (e.g.
/// `CLLocationManager` on iOS) live in the individual core crates.
pub fn check_permissions(permissions: &[&str]) -> Result<HashMap<String, PermissionState>> {
    #[cfg(target_os = "android")]
    {
        android::permissions::check_permissions(permissions)
    }
    #[cfg(not(target_os = "android"))]
    {
        Ok(permissions
            .iter()
            .map(|p| (p.to_string(), PermissionState::Granted))
            .collect())
    }
}

/// Request the given raw platform permissions from the user, resolving once
/// the user has responded to the system prompt.
///
/// On non-Android platforms this returns [`PermissionState::Granted`] for
/// every permission; platform-specific permission requests (e.g.
/// `CLLocationManager.requestWhenInUseAuthorization` on iOS) live in the
/// individual core crates.
pub async fn request_permissions(permissions: &[&str]) -> Result<HashMap<String, PermissionState>> {
    #[cfg(target_os = "android")]
    {
        android::permissions::request_permissions(permissions).await
    }
    #[cfg(not(target_os = "android"))]
    {
        Ok(permissions
            .iter()
            .map(|p| (p.to_string(), PermissionState::Granted))
            .collect())
    }
}

/// Optional hooks a host application can install to integrate with core
/// crates (event emission, window handle access for dialog parenting, ...).
///
/// Kept intentionally minimal for the pilot plugins.
#[derive(Default)]
pub struct HostContext {
    /// Callback invoked when a core crate wants to emit an app-level event.
    pub emit_event: Option<EventEmitter>,
    /// Accessor returning a raw window handle pointer for the main window,
    /// used e.g. for dialog parenting.
    pub raw_window_handle: Option<WindowHandleAccessor>,
}

/// Callback invoked with an event name and JSON payload.
pub type EventEmitter = Box<dyn Fn(&str, &str) + Send + Sync>;

/// Accessor returning a raw window handle pointer for the main window.
pub type WindowHandleAccessor = Box<dyn Fn() -> *mut std::ffi::c_void + Send + Sync>;

impl HostContext {
    /// Install the global host context. May only be called once.
    pub fn install(self) {
        let _ = HOST_CONTEXT.set(self);
    }

    /// Access the installed host context, if any.
    pub fn get() -> Option<&'static HostContext> {
        HOST_CONTEXT.get()
    }
}

static HOST_CONTEXT: std::sync::OnceLock<HostContext> = std::sync::OnceLock::new();
