use jni::{
    objects::{GlobalRef, JClass, JObject, JValue},
    sys::jlong,
    JNIEnv, NativeMethod,
};

use crate::android::java::Result;

/// A boxed Rust closure invokable from Java through the generic native
/// callback trampoline.
type JniClosure = Box<dyn FnMut(&mut JNIEnv<'_>, JObject<'_>) + Send + 'static>;

/// Handle to a Rust closure registered as a Java-callable callback.
///
/// The closure is passed to Java as a pair of `long`s (see
/// [`Callback::as_jlongs`]); when the Java side invokes the registered native
/// method with those two longs plus a payload object, the closure is called
/// with the payload.
///
/// Dropping the handle frees the closure. Make sure the Java side can no
/// longer invoke the callback (e.g. the watcher was cleared) before dropping.
pub struct Callback {
    ptr: *mut JniClosure,
}

// SAFETY: the closure is required to be Send and the raw pointer is only
// dereferenced from the JNI callback trampoline.
unsafe impl Send for Callback {}
unsafe impl Sync for Callback {}

impl Callback {
    /// Wrap a Rust closure so it can be invoked from Java.
    pub fn new<F: FnMut(&mut JNIEnv<'_>, JObject<'_>) + Send + 'static>(f: F) -> Self {
        let boxed: JniClosure = Box::new(f);
        Self {
            ptr: Box::into_raw(Box::new(boxed)),
        }
    }

    /// Split the closure pointer into two `jlong`s for passing through Java.
    pub fn as_jlongs(&self) -> (jlong, jlong) {
        let raw = self.ptr as usize as u64;
        (
            ((raw >> 32) & 0xffff_ffff) as jlong,
            (raw & 0xffff_ffff) as jlong,
        )
    }
}

impl Drop for Callback {
    fn drop(&mut self) {
        drop(unsafe { Box::from_raw(self.ptr) });
    }
}

/// Generic callback system for loading DEX classes and registering native
/// methods, the Kotlin→Rust event stream replacing Tauri's `Channel`.
pub struct CallbackSystem {
    bytecode: &'static [u8],
    class_name: &'static str,
    callback_name: &'static str,
    callback_signature: &'static str,
}

impl CallbackSystem {
    /// Create a new callback system.
    ///
    /// # Arguments
    ///
    /// * `bytecode` - The compiled DEX bytecode
    /// * `class_name` - The fully qualified Java class name
    /// * `callback_name` - The name of the native callback method
    /// * `callback_signature` - The JNI signature of the callback method.
    ///   The method must take two `long`s (the closure pointer) followed by a
    ///   single object payload, e.g. `(JJLjava/lang/String;)V`.
    pub fn new(
        bytecode: &'static [u8],
        class_name: &'static str,
        callback_name: &'static str,
        callback_signature: &'static str,
    ) -> Self {
        Self {
            bytecode,
            class_name,
            callback_name,
            callback_signature,
        }
    }

    /// Load the DEX class and register the native callback method.
    ///
    /// This function handles the boilerplate of:
    /// 1. Creating an `InMemoryDexClassLoader` (parented to `parent`'s
    ///    classloader so framework and app classes resolve)
    /// 2. Loading the specified class
    /// 3. Registering the native callback method
    ///
    /// Returns a `GlobalRef` to the loaded class, or an error if loading
    /// fails.
    pub fn load_and_register(
        &self,
        env: &mut JNIEnv<'_>,
        parent: &JObject<'_>,
    ) -> Result<GlobalRef> {
        let callback_class = self.load_dex_class(env, parent)?;
        register_native_callback(
            env,
            &callback_class,
            self.callback_name,
            self.callback_signature,
        )?;
        let global = env.new_global_ref(callback_class)?;
        Ok(global)
    }

    /// Load the DEX class from bytecode.
    fn load_dex_class<'a>(&self, env: &mut JNIEnv<'a>, parent: &JObject<'_>) -> Result<JClass<'a>> {
        let class = load_dex_class(env, self.bytecode, self.class_name, parent)?;
        Ok(class)
    }
}

/// Load a class from in-memory DEX bytecode via `InMemoryDexClassLoader`.
///
/// The loader is parented to `parent`'s classloader (typically the current
/// Activity) so that framework, Kotlin runtime and app-shipped library
/// classes referenced by the DEX resolve correctly.
pub fn load_dex_class<'a>(
    env: &mut JNIEnv<'a>,
    bytecode: &[u8],
    class_name: &str,
    parent: &JObject<'_>,
) -> Result<JClass<'a>> {
    const IN_MEMORY_LOADER: &str = "dalvik/system/InMemoryDexClassLoader";

    let parent_loader = env
        .call_method(parent, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;

    // Create a ByteBuffer from our DEX bytecode
    let byte_buffer =
        unsafe { env.new_direct_byte_buffer(bytecode.as_ptr() as *mut u8, bytecode.len()) }?;

    // Create an InMemoryDexClassLoader with our DEX bytecode
    let dex_class_loader = env.new_object(
        IN_MEMORY_LOADER,
        "(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V",
        &[JValue::Object(&byte_buffer), JValue::Object(&parent_loader)],
    )?;

    // Load our class
    let class_name = env.new_string(class_name)?;
    let class = env
        .call_method(
            &dex_class_loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[JValue::Object(&class_name)],
        )?
        .l()?;

    Ok(class.into())
}

/// Register the generic native callback trampoline as `name` on `class`.
pub fn register_native_callback<'a>(
    env: &mut JNIEnv<'a>,
    class: &JClass<'a>,
    name: &str,
    signature: &str,
) -> Result<()> {
    env.register_native_methods(
        class,
        &[NativeMethod {
            name: name.into(),
            sig: signature.into(),
            fn_ptr: rust_callback as *mut _,
        }],
    )?;
    Ok(())
}

/// Generic native callback function called from Java.
///
/// SAFETY: This function is called from Java and must maintain proper memory
/// safety. The closure pointer is valid as long as the corresponding
/// [`Callback`] has not been dropped.
unsafe extern "C" fn rust_callback<'a>(
    mut env: JNIEnv<'a>,
    _class: JObject<'a>,
    handler_ptr_high: jlong,
    handler_ptr_low: jlong,
    payload: JObject<'a>,
) {
    // Reconstruct the pointer from two i64 values (for 64-bit pointers)
    #[cfg(not(target_pointer_width = "64"))]
    compile_error!("Only 64-bit Android targets are supported");

    let handler_ptr_raw: usize =
        (((handler_ptr_high as u64) << 32) | (handler_ptr_low as u64 & 0xffff_ffff)) as usize;

    let closure: &mut JniClosure = unsafe { &mut *(handler_ptr_raw as *mut JniClosure) };

    // Use the local reference for this JNI frame; avoid leaking a global ref.
    closure(&mut env, payload);
}
