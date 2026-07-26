# platform-notification

Framework-agnostic desktop and mobile notifications, extracted from
`tauri-plugin-notification`. Consumed by the Tauri plugin and the Dioxus
adapter; plain `cargo build` works — no Tauri or `dx` CLI required.

## API

```rust
let notification = Notification::new(AppIdentity {
    identifier: "com.example.app".into(),
    product_name: Some("Example".into()),
    is_dev: false,
});
notification.builder().title("Hello").body("World").show()?;
notification.permission_state()?;
notification.request_permission().await?;
// mobile: cancel, pending, active, remove_active, channels (Android), ...
```

## Platform backends

- **Desktop (Windows/macOS/Linux/BSD)**: `notify-rust`, ported from the
  plugin's `desktop.rs` with the `tauri::Runtime` generic and `AppHandle`
  config lookups replaced by the explicit [`AppIdentity`] constructor
  parameter. The optional `windows7-compat` feature exposes
  `desktop::show_win7` (must be called on the main thread with the icon RGBA
  passed in by the adapter).
- **Android**: Kotlin bridge (`android/src/main/java/`) on top of the
  framework `android.app.Notification.Builder` (no androidx/Tauri
  dependency), shipped as a prebuilt DEX (`android/prebuilt/notification.dex`)
  embedded via `include_bytes!`. Regenerate with `android/regen-dex.sh`.
  Permission requests go through `platform-host`'s `NativeHost` using the raw
  permission string `android.permission.POST_NOTIFICATIONS`.
- **iOS**: pure Rust on top of `objc2-user-notifications`
  (`UNUserNotificationCenter`); no Swift or SwiftPM packaging.

## Not supported yet

- Scheduled notifications (`Schedule`) on Android/iOS: `show` returns an
  error when a schedule is set. (Requires a manifest-registered
  `BroadcastReceiver` on Android, which a DEX-only bridge cannot provide;
  planned via the optional Gradle library.)
- Action types / action events (`register_action_types`).
- Attachments and per-notification sounds on mobile.
