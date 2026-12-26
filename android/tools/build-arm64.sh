#!/usr/bin/env bash
# Build the owner-private native Android development candidate. Never signs or uploads.
set -euo pipefail
umask 022
export LC_ALL=C TZ=UTC

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
NDK_REVISION=27.2.12479018
MIN_SDK=26
COMPILE_SDK=35
BUILD_TOOLS_VERSION=35.0.0
ENGINE_PIN=1d0e71641841c39c2efc0eaaed67ca17fe3d1433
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
BRIDGE="$ROOT/android/native/bridge.cpp"
LUMEN="$EIDOLITH_ROOT/native/lumen"
CARGO="${CARGO:-cargo}"

fail() { printf 'build-arm64: %s\n' "$*" >&2; exit 1; }
need_file() { [[ -f "$1" ]] || fail "missing file: $1"; }
need_exec() { command -v "$1" >/dev/null || fail "missing executable: $1"; }

for item in "$CXX" "$BUILD_TOOLS/aapt2" "$BUILD_TOOLS/zipalign" "$CARGO" git zip unzip python3; do
    need_exec "$item"
done
for item in "$MANIFEST" "$BRIDGE" "$ANDROID_JAR" "$BUILD_TOOLS/lib/d8.jar" "$LUMEN/eidolith_lumen_vk.cpp" "$EIDOLITH_ROOT/LICENSE" "$ROOT/Cargo.lock"; do
    need_file "$item"
done
[[ "$(git -C "$EIDOLITH_ROOT" rev-parse HEAD 2>/dev/null)" == "$ENGINE_PIN" ]] || fail 'upstream engine differs from the exact pinned commit'
[[ -z "$(git -C "$EIDOLITH_ROOT" status --porcelain --untracked-files=all)" ]] || fail 'upstream engine tree is not clean'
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

debug_args=()
case "${DEMIURGE_TEST_DEBUGGABLE:-0}" in
    0) ;;
    1) debug_args+=(--debug-mode) ;;
    *) fail 'DEMIURGE_TEST_DEBUGGABLE must be 0 or 1' ;;
esac
case "${DEMIURGE_TEST_ISOLATED_LAUNCHER:-0}" in
    0) ;;
    1)
        [[ "${DEMIURGE_TEST_DEBUGGABLE:-0}" == 1 ]] ||
            fail 'isolated test launcher requires the debuggable test build'
        python3 - "$MANIFEST" "$STAGE/TestManifest.xml" <<'PYXML'
import sys
from xml.etree import ElementTree as ET
ns = 'http://schemas.android.com/apk/res/android'
ET.register_namespace('android', ns)
android = '{' + ns + '}'
doc = ET.parse(sys.argv[1])
for activity in doc.findall('./application/activity'):
    if activity.get(android + 'name') == '.DemiurgeActivity':
        ET.SubElement(activity, 'meta-data', {
            android + 'name': 'demiurge.experimental_isolated_renderer',
            android + 'value': 'true',
        })
        break
else:
    raise SystemExit('DemiurgeActivity missing from test manifest')
doc.write(sys.argv[2], encoding='utf-8', xml_declaration=True)
PYXML
        MANIFEST="$STAGE/TestManifest.xml"
        ;;
    *) fail 'DEMIURGE_TEST_ISOLATED_LAUNCHER must be 0 or 1' ;;
esac
"$BUILD_TOOLS/aapt2" link -I "$ANDROID_JAR" --manifest "$MANIFEST" "${debug_args[@]}" \
    --min-sdk-version "$MIN_SDK" --target-sdk-version "$COMPILE_SDK" \
    --version-code 13 --version-name 0.1.12-isolated-trial \
    -o "$STAGE/base.apk"
cp "$STAGE/dex/classes.dex" "$STAGE/pkg/classes.dex"
cp "$EIDOLITH_ROOT/LICENSE" "$STAGE/pkg/META-INF/LICENSE-EIDOLITH.txt"
printf 'EIDOLITH INFINITUM v0.3.0\nCommit: %s\nSource: https://github.com/ShamelesAbyss/EIDOLITH\n' \
    "$ENGINE_PIN" > "$STAGE/pkg/META-INF/NOTICE-EIDOLITH.txt"
touch -t 198001010000 "$STAGE/pkg/classes.dex" "$STAGE/pkg/lib/arm64-v8a/libdemiurge.so" \
    "$STAGE/pkg/META-INF/"*.txt
(cd "$STAGE/pkg" && zip -q -X -0 "$STAGE/base.apk" classes.dex lib/arm64-v8a/libdemiurge.so META-INF/*.txt)
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$STAGE/base.apk" "$STAGE/Demiurge-wildlife-arm64-unsigned.apk"
"$BUILD_TOOLS/zipalign" -c -P 16 4 "$STAGE/Demiurge-wildlife-arm64-unsigned.apk"
unzip -tq "$STAGE/Demiurge-wildlife-arm64-unsigned.apk"
mv "$STAGE/Demiurge-wildlife-arm64-unsigned.apk" "$OUT/"
printf 'Unsigned candidate: %s\n' "$OUT/Demiurge-wildlife-arm64-unsigned.apk"
sha256sum "$OUT/Demiurge-wildlife-arm64-unsigned.apk"
