#!/usr/bin/env bash
# Build the owner-private native Android development candidate. Never signs or uploads.
set -euo pipefail
export LC_ALL=C TZ=UTC

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
NDK_REVISION=27.2.12479018
MIN_SDK=26
COMPILE_SDK=35
BUILD_TOOLS_VERSION=35.0.0
ENGINE_PIN=e35589df9d6f43b42ec987c7b088bde65bf0afd4
ENGINE_VERSION=0.8.0
EIDOLITH_ROOT="${EIDOLITH_ROOT:-$ROOT/upstream}"
ANDROID_SDK_ROOT="${ANDROID_SDK_ROOT:?Set ANDROID_SDK_ROOT to an Android SDK 35 installation}"
ANDROID_NDK_ROOT="${ANDROID_NDK_ROOT:-$ANDROID_SDK_ROOT/ndk/$NDK_REVISION}"
BUILD_TOOLS="${ANDROID_BUILD_TOOLS:-$ANDROID_SDK_ROOT/build-tools/$BUILD_TOOLS_VERSION}"
ANDROID_JAR="$ANDROID_SDK_ROOT/platforms/android-$COMPILE_SDK/android.jar"
ANDROID_JAR="${DEMIURGE_ANDROID_JAR:-$ANDROID_JAR}"
OUT="${DEMIURGE_ANDROID_OUT:-$ROOT/local-build/android-arm64}"
NDK_BIN="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin"
CXX="$NDK_BIN/aarch64-linux-android${MIN_SDK}-clang++"
MANIFEST="$ROOT/android/app/src/main/AndroidManifest.xml"
RES="$ROOT/android/app/src/main/res"
BRIDGE="$ROOT/android/native/bridge.cpp"
LUMEN="$EIDOLITH_ROOT/native/lumen"
LUMEN_PATCH="$ROOT/android/native/patches/eidolith-foreground-particle.patch"
CARGO="${CARGO:-cargo}"

fail() { printf 'build-arm64: %s\n' "$*" >&2; exit 1; }
need_file() { [[ -f "$1" ]] || fail "missing file: $1"; }
need_exec() { command -v "$1" >/dev/null || fail "missing executable: $1"; }

for item in "$CXX" "$BUILD_TOOLS/aapt2" "$BUILD_TOOLS/zipalign" "$CARGO" git zip unzip python3 patch tar; do
    need_exec "$item"
done
for item in "$MANIFEST" "$BRIDGE" "$ANDROID_JAR" "$BUILD_TOOLS/lib/d8.jar" "$LUMEN/eidolith_lumen_vk.cpp" "$EIDOLITH_ROOT/LICENSE" "$EIDOLITH_ROOT/VERSION" "$ROOT/Cargo.lock" "$LUMEN_PATCH"; do
    need_file "$item"
done
[[ "$(git -C "$EIDOLITH_ROOT" rev-parse HEAD 2>/dev/null)" == "$ENGINE_PIN" ]] || fail 'upstream engine differs from the exact pinned commit'
[[ -z "$(git -C "$EIDOLITH_ROOT" status --porcelain --untracked-files=all)" ]] || fail 'upstream engine tree is not clean'
[[ "$(cat "$EIDOLITH_ROOT/VERSION")" == "$ENGINE_VERSION" ]] || fail 'upstream engine version file differs from the expected release'
grep -Eq "^Pkg\.Revision[[:space:]]*=[[:space:]]*$NDK_REVISION[[:space:]]*$" "$ANDROID_NDK_ROOT/source.properties" ||
    fail "install the pinned NDK $NDK_REVISION"
grep -Eq "^Pkg\.Revision[[:space:]]*=[[:space:]]*$BUILD_TOOLS_VERSION[[:space:]]*$" "$BUILD_TOOLS/source.properties" ||
    fail "install the pinned Android build tools $BUILD_TOOLS_VERSION"

JAVA="${JAVA_HOME:+$JAVA_HOME/bin/}java"
JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
need_exec "$JAVA"
if [[ -n "${DEMIURGE_ECJ_JAR:-}" ]]; then
    need_file "$DEMIURGE_ECJ_JAR"
else
    need_exec "$JAVAC"
fi

mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
STAGE="$(mktemp -d "$OUT/build.XXXXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/classes" "$STAGE/dex" "$STAGE/pkg/lib/arm64-v8a" "$STAGE/pkg/META-INF"
# Check the Android bootclasspath and D8 before expensive Rust/NDK work.
# A plain JVM typecheck does not cover these constraints.
mapfile -d '' -t sources < <(find "$ROOT/android/app/src/main/java" -type f -name '*.java' -print0 | sort -z)
(("${#sources[@]}" > 0)) || fail 'no Java host sources found'
if [[ -n "${DEMIURGE_ECJ_JAR:-}" ]]; then
    "$JAVA" -jar "$DEMIURGE_ECJ_JAR" -proc:none -source 8 -target 8 \
        -d "$STAGE/classes" -classpath "$ANDROID_JAR" "${sources[@]}"
else
    "$JAVAC" -proc:none -source 8 -target 8 -Xlint:-options \
        -d "$STAGE/classes" -bootclasspath "$ANDROID_JAR" "${sources[@]}"
fi
mapfile -d '' -t classes < <(find "$STAGE/classes" -type f -name '*.class' -print0 | sort -z)
(("${#classes[@]}" > 0)) || fail 'no compiled Java host classes'
"$JAVA" -cp "$BUILD_TOOLS/lib/d8.jar" com.android.tools.r8.D8 --release \
    --min-api "$MIN_SDK" --lib "$ANDROID_JAR" --output "$STAGE/dex" "${classes[@]}"
need_file "$STAGE/dex/classes.dex"

