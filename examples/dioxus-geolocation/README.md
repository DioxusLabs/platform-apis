# Dioxus geolocation example

Demonstrates the `dioxus-geolocation` adapter over the framework-agnostic
`platform-geolocation` core crate: permission checks/requests and one-shot
position fetching, with no IPC, commands or ACLs.

Ported from the `geolocation-native-plugin` example in the Dioxus repo.

## Running

```sh
dx serve --platform android   # or ios / desktop
```

A plain cargo build also works (no dx/Tauri toolchain required):

```sh
cargo check --target aarch64-linux-android
```

## Required platform entries

Android (`AndroidManifest.xml`):

```xml
<uses-permission android:name="android.permission.ACCESS_COARSE_LOCATION" />
<uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
```

iOS (`Info.plist`):

```xml
<key>NSLocationWhenInUseUsageDescription</key>
<string>This app needs access to your location.</string>
```
