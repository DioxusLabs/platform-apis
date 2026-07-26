//! Android implementation bridged to the `dev.dioxus.geolocation.GeolocationBridge`
//! Kotlin class (see `android/` in this crate's source directory).
//!
//! All bridge calls exchange JSON strings; asynchronous results are delivered
//! through the generic `platform-host` callback trampoline.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use jni::objects::{GlobalRef, JClass, JObject, JValue};
use jni::JNIEnv;
use platform_host::android::{
    get_string, load_class_from_classloader, load_dex_class, register_native_callback,
    with_activity, Callback,
};
use platform_host::PermissionState;

use crate::models::*;
use crate::{Error, Result, WatchId};

const PERMISSION_FINE: &str = "android.permission.ACCESS_FINE_LOCATION";
const PERMISSION_COARSE: &str = "android.permission.ACCESS_COARSE_LOCATION";

/// Prebuilt DEX containing `dev.dioxus.geolocation.GeolocationBridge`.
///
/// Regenerate with `core/platform-geolocation/android/regen-dex.sh`.
static GEOLOCATION_DEX: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/android/prebuilt/geolocation.dex"
));

const BRIDGE_CLASS: &str = "dev.dioxus.geolocation.GeolocationBridge";
const CALLBACK_NAME: &str = "nativeCallback";
const CALLBACK_SIGNATURE: &str = "(JJLjava/lang/String;)V";

static BRIDGE: OnceLock<GlobalRef> = OnceLock::new();

static NEXT_WATCH_ID: AtomicU32 = AtomicU32::new(1);
/// Active watcher callbacks, keyed by watch id.
static WATCHERS: Mutex<Option<HashMap<u32, Callback>>> = Mutex::new(None);
/// Cleared watcher callbacks are parked here instead of being dropped, since
/// an already-queued location event may still be dispatched from the main
/// looper after `clearWatch` returns.
static CLEARED_WATCHERS: Mutex<Vec<Callback>> = Mutex::new(Vec::new());

fn bridge_class(env: &mut JNIEnv<'_>, activity: &JObject<'_>) -> Result<&'static GlobalRef> {
    if let Some(class) = BRIDGE.get() {
        return Ok(class);
    }
    let class = match load_class_from_classloader(env, BRIDGE_CLASS) {
        Ok(class) => class,
        Err(_) => {
            let _ = env.exception_clear();
            load_dex_class(env, GEOLOCATION_DEX, BRIDGE_CLASS, activity)?
        }
    };
    register_native_callback(env, &class, CALLBACK_NAME, CALLBACK_SIGNATURE)?;
    let global = env.new_global_ref(class)?;
    let _ = BRIDGE.set(global);
    Ok(BRIDGE.get().expect("bridge class just set"))
}

fn parse_event(payload: &str) -> std::result::Result<Position, String> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct BridgeEvent {
        status: String,
        position: Option<Position>,
        message: Option<String>,
    }

    match serde_json::from_str::<BridgeEvent>(payload) {
        Ok(event) if event.status == "ok" => event
            .position
            .ok_or_else(|| "Bridge event missing position.".to_string()),
        Ok(event) => Err(event
            .message
            .unwrap_or_else(|| "Unknown geolocation error.".to_string())),
        Err(error) => Err(format!(
            "Couldn't deserialize watch event payload: `{error}`"
        )),
    }
}

pub fn get_current_position(options: PositionOptions) -> Result<Position> {
    let (sender, receiver) = mpsc::channel();
    let mut sender = Some(sender);
    let callback = Callback::new(move |env, payload| {
        let Some(sender) = sender.take() else { return };
        let result = match get_string(env, &payload) {
            Ok(payload) => parse_event(&payload),
            Err(error) => Err(format!("Couldn't read bridge payload: `{error}`")),
        };
        let _ = sender.send(result);
    });

    let timeout = if options.timeout > 0 {
        options.timeout as u64
    } else {
        10_000
    };
    let options_json = serde_json::to_string(&options)?;

    with_activity(|env, activity| {
        let bridge = bridge_class(env, activity).ok()?;
        let json = env.new_string(&options_json).ok()?;
        let (high, low) = callback.as_jlongs();
        env.call_static_method(
            <&JClass>::from(bridge.as_obj()),
            "getCurrentPosition",
            "(Landroid/app/Activity;Ljava/lang/String;JJ)V",
            &[
                JValue::Object(activity),
                JValue::Object(&json),
                JValue::Long(high),
                JValue::Long(low),
            ],
        )
        .ok()?;
        Some(())
    })
    .ok_or(platform_host::Error::ActivityUnavailable)?;

    let result = receiver
        .recv_timeout(Duration::from_millis(timeout + 1_000))
        .map_err(|_| Error::Timeout)?;

    result.map_err(Error::Platform)
}

