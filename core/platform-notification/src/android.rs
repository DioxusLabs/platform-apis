//! Android implementation bridged to the
//! `dev.dioxus.notification.NotificationBridge` Kotlin class (see `android/`
//! in this crate's source directory).
//!
//! Bridge methods exchange JSON strings and return payloads of the shape
//! `{"status":"ok", ...}` or `{"status":"error","message":"..."}`.

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::JNIEnv;
use platform_host::android::{
    get_string, load_class_from_classloader, load_dex_class, with_activity,
};
use std::sync::OnceLock;

use crate::models::*;
use crate::{AppIdentity, Error, PermissionState, Result};

const PERMISSION_POST_NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";

/// Prebuilt DEX containing `dev.dioxus.notification.NotificationBridge`.
///
/// Regenerate with `core/platform-notification/android/regen-dex.sh`.
static NOTIFICATION_DEX: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/android/prebuilt/notification.dex"
));

const BRIDGE_CLASS: &str = "dev.dioxus.notification.NotificationBridge";

static BRIDGE: OnceLock<GlobalRef> = OnceLock::new();

fn bridge_class(env: &mut JNIEnv<'_>, activity: &JObject<'_>) -> Result<&'static GlobalRef> {
    if let Some(class) = BRIDGE.get() {
        return Ok(class);
    }
    let class = match load_class_from_classloader(env, BRIDGE_CLASS) {
        Ok(class) => class,
        Err(_) => {
            let _ = env.exception_clear();
            load_dex_class(env, NOTIFICATION_DEX, BRIDGE_CLASS, activity)?
        }
    };
    let global = env.new_global_ref(class)?;
    let _ = BRIDGE.set(global);
    Ok(BRIDGE.get().expect("bridge class just set"))
}

/// Call a bridge method taking the Activity plus an optional String argument
/// and returning a JSON payload String.
fn call_bridge(method: &'static str, argument: Option<String>) -> Result<serde_json::Value> {
    let payload = with_activity(|env, activity| {
        let bridge = bridge_class(env, activity).ok()?;
        let class = <&JClass>::from(bridge.as_obj());
        let result = match &argument {
            Some(argument) => {
                let jstr = env.new_string(argument).ok()?;
                env.call_static_method(
                    class,
                    method,
                    "(Landroid/app/Activity;Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(activity), JValue::Object(&jstr)],
                )
            }
            None => env.call_static_method(
                class,
                method,
                "(Landroid/app/Activity;)Ljava/lang/String;",
                &[JValue::Object(activity)],
            ),
        };
        let payload = result.ok()?.l().ok()?;
        get_string(env, &payload).ok()
    })
    .ok_or(platform_host::Error::ActivityUnavailable)?;

    let value: serde_json::Value = serde_json::from_str(&payload)?;
    if value.get("status").and_then(|s| s.as_str()) == Some("ok") {
        Ok(value)
    } else {
        Err(Error::Platform(
            value
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("Unknown notification error.")
                .to_string(),
        ))
    }
}

pub fn show(_identity: AppIdentity, data: NotificationData) -> Result<()> {
    let options = serde_json::to_string(&data)?;
    call_bridge("show", Some(options))?;
    Ok(())
}

pub fn permission_state() -> Result<PermissionState> {
    let enabled = with_activity(|env, activity| {
        let bridge = bridge_class(env, activity).ok()?;
        env.call_static_method(
            <&JClass>::from(bridge.as_obj()),
            "areNotificationsEnabled",
            "(Landroid/app/Activity;)Z",
            &[JValue::Object(activity)],
        )
        .ok()?
        .z()
        .ok()
    })
    .ok_or(platform_host::Error::ActivityUnavailable)?;

    if enabled {
        return Ok(PermissionState::Granted);
    }
    let states = platform_host::check_permissions(&[PERMISSION_POST_NOTIFICATIONS])?;
    Ok(states
        .get(PERMISSION_POST_NOTIFICATIONS)
        .copied()
        .unwrap_or(PermissionState::Denied))
}

pub async fn request_permission() -> Result<PermissionState> {
    platform_host::request_permissions(&[PERMISSION_POST_NOTIFICATIONS]).await?;
    permission_state()
}

pub fn register_action_types(_types: Vec<ActionType>) -> Result<()> {
    // TODO: requires a manifest-registered receiver to deliver action events;
    // not yet supported by the DEX-only bridge.
    Err(Error::UnsupportedOperation)
}

pub fn cancel(notifications: Vec<i32>) -> Result<()> {
    let ids = serde_json::to_string(&notifications)?;
    call_bridge("cancel", Some(ids))?;
    Ok(())
}

pub fn cancel_all() -> Result<()> {
    // Without schedule support, cancelling pending notifications is
    // equivalent to removing the delivered ones.
    call_bridge("removeAllActive", None)?;
    Ok(())
}

pub fn pending() -> Result<Vec<PendingNotification>> {
    // Scheduled notifications are not supported by the bridge yet.
    Ok(Vec::new())
}

pub fn active() -> Result<Vec<ActiveNotification>> {
    let value = call_bridge("getActive", None)?;
    let notifications = value
        .get("notifications")
        .cloned()
        .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
    Ok(serde_json::from_value(notifications)?)
}

pub fn remove_active(notifications: Vec<(i32, String)>) -> Result<()> {
    let payload = serde_json::Value::Array(
        notifications
            .into_iter()
            .map(|(id, tag)| serde_json::json!({ "id": id, "tag": tag }))
            .collect(),
    );
    call_bridge("removeActive", Some(payload.to_string()))?;
    Ok(())
}

pub fn remove_all_active() -> Result<()> {
    call_bridge("removeAllActive", None)?;
    Ok(())
}

pub fn create_channel(channel: Channel) -> Result<()> {
    let json = serde_json::to_string(&channel)?;
    call_bridge("createChannel", Some(json))?;
    Ok(())
}

pub fn delete_channel(id: &str) -> Result<()> {
    call_bridge("deleteChannel", Some(id.to_string()))?;
    Ok(())
}

pub fn list_channels() -> Result<Vec<Channel>> {
    let value = call_bridge("listChannels", None)?;
    let channels = value
        .get("channels")
        .cloned()
        .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
    Ok(serde_json::from_value(channels)?)
}
