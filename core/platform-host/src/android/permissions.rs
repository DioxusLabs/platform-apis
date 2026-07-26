//! Raw-permission-string permission checks and requests on Android.

use std::collections::HashMap;

use jni::objects::JValue;

use crate::android::activity::with_activity;
use crate::android::callback::Callback;
use crate::android::host::native_host_class;
use crate::android::java::{
    check_self_permission, get_string, new_string_array, should_show_request_permission_rationale,
};
use crate::{Error, PermissionState, Result};

/// Check the state of the given raw Android permissions
/// (e.g. `android.permission.ACCESS_FINE_LOCATION`).
pub fn check_permissions(permissions: &[&str]) -> Result<HashMap<String, PermissionState>> {
    with_activity(|env, activity| {
        let mut states = HashMap::new();
        for permission in permissions {
            let granted = check_self_permission(env, activity, permission).ok()?;
            let state = if granted {
                PermissionState::Granted
            } else if should_show_request_permission_rationale(env, activity, permission).ok()? {
                PermissionState::PromptWithRationale
            } else {
                PermissionState::Prompt
            };
            states.insert(permission.to_string(), state);
        }
        Some(states)
    })
    .ok_or(Error::ActivityUnavailable)
}

/// Request the given raw Android permissions, resolving once the user has
/// responded to the system prompt.
///
/// The request is dispatched through `NativeHost`, which attaches a headless
/// fragment to the current Activity so that no forwarding glue is required in
/// the host's Activity.
pub async fn request_permissions(permissions: &[&str]) -> Result<HashMap<String, PermissionState>> {
    let (sender, receiver) = futures_channel::oneshot::channel();
    let mut sender = Some(sender);

    // Payload format (one line per permission): `<permission>=<state>`
    let callback = Callback::new(move |env, payload| {
        let Some(sender) = sender.take() else { return };
        let mut states = HashMap::new();
        if let Ok(payload) = get_string(env, &payload) {
            for line in payload.lines() {
                if let Some((permission, state)) = line.split_once('=') {
                    let state = match state {
                        "granted" => PermissionState::Granted,
                        "denied" => PermissionState::Denied,
                        "prompt-with-rationale" => PermissionState::PromptWithRationale,
                        _ => PermissionState::Prompt,
                    };
                    states.insert(permission.to_string(), state);
                }
            }
        }
        let _ = sender.send(states);
    });

    let dispatched = with_activity(|env, activity| {
        let host = native_host_class(env, activity).ok()?;
        let array = new_string_array(env, permissions).ok()?;
        let (high, low) = callback.as_jlongs();
        env.call_static_method(
            <&jni::objects::JClass>::from(host.as_obj()),
            "requestPermissions",
            "(Landroid/app/Activity;[Ljava/lang/String;JJ)V",
            &[
                JValue::Object(activity),
                JValue::Object(&array),
                JValue::Long(high),
                JValue::Long(low),
            ],
        )
        .ok()?;
        Some(())
    });

    if dispatched.is_none() {
        return Err(Error::ActivityUnavailable);
    }

    let states = receiver
        .await
        .map_err(|_| Error::PermissionRequestCancelled)?;

    // The callback fired exactly once; it is safe to free the closure now.
    drop(callback);

    Ok(states)
}