python3 "$ROOT/android/tools/stage-lumen-particle.py" "$EIDOLITH_ROOT" "$STAGE/engine" \
    "$LUMEN_PATCH" "$STAGE/pkg/META-INF/EIDOLITH-DOWNSTREAM.json"
cp "$LUMEN_PATCH" "$STAGE/pkg/META-INF/EIDOLITH-FOREGROUND-PARTICLE.patch"
LUMEN="$STAGE/engine/native/lumen"
export CARGO_TARGET_DIR="$OUT/cargo"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$NDK_BIN/aarch64-linux-android${MIN_SDK}-clang"
export CARGO_INCREMENTAL=0

"$CARGO" build --release --locked --offline --manifest-path "$ROOT/Cargo.toml" \
    --target aarch64-linux-android -p demiurge-lumen-host
RUST_LIB="$CARGO_TARGET_DIR/aarch64-linux-android/release/libdemiurge_lumen_host.a"
need_file "$RUST_LIB"

"$CXX" -std=c++17 -O2 -fPIC -Wall -Wextra -shared -static-libstdc++ \
    -fvisibility=hidden -ffunction-sections -fdata-sections -I"$LUMEN" \
    -Wl,-z,max-page-size=16384,-z,common-page-size=16384,--gc-sections,--no-undefined \
    -Wl,-soname,libdemiurge.so \
    "$BRIDGE" "$LUMEN/eidolith_lumen_vk.cpp" "$RUST_LIB" \
    -landroid -llog -lvulkan -ldl -lm \
    -o "$STAGE/pkg/lib/arm64-v8a/libdemiurge.so"
"$NDK_BIN/llvm-strip" --strip-debug "$STAGE/pkg/lib/arm64-v8a/libdemiurge.so"

debug_args=()
case "${DEMIURGE_TEST_DEBUGGABLE:-0}" in
    0) ;;
    1) debug_args+=(--debug-mode) ;;
    *) fail 'DEMIURGE_TEST_DEBUGGABLE must be 0 or 1' ;;
esac
[[ "${DEMIURGE_TEST_ISOLATED_LAUNCHER:-0}" == 0 ]] ||
    fail 'this retired switch is only supported at the isolated-trial source revision'
"$BUILD_TOOLS/aapt2" compile --dir "$RES" -o "$STAGE/resources.zip"
"$BUILD_TOOLS/aapt2" link -I "$ANDROID_JAR" --manifest "$MANIFEST" "${debug_args[@]}" \
    --min-sdk-version "$MIN_SDK" --target-sdk-version "$COMPILE_SDK" \
    --version-code 61 --version-name 0.3.10-world-chronicle --auto-add-overlay -R "$STAGE/resources.zip" \
    -o "$STAGE/base.apk"
cp "$STAGE/dex/classes.dex" "$STAGE/pkg/classes.dex"
cp "$EIDOLITH_ROOT/LICENSE" "$STAGE/pkg/META-INF/LICENSE-EIDOLITH.txt"
printf 'EIDOLITH ETHELIA v%s\nCommit: %s\nSource: https://github.com/ShamelesAbyss/EIDOLITH\n' \
    "$ENGINE_VERSION" "$ENGINE_PIN" > "$STAGE/pkg/META-INF/NOTICE-EIDOLITH.txt"
if [[ -d "$ROOT/assets/runtime" ]]; then
    mkdir -p "$STAGE/pkg/assets/runtime" "$STAGE/pkg/assets/art"
    cp -f "$ROOT/assets/runtime/"* "$STAGE/pkg/assets/runtime/"
    [[ -f "$ROOT/assets/art/demiurge_key_art_banner.jpg" ]] && \
        cp -f "$ROOT/assets/art/demiurge_key_art_banner.jpg" "$STAGE/pkg/assets/art/"
    [[ -f "$ROOT/assets/manifest.json" ]] && \
        cp -f "$ROOT/assets/manifest.json" "$STAGE/pkg/assets/manifest.json"
fi
bash "$ROOT/android/tools/add-apk-members.sh" "$STAGE/pkg" "$STAGE/base.apk"
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$STAGE/base.apk" "$STAGE/Demiurge-wildlife-arm64-unsigned.apk"
"$BUILD_TOOLS/zipalign" -c -P 16 4 "$STAGE/Demiurge-wildlife-arm64-unsigned.apk"
unzip -tq "$STAGE/Demiurge-wildlife-arm64-unsigned.apk"
python3 "$ROOT/android/tools/verify-engine-apk.py" \
    "$STAGE/Demiurge-wildlife-arm64-unsigned.apk" "$LUMEN" "$ENGINE_VERSION" "$ENGINE_PIN"
python3 - "$STAGE/Demiurge-wildlife-arm64-unsigned.apk" "$STAGE/pkg/META-INF" <<'PYPROVENANCE'
import sys
from pathlib import Path
from zipfile import ZipFile
with ZipFile(sys.argv[1]) as apk:
    for name in ("EIDOLITH-DOWNSTREAM.json", "EIDOLITH-FOREGROUND-PARTICLE.patch"):
        if apk.read("META-INF/" + name) != (Path(sys.argv[2]) / name).read_bytes():
            raise SystemExit("packaged downstream provenance does not match validated stage")
PYPROVENANCE
python3 "$ROOT/android/tools/verify-painterly-apk.py" \
    "$STAGE/Demiurge-wildlife-arm64-unsigned.apk" "$ROOT/assets/manifest.json"
mv "$STAGE/Demiurge-wildlife-arm64-unsigned.apk" "$OUT/"
printf 'Unsigned candidate: %s\n' "$OUT/Demiurge-wildlife-arm64-unsigned.apk"
sha256sum "$OUT/Demiurge-wildlife-arm64-unsigned.apk"