type WatchCallback = Box<dyn Fn(WatchEvent) + Send + Sync + 'static>;

pub fn watch_position(options: PositionOptions, callback: WatchCallback) -> Result<WatchId> {
    let id = NEXT_WATCH_ID.fetch_add(1, Ordering::Relaxed);

    let jni_callback = Callback::new(move |env, payload| {
        let event = match get_string(env, &payload) {
            Ok(payload) => match parse_event(&payload) {
                Ok(position) => WatchEvent::Position(position),
                Err(message) => WatchEvent::Error(message),
            },
            Err(error) => WatchEvent::Error(format!("Couldn't read bridge payload: `{error}`")),
        };
        callback(event);
    });

    let options_json = serde_json::to_string(&options)?;
    let (high, low) = jni_callback.as_jlongs();

    with_activity(|env, activity| {
        let bridge = bridge_class(env, activity).ok()?;
        let json = env.new_string(&options_json).ok()?;
        env.call_static_method(
            <&JClass>::from(bridge.as_obj()),
            "watchPosition",
            "(Landroid/app/Activity;JLjava/lang/String;JJ)V",
            &[
                JValue::Object(activity),
                JValue::Long(id as i64),
                JValue::Object(&json),
                JValue::Long(high),
                JValue::Long(low),
            ],
        )
        .ok()?;
        Some(())
    })
    .ok_or(platform_host::Error::ActivityUnavailable)?;

    let mut watchers = WATCHERS.lock().unwrap();
    watchers
        .get_or_insert_with(HashMap::new)
        .insert(id, jni_callback);

    Ok(id)
}

pub fn clear_watch(id: WatchId) -> Result<()> {
    with_activity(|env, activity| {
        let bridge = bridge_class(env, activity).ok()?;
        env.call_static_method(
            <&JClass>::from(bridge.as_obj()),
            "clearWatch",
            "(J)V",
            &[JValue::Long(id as i64)],
        )
        .ok()?;
        Some(())
    })
    .ok_or(platform_host::Error::ActivityUnavailable)?;

    let removed = {
        let mut watchers = WATCHERS.lock().unwrap();
        watchers.as_mut().and_then(|map| map.remove(&id))
    };
    if let Some(callback) = removed {
        // Park instead of dropping: a queued event may still be dispatched.
        CLEARED_WATCHERS.lock().unwrap().push(callback);
    }

    Ok(())
}

fn is_location_enabled() -> Result<bool> {
    with_activity(|env, activity| {
        let bridge = bridge_class(env, activity).ok()?;
        let enabled = env
            .call_static_method(
                <&JClass>::from(bridge.as_obj()),
                "isLocationEnabled",
                "(Landroid/app/Activity;)Z",
                &[JValue::Object(activity)],
            )
            .ok()?
            .z()
            .ok()?;
        Some(enabled)
    })
    .ok_or_else(|| platform_host::Error::ActivityUnavailable.into())
}

fn status_from_states(states: &HashMap<String, PermissionState>) -> PermissionStatus {
    let fine = states
        .get(PERMISSION_FINE)
        .copied()
        .unwrap_or(PermissionState::Prompt);
    let coarse = states
        .get(PERMISSION_COARSE)
        .copied()
        .unwrap_or(PermissionState::Prompt);
    // The `location` alias covers both permissions: granted only if both are.
    let location = if fine == PermissionState::Granted && coarse == PermissionState::Granted {
        PermissionState::Granted
    } else if fine == PermissionState::Granted {
        coarse
    } else {
        fine
    };
    PermissionStatus {
        location,
        coarse_location: coarse,
    }
}

pub fn check_permissions() -> Result<PermissionStatus> {
    if !is_location_enabled()? {
        return Err(Error::Platform("Location services are disabled.".into()));
    }
    let states = platform_host::check_permissions(&[PERMISSION_FINE, PERMISSION_COARSE])?;
    Ok(status_from_states(&states))
}

pub async fn request_permissions(
    permissions: Option<Vec<PermissionType>>,
) -> Result<PermissionStatus> {
    if !is_location_enabled()? {
        return Err(Error::Platform("Location services are disabled.".into()));
    }

    let mut requested: Vec<&str> = Vec::new();
    match permissions {
        None => requested.extend([PERMISSION_FINE, PERMISSION_COARSE]),
        Some(types) => {
            for ty in types {
                match ty {
                    PermissionType::Location => {
                        requested.extend([PERMISSION_FINE, PERMISSION_COARSE])
                    }
                    PermissionType::CoarseLocation => requested.push(PERMISSION_COARSE),
                }
            }
            requested.sort_unstable();
            requested.dedup();
        }
    }

    platform_host::request_permissions(&requested).await?;

    // Re-check the full status after the request resolves.
    let states = platform_host::check_permissions(&[PERMISSION_FINE, PERMISSION_COARSE])?;
    Ok(status_from_states(&states))
}
