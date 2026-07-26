// Copyright 2019-2023 Tauri Programme within The Commons Conservancy
// SPDX-License-Identifier: Apache-2.0
// SPDX-License-Identifier: MIT

const COMMANDS: &[&str] = &[
    "get_current_position",
    "watch_position",
    "clear_watch",
    "check_permissions",
    "request_permissions",
];

fn main() {
    // The Android/Kotlin and iOS implementations now live in the
    // `platform-geolocation` core crate; no Tauri mobile plugin classes are
    // packaged anymore.
    let result = tauri_plugin::Builder::new(COMMANDS)
        .global_api_script_path("./api-iife.js")
        .try_build();

    // when building documentation for Android the plugin build result is always Err() and is irrelevant to the crate documentation build
    if !(cfg!(docsrs) && std::env::var("TARGET").unwrap().contains("android")) {
        result.unwrap();
    }
}
