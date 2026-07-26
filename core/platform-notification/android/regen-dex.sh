#!/usr/bin/env bash
# Regenerate the prebuilt DEX embedded in the platform-notification Rust crate.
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
    src/main/java/dev/dioxus/notification/*.kt \
    -d "$BUILD_DIR/classes"

# Bundle the Kotlin stdlib into the DEX so the classes also load in host apps
# that don't ship Kotlin themselves (e.g. plain winit/android-activity apps).
KOTLIN_STDLIB="$(dirname "$(command -v kotlinc)")/../lib/kotlin-stdlib.jar"

"$D8" --release --min-api 24 \
    --lib "$ANDROID_JAR" \
    --output "$BUILD_DIR" \
    $(find "$BUILD_DIR/classes" -name '*.class') \
    "$KOTLIN_STDLIB"

mkdir -p prebuilt
cp "$BUILD_DIR/classes.dex" prebuilt/notification.dex
echo "Wrote prebuilt/notification.dex"
