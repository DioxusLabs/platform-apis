//! Android host runtime: JNI access to the current Activity, a generic
//! Kotlin→Rust callback channel and the `NativeHost` permission bridge.

pub mod activity;
pub mod callback;
pub mod host;
pub mod java;
pub mod permissions;

pub use activity::{invalidate_activity, with_activity};
pub use callback::{load_dex_class, register_native_callback, Callback, CallbackSystem};
pub use host::native_host_class;
pub use java::*;
