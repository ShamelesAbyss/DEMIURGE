#!/usr/bin/env bash
# JVM boundary test of Android's inset callback inputs; does not launch a device.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
javac="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
java="${JAVA_HOME:+$JAVA_HOME/bin/}java"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
mapfile -d '' -t sources < <(find "$here/src" -type f -name '*.java' -print0 | sort -z)
"$javac" --release 8 -d "$out" "${sources[@]}" \
    "$root/android/app/src/main/java/com/shamelessabyss/demiurge/WorldSafeArea.java"
"$java" -cp "$out" com.shamelessabyss.demiurge.SafeAreaTest
