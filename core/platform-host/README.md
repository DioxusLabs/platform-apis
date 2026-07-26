# platform-host

Framework-agnostic host runtime shared by the `platform-*` core crates.
Replaces the pieces of Tauri's plugin machinery (`PluginApi`/`PluginHandle`/
`TauriActivity`) that the core crates need, without depending on Tauri, the
`dx` CLI or any UI framework. Plain `cargo build` works for every target.

## What it provides

- **Android (Rust)**: `android::with_activity(|env, activity| ...)` built on
  `ndk_context` with a cached `JavaVM`. The Activity is re-resolved from
  `ndk_context` on every call, so recreated Activities (rotation, theme
  change) never leave a stale `GlobalRef` behind; hosts can also call
  `android::invalidate_activity()` explicitly.
- **Android (Rust)**: `android::CallbackSystem` / `android::Callback`, a
  generic Kotlin→Rust event stream (`InMemoryDexClassLoader` + registered
  native method) replacing Tauri's `Channel`.
- **Android (Kotlin)**: the `dev.dioxus.platform.NativeHost` class
  (`android/src/main/java/`): lifecycle-aware current-Activity holder and
  permission-request dispatch. A prebuilt DEX of the class is committed at
  `android/prebuilt/native_host.dex` and embedded in this crate, so consumers
  don't need the Android SDK, Gradle or Kotlin at build time. Regenerate it
  with `android/regen-dex.sh` after editing the Kotlin source.
- **Permissions**: `check_permissions(&[&str])` and
  `async request_permissions(&[&str])` taking **raw platform permission
  strings** (e.g. `android.permission.ACCESS_FINE_LOCATION`) and returning a
  `HashMap<String, PermissionState>`. iOS permission requests stay inside
  each core crate (e.g. `CLLocationManager` in `platform-geolocation`).
- **macOS/iOS**: `darwin::run_on_main` / `darwin::run_on_main_sync`
  main-thread dispatch helpers (via `objc2` + `dispatch2`), replacing Tauri's
  `run_on_main_thread`.
- **Swift**: a minimal `NativeHost` (`ios/Sources/`) for app-delegate
  forwarding (openURL, foreground/background). iOS needs no Activity
  equivalent.

## Host integration on Android

Permission requests are dispatched through a headless fragment attached to
the current Activity, so **no forwarding glue is required** for permissions.

For lifecycle events, either auto-wire once (from your Application or main
Activity `onCreate`):

```kotlin
NativeHost.autoWire(application)
```

or forward manually from hosts where auto-wiring is not possible
(Tauri's `TauriActivity`, winit/`android-activity` shells):

```kotlin
class MainActivity : TauriActivity() {
    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); NativeHost.onNewIntent(intent) }
    override fun onActivityResult(req: Int, res: Int, data: Intent?) { super.onActivityResult(req, res, data); NativeHost.onActivityResult(req, res, data) }
    override fun onResume() { super.onResume(); NativeHost.onResume() }
    override fun onPause() { super.onPause(); NativeHost.onPause() }
    override fun onDestroy() { super.onDestroy(); NativeHost.onDestroy() }
}
```
