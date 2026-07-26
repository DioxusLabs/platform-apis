use std::sync::{OnceLock, RwLock};

use jni::{objects::JObject, JNIEnv, JavaVM};

static JAVA_VM: OnceLock<JavaVM> = OnceLock::new();

/// Cached global reference to the Android activity, keyed by the raw context
/// pointer it was created from so that it can be re-resolved when the
/// Activity is recreated (rotation, theme change, ...).
static ACTIVITY: RwLock<Option<(usize, jni::objects::GlobalRef)>> = RwLock::new(None);

/// Execute a JNI operation with the current activity reference.
///
/// This function handles the boilerplate of getting the `JavaVM` and Activity
/// references, caching them for subsequent calls. It's the foundation for
/// most Android mobile API operations.
///
/// The Activity is re-resolved from [`ndk_context`] on every call: if the
/// host recreated its Activity since the last call (e.g. on device rotation)
/// the stale cached reference is discarded and a fresh one is created.
///
/// Returns `Some(R)` if the operation succeeds, `None` if there's an error
/// getting the VM or Activity references.
pub fn with_activity<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Option<R>,
{
    let ctx = ndk_context::android_context();
    let vm = if let Some(vm) = JAVA_VM.get() {
        vm
    } else {
        let raw_vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let _ = JAVA_VM.set(raw_vm);
        JAVA_VM.get()?
    };
    let mut env = vm.attach_current_thread().ok()?;

    let raw = ctx.context() as usize;
    if raw == 0 {
        return None;
    }

    let cached = {
        let guard = ACTIVITY.read().ok()?;
        match guard.as_ref() {
            Some((cached_raw, global)) if *cached_raw == raw => Some(global.clone()),
            _ => None,
        }
    };

    let global = match cached {
        Some(global) => global,
        None => {
            let raw_activity = unsafe { JObject::from_raw(raw as jni::sys::jobject) };
            let global = env.new_global_ref(&raw_activity).ok()?;
            let mut guard = ACTIVITY.write().ok()?;
            *guard = Some((raw, global.clone()));
            global
        }
    };

    let activity_obj = global.as_obj();
    f(&mut env, activity_obj)
}

/// Drop the cached Activity reference.
///
/// Hosts should call this when their Activity is destroyed or recreated; the
/// next [`with_activity`] call re-resolves the Activity from [`ndk_context`].
pub fn invalidate_activity() {
    if let Ok(mut guard) = ACTIVITY.write() {
        *guard = None;
    }
}

/// Access the cached `JavaVM`, initializing it from [`ndk_context`] if
/// needed.
pub fn java_vm() -> Option<&'static JavaVM> {
    if let Some(vm) = JAVA_VM.get() {
        return Some(vm);
    }
    let ctx = ndk_context::android_context();
    let raw_vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let _ = JAVA_VM.set(raw_vm);
    JAVA_VM.get()
}
