#!/usr/bin/env bash
# Regenerate the prebuilt DEX embedded in the platform-host Rust crate.
#
# Requirements:
# - kotlinc on PATH (https://kotlinlang.org/docs/command-line.html)
# - ANDROID_HOME pointing at an Android SDK with a platforms/android-* and a
#   build-tools/* (for d8) installation.
set -euo pipefail

cd "$(dirname "$0")"

ANDROID_HOME="${ANDROID_HOME:-$HOME/android-sdk}"
ANDROID_JAR="$(ls -d "$ANDROID_HOME"/platforms/android-*/android.jar | sort -V | tail -1)"
D8="$(ls -d "$ANDROID_HOME"/build-tools/*/d8 | sort -V | tail -1)"

BUILD_DIR="$(mktemp -d)"
trap 'rm -rf "$BUILD_DIR"' EXIT

kotlinc -classpath "$ANDROID_JAR" \
    -jvm-target 1.8 \
    src/main/java/dev/dioxus/platform/NativeHost.kt \
    -d "$BUILD_DIR/classes"

# Bundle the Kotlin stdlib into the DEX so the class also loads in host apps
# that don't ship Kotlin themselves (e.g. plain winit/android-activity apps).
KOTLIN_STDLIB="$(dirname "$(command -v kotlinc)")/../lib/kotlin-stdlib.jar"

"$D8" --release --min-api 24 \
    --lib "$ANDROID_JAR" \
    --output "$BUILD_DIR" \
    "$BUILD_DIR"/classes/dev/dioxus/platform/*.class \
    "$KOTLIN_STDLIB"

mkdir -p prebuilt
cp "$BUILD_DIR/classes.dex" prebuilt/native_host.dex
echo "Wrote prebuilt/native_host.dex"
