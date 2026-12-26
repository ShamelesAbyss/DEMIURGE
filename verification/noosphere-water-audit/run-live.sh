#!/usr/bin/env bash
# Separate diagnostics build stage; never builds, signs or installs an APK.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
engine="$(cd "${1:?Supply local EIDOLITH v0.5.0 source}" && pwd)"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
flavor="$out/staged"
mkdir -p "$flavor" "$out/eidolith" "$out/baseline" "$out/audited"
cp "$root/Cargo.toml" "$root/Cargo.lock" "$flavor/"
cp -R "$root/core" "$root/crates" "$root/android" "$flavor/"
cp -R "$engine/engine/eidolith/." "$out/eidolith/"
git -C "$out/eidolith" init -q
git -C "$out/eidolith" add -f -A
test "$(git -C "$out/eidolith" write-tree)" = 8d46d81b5fe203a634798c9b3c9c599c89a4fe36
rm -rf "$out/eidolith/.git"
python3 "$here/stage-live.py" "$flavor" "$out/eidolith" "$here/probe.rs"
cp "$here/LabWaterAudit.java" "$flavor/android/app/src/main/java/com/shamelessabyss/demiurge/"
cp "$here/water_audit_jni.hpp" "$flavor/android/native/"
CARGO_TARGET_DIR="$out/base-target" cargo build --manifest-path "$root/Cargo.toml" --offline --locked --release -p demiurge-lumen-host
cargo generate-lockfile --manifest-path "$flavor/Cargo.toml" --offline
CARGO_TARGET_DIR="$out/flavor-target" cargo build --manifest-path "$flavor/Cargo.toml" --offline --locked --release -p demiurge-lumen-host
"${CXX:-c++}" -std=c++17 -O2 -Wall -Wextra -Werror "$here/live_probe.cpp" "$out/base-target/release/libdemiurge_lumen_host.a" -lpthread -ldl -lm -o "$out/base"
"${CXX:-c++}" -std=c++17 -O2 -Wall -Wextra -Werror -DAUDIT "$here/live_probe.cpp" "$out/flavor-target/release/libdemiurge_lumen_host.a" -lpthread -ldl -lm -o "$out/live"
"$out/base" "$out/baseline"
"$out/live" "$out/audited"
diff -r "$out/baseline" "$out/audited"
echo "Default and optional inspector produced byte-identical save sequences."
javac="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
java="${JAVA_HOME:+$JAVA_HOME/bin/}java"
mkdir "$out/jvm"
"$javac" -d "$out/jvm" "$here/LabWaterAudit.java" "$here/LabWaterAuditTest.java"
"$java" -cp "$out/jvm" com.shamelessabyss.demiurge.LabWaterAuditTest
java_home="${JAVA_HOME:-$(dirname "$(dirname "$(readlink -f "$(command -v javac)")")")}"
test -f "$java_home/include/jni.h"
test -f "$java_home/include/linux/jni_md.h"
"$javac" -d "$out/jvm" "$here/LabWaterAudit.java" "$here/LiveWaterAuditJniTest.java"
"${CXX:-c++}" -std=c++17 -shared -fPIC -O2 -Wall -Wextra -Werror -Wl,--no-undefined \
    -I"$java_home/include" -I"$java_home/include/linux" "$here/live_jni.cpp" \
    "$out/flavor-target/release/libdemiurge_lumen_host.a" -lpthread -ldl -lm -o "$out/libwateraudit_test.so"
"$java" -cp "$out/jvm" com.shamelessabyss.demiurge.LiveWaterAuditJniTest "$out/libwateraudit_test.so"
if [[ -n "${DEMIURGE_AUDIT_ANDROID_JAR:-}${DEMIURGE_AUDIT_NDK_BIN:-}" ]]; then
  jar="${DEMIURGE_AUDIT_ANDROID_JAR:?Supply both Android jar and NDK bin}"
  ndk="${DEMIURGE_AUDIT_NDK_BIN:?Supply both Android jar and NDK bin}"
  mkdir "$out/javac"
  mapfile -d '' -t java_sources < <(find "$flavor/android/app/src/main/java" -name '*.java' -print0)
  "$javac" -proc:none -source 8 -target 8 -Xlint:-options -bootclasspath "$jar" -d "$out/javac" "${java_sources[@]}"
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
  CARGO_TARGET_DIR="$out/flavor-target" cargo build --manifest-path "$flavor/Cargo.toml" --offline --locked --release --target aarch64-linux-android -p demiurge-lumen-host
  "$ndk/aarch64-linux-android26-clang++" -std=c++17 -c -I"$engine/native/lumen" "$flavor/android/native/bridge.cpp" -o "$out/bridge.o"
  "$ndk/llvm-nm" --defined-only "$out/bridge.o" | grep -F ' T Java_com_shamelessabyss_demiurge_DemiurgeActivity_lastWaterAudit'
  "$ndk/llvm-nm" --defined-only "$out/flavor-target/aarch64-linux-android/release/libdemiurge_lumen_host.a" 2>/dev/null > "$out/symbols" || test -s "$out/symbols"
  grep -F ' T dm_world_last_water_audit' "$out/symbols"
  echo "SDK35 Java and Android ARM64 native components verified; not an APK or device test."
fi
