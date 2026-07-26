//! Access to the `dev.dioxus.platform.NativeHost` Kotlin class.
//!
//! `NativeHost` (see `android/src/main/java/dev/dioxus/platform/NativeHost.kt`
//! in this crate's source directory) replaces Tauri's
//! `app.tauri.plugin.PluginManager` for the pieces the core crates need:
//! permission-request dispatch and lifecycle forwarding.
//!
//! The class is resolved from the application classloader when the host app
//! includes the `platform-host` Android library; otherwise the prebuilt DEX
//! embedded in this crate is loaded via `InMemoryDexClassLoader` so that
//! plain-cargo consumers work without any Gradle integration.

use std::sync::OnceLock;

use jni::{objects::GlobalRef, JNIEnv};

use crate::android::callback::{load_dex_class, register_native_callback};
use crate::android::java::{load_class_from_classloader, Result};

/// Prebuilt DEX containing `dev.dioxus.platform.NativeHost`.
///
/// Regenerate with `core/platform-host/android/regen-dex.sh`.
static NATIVE_HOST_DEX: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/android/prebuilt/native_host.dex"
));

const NATIVE_HOST_CLASS: &str = "dev.dioxus.platform.NativeHost";
const PERMISSION_CALLBACK_NAME: &str = "nativeOnPermissionsResult";
const PERMISSION_CALLBACK_SIGNATURE: &str = "(JJLjava/lang/String;)V";

static NATIVE_HOST: OnceLock<GlobalRef> = OnceLock::new();

/// Get (loading and initializing if necessary) the `NativeHost` class.
///
/// `activity` is used as the parent classloader when falling back to the
/// embedded DEX.
pub fn native_host_class<'e>(
    env: &mut JNIEnv<'e>,
    activity: &jni::objects::JObject<'_>,
) -> Result<&'static GlobalRef> {
    if let Some(class) = NATIVE_HOST.get() {
        return Ok(class);
    }

    // Prefer the class shipped with the app (Gradle library) so that it
    // shares the app's classloader; fall back to the embedded DEX.
    let class = match load_class_from_classloader(env, NATIVE_HOST_CLASS) {
        Ok(class) => class,
        Err(_) => {
            // `Class.forName` failure leaves a pending ClassNotFoundException.
            let _ = env.exception_clear();
            load_dex_class(env, NATIVE_HOST_DEX, NATIVE_HOST_CLASS, activity)?
        }
    };

    register_native_callback(
        env,
        &class,
        PERMISSION_CALLBACK_NAME,
        PERMISSION_CALLBACK_SIGNATURE,
    )?;

    let global = env.new_global_ref(class)?;
    let _ = NATIVE_HOST.set(global);
    Ok(NATIVE_HOST.get().expect("NativeHost class just set"))
}
