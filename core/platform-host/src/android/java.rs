//! Helper functions for common JNI operations.

use jni::{
    objects::{JClass, JObject, JObjectArray, JString, JValue, JValueOwned},
    JNIEnv,
};

/// Result type for JNI operations
pub type Result<T> = std::result::Result<T, jni::errors::Error>;

/// Create a new Java string tied to the current JNI frame
pub fn new_string<'env>(env: &mut JNIEnv<'env>, s: &str) -> Result<JString<'env>> {
    env.new_string(s)
}

/// Create a new object array
pub fn new_object_array<'env>(
    env: &mut JNIEnv<'env>,
    len: i32,
    element_class: &str,
) -> Result<JObjectArray<'env>> {
    env.new_object_array(len, element_class, JObject::null())
}

/// Create a `String[]` from a slice of Rust strings
pub fn new_string_array<'env>(
    env: &mut JNIEnv<'env>,
    strings: &[&str],
) -> Result<JObjectArray<'env>> {
    let array = new_object_array(env, strings.len() as i32, "java/lang/String")?;
    for (i, s) in strings.iter().enumerate() {
        let jstring = new_string(env, s)?;
        env.set_object_array_element(&array, i as i32, jstring)?;
    }
    Ok(array)
}

/// Set an element in an object array
pub fn set_object_array_element<'env>(
    env: &mut JNIEnv<'env>,
    array: &JObjectArray<'env>,
    index: i32,
    element: JString<'env>,
) -> Result<()> {
    env.set_object_array_element(array, index, element)
}

/// Call a static method on a class
pub fn call_static_method<'env, 'obj>(
    env: &mut JNIEnv<'env>,
    class: &JClass<'env>,
    method_name: &str,
    signature: &str,
    args: &[JValue<'env, 'obj>],
) -> Result<JValueOwned<'env>> {
    env.call_static_method(class, method_name, signature, args)
}

/// Call an instance method on an object
pub fn call_method<'env, 'obj>(
    env: &mut JNIEnv<'env>,
    obj: &JObject<'env>,
    method_name: &str,
    signature: &str,
    args: &[JValue<'env, 'obj>],
) -> Result<JValueOwned<'env>> {
    env.call_method(obj, method_name, signature, args)
}

/// Find a Java class by name
pub fn find_class<'env>(env: &mut JNIEnv<'env>, class_name: &str) -> Result<JClass<'env>> {
    env.find_class(class_name)
}

/// Create a new object instance
pub fn new_object<'env, 'obj>(
    env: &mut JNIEnv<'env>,
    class_name: &str,
    signature: &str,
    args: &[JValue<'env, 'obj>],
) -> Result<JObject<'env>> {
    env.new_object(class_name, signature, args)
}

/// Convert a Java string object into a Rust `String`
pub fn get_string(env: &mut JNIEnv<'_>, obj: &JObject<'_>) -> Result<String> {
    let jstring = JString::from(unsafe { JObject::from_raw(obj.as_raw()) });
    let s = env.get_string(&jstring)?;
    Ok(s.into())
}

/// Check if a permission is granted (Activity.checkSelfPermission)
pub fn check_self_permission(
    env: &mut JNIEnv<'_>,
    activity: &JObject<'_>,
    permission: &str,
) -> Result<bool> {
    let permission_string = new_string(env, permission)?;
    let status = env.call_method(
        activity,
        "checkSelfPermission",
        "(Ljava/lang/String;)I",
        &[JValue::Object(&permission_string)],
    )?;

    const PERMISSION_GRANTED: i32 = 0;
    Ok(status.i()? == PERMISSION_GRANTED)
}

/// Check if the rationale UI should be shown for a permission
/// (Activity.shouldShowRequestPermissionRationale)
pub fn should_show_request_permission_rationale(
    env: &mut JNIEnv<'_>,
    activity: &JObject<'_>,
    permission: &str,
) -> Result<bool> {
    let permission_string = new_string(env, permission)?;
    let result = env.call_method(
        activity,
        "shouldShowRequestPermissionRationale",
        "(Ljava/lang/String;)Z",
        &[JValue::Object(&permission_string)],
    )?;
    result.z()
}

/// Load a Java class from the APK's classloader
pub fn load_class_from_classloader<'env>(
    env: &mut JNIEnv<'env>,
    class_name: &str,
) -> Result<JClass<'env>> {
    let class_name_jstring = new_string(env, class_name)?;
    let class = env.call_static_method(
        "java/lang/Class",
        "forName",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        &[JValue::Object(&class_name_jstring)],
    )?;
    Ok(class.l()?.into())
}
