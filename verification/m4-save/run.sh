#!/usr/bin/env bash
# No Android SDK, network, device, or credentials required.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
javac="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
java="${JAVA_HOME:+$JAVA_HOME/bin/}java"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
mapfile -d '' -t stubs < <(find "$here/src" -type f -name '*.java' -print0 | sort -z)
"$javac" --release 8 -Xlint:-options -d "$out" "${stubs[@]}" \
    "$root/android/app/src/main/java/com/shamelessabyss/demiurge/TerrainStore.java" \
    "$root/android/app/src/main/java/com/shamelessabyss/demiurge/FirstLabHelp.java" \
    "$root/android/app/src/main/java/com/shamelessabyss/demiurge/WorldBackup.java" \
    "$root/android/app/src/main/java/com/shamelessabyss/demiurge/WorldBackupInspector.java" \
    "$root/android/app/src/main/java/com/shamelessabyss/demiurge/WorldCatalog.java"
"$java" -cp "$out" com.shamelessabyss.demiurge.TestStore
"$java" -cp "$out" com.shamelessabyss.demiurge.TestBackup
"$java" -cp "$out" com.shamelessabyss.demiurge.TestBackupInspector
"$java" -cp "$out" com.shamelessabyss.demiurge.TestRestore
"$java" -cp "$out" com.shamelessabyss.demiurge.TestWorldCatalog
"$java" -cp "$out" com.shamelessabyss.demiurge.TestTypedWorldStore
