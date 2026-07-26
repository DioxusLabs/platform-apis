# platform-geolocation

Framework-agnostic access to the device's current position, extracted from
`tauri-plugin-geolocation`. Consumed by the Tauri plugin and the Dioxus
adapter; plain `cargo build` works — no Tauri or `dx` CLI required.

## API

```rust
get_current_position(Option<PositionOptions>) -> Result<Position>
watch_position(PositionOptions, impl Fn(WatchEvent)) -> Result<WatchId>
clear_watch(WatchId) -> Result<()>
check_permissions() -> Result<PermissionStatus>
async request_permissions(Option<Vec<PermissionType>>) -> Result<PermissionStatus>
```

## Platform backends

- **Android**: Kotlin bridge (`android/src/main/java/`) on top of the
  framework `LocationManager` (no Google Play Services dependency), shipped
  as a prebuilt DEX (`android/prebuilt/geolocation.dex`) embedded via
  `include_bytes!` and loaded through `platform-host`'s
  `InMemoryDexClassLoader` machinery. Regenerate with `android/regen-dex.sh`
  after editing the Kotlin source. Permission requests go through
  `platform-host`'s `NativeHost` using the raw permission strings
  `android.permission.ACCESS_FINE_LOCATION` /
  `android.permission.ACCESS_COARSE_LOCATION` — remember to declare them in
  your `AndroidManifest.xml`.
- **iOS**: pure Rust on top of `objc2-core-location` (`CLLocationManager` +
  delegate); no Swift or SwiftPM packaging. Add
  `NSLocationWhenInUseUsageDescription` to your `Info.plist`.
- **Other platforms**: all APIs return `Error::UnsupportedPlatform`.
