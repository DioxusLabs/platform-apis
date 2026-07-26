# Contributing: extracting plugins into framework-agnostic core crates

This fork restructures the upstream `tauri-apps/plugins-workspace` so each
plugin's platform logic lives in a plain, framework-agnostic **core crate**,
with thin **Tauri** and **Dioxus** adapters on top:

```
core/
  platform-host/            # shared mobile host runtime (Activity access, callbacks, permissions, main-thread dispatch)
  platform-geolocation/     # pilot: mobile-only plugin
  platform-notification/    # pilot: desktop-heavy plugin
adapters/
  dioxus/dioxus-geolocation/
  dioxus/dioxus-notification/
plugins/                    # Tauri plugins; extracted ones become thin adapters *in place*
examples/
  dioxus-geolocation/       # standalone-workspace Dioxus example
```

Ground rules:

- Core crates must **not** depend on Tauri or the `dx` CLI — plain `cargo
  build` (including `--target aarch64-linux-android` / `aarch64-apple-ios`)
  must work.
- Tauri adapters stay command/ACL-compatible with upstream: crate names,
  `plugin:name|command` strings, JSON shapes, `permissions/*.toml`
  identifiers, `guest-js`/`api-iife.js` all unchanged.
- Permissions use **raw platform permission strings**
  (e.g. `android.permission.ACCESS_FINE_LOCATION`) — no enum/DSL.

## The extraction recipe

Use `platform-geolocation` (mobile bridge) and `platform-notification`
(desktop-heavy) as the reference implementations.

### 1. Create `core/platform-<name>`

- Move the plugin's `src/models.rs` as-is (swap
  `tauri::plugin::PermissionState` for `platform_host::PermissionState` —
  identical serde shape). Make previously `pub(crate)` fields `pub` where the
  adapters need them.
- Define the public Rust API mirroring the plugin's `src/commands.rs`
  command set (one function/method per command, same JSON-compatible types).
- Desktop logic (if any): port the plugin's `desktop.rs`, dropping the
  `tauri::Runtime` generic and `AppHandle`. Replace config lookups with
  explicit constructor parameters (see `AppIdentity` in
  `platform-notification`).

### 2. Android backend

- Write a plain Kotlin object (no `app.tauri` imports) under
  `core/platform-<name>/android/src/main/java/dev/dioxus/<name>/`, exposing
  JSON-in/JSON-out static methods. Adapt the logic from the plugin's
  `android/src/main/java/*.kt`, deleting the `@TauriPlugin`/`@Command`/
  `Invoke` machinery.
- Event streams (Tauri `Channel` replacements) go through
  `platform_host::android::CallbackSystem` — the Kotlin side calls the
  registered native trampoline, the Rust side hands out a `Callback`.
- Permission requests go through `platform_host::android::permissions`
  (raw permission strings, `NativeHost` Kotlin dispatch).
- Rust side: resolve the current Activity per call with
  `platform_host::android::with_activity` (never cache a `GlobalRef` across
  calls — Activities get recreated).
- Build story: commit a prebuilt DEX under `android/prebuilt/` plus a
  `regen-dex.sh` (kotlinc + d8, Kotlin stdlib bundled) so plain-cargo
  consumers don't need the Android SDK. Embed with `include_bytes!` and load
  via `platform_host::android::load_dex_class`. Keep `build.gradle.kts` for
  an optional `.aar` build.
- Caveat: a DEX-only bridge cannot register manifest components
  (`BroadcastReceiver`, `Service`). Features that need them (e.g. scheduled
  notifications) should return a clear error and be documented as gaps.

### 3. iOS backend

- Prefer a pure-Rust rewrite with the `objc2-*` framework crates
  (`define_class!` for delegates), eliminating Swift + SwiftPM packaging —
  see `platform-geolocation/src/ios.rs`. Use
  `platform_host::darwin::run_on_main_sync` for main-thread-only APIs.
- Fall back to keeping Swift with a C-ABI shim only if delegate handling
  proves impractical.

### 4. Gut the Tauri plugin into a thin adapter (in place)

- Keep: crate name, `src/commands.rs`, `permissions/`, `build.rs` codegen
  (minus `android_path`/`ios_path`), `guest-js/`, `api-iife.js`.
- Replace `src/mobile.rs` internals: delete `register_android_plugin`/
  `register_ios_plugin`/`run_mobile_plugin`; call the core crate directly.
  Re-export models from the core crate.
- Delete the plugin's `android/` and `ios/` directories.
- Bridge sync plugin APIs to async core APIs with
  `futures_executor::block_on` (core futures resolve from platform
  callbacks; no tokio required).
- Regression gate: the plugin's example/test apps and the unchanged upstream
  guest-js package must keep working.

### 5. Dioxus adapter

- `adapters/dioxus/dioxus-<name>`: thin hooks + re-exports over the core
  crate. Depend on `dioxus` with `default-features = false,
  features = ["hooks", "signals"]` (no renderer).
- Document required `AndroidManifest.xml` / `Info.plist` entries in the
  crate rustdoc. Reserve a `dx` feature for future manganis-based automatic
  injection.

### Verification checklist

- `cargo check` + `cargo clippy` for the core crate and both adapters on
  host, `aarch64-linux-android` and `aarch64-apple-ios`.
- `cargo fmt`.
- Tauri example apps on desktop + emulator/simulator where available;
  rotate the Android emulator mid-flow to validate Activity recreation.

## Triage of the remaining plugins

| Category | Plugins | Notes |
| --- | --- | --- |
| **Easy desktop extractions** | `clipboard-manager`, `dialog` (rfd), `opener`, `os`, `autostart`, `global-shortcut`, `positioner`, `window-state` | Mostly wrap desktop crates already; recipe step 1 + 4 only. `dialog`/`positioner`/`window-state` need the `HostContext` raw-window-handle hook for window parenting/geometry. |
| **Mobile-bridge extractions** (follow geolocation) | `barcode-scanner`, `biometric`, `haptics`, `nfc`, `deep-link` | Kotlin/Swift → core bridge + `CallbackSystem` for event streams. `deep-link` needs `NativeHost` `onNewIntent` forwarding; `barcode-scanner` needs camera-permission strings and a preview surface. |
| **Keep Tauri-only / defer** | `updater`, `single-instance`, `persisted-scope`, `localhost`, `cli`, `websocket`, `http`, `sql`, `store`, `stronghold`, `log`, `upload`, `fs`, `shell`, `process` | Either deeply tied to Tauri (windowing, scopes, config, updater) or pure-Rust utilities where a core split adds no value. |

## Upstream drift

Keep `guest-js/`, `permissions/` and `src/commands.rs` diff-minimal against
`tauri-apps/plugins-workspace` so rebasing stays feasible.
