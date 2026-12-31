# ARM64 Android Vulkan terrain-view build

This packages the native terrain tools build as an **unsigned** APK. It does not
test Android startup or Vulkan presentation. It never signs, publishes,
downloads credentials, or invokes a device.

## Dependencies

- Linux x86_64, Bash, Git, Info-ZIP `zip` and `unzip`, JDK 21.
- Android SDK Platform 35, Android Build-Tools 35.0.0, Android NDK
  27.2.12479018 (r27c). Use packages from the Android SDK Manager.
- Rust 1.100.1 and its `aarch64-linux-android` target. The Rust build is
  locked and offline once these programs and targets are installed.
- A clean EIDOLITH v0.8.0 ETHELIA checkout at
  `e35589df9d6f43b42ec987c7b088bde65bf0afd4`, sourced from
  [ShamelesAbyss/EIDOLITH](https://github.com/ShamelesAbyss/EIDOLITH).

From the DEMIURGE checkout:

```sh
git clone https://github.com/ShamelesAbyss/EIDOLITH.git upstream
git -C upstream checkout --detach e35589df9d6f43b42ec987c7b088bde65bf0afd4
rustup toolchain install 1.100.1 --profile minimal
rustup target add --toolchain 1.100.1 aarch64-linux-android
export RUSTUP_TOOLCHAIN=1.100.1
export ANDROID_SDK_ROOT=/absolute/path/to/android-sdk
export JAVA_HOME=/absolute/path/to/openjdk-21
bash android/tools/build-arm64.sh
```

The optional environment variables `EIDOLITH_ROOT`, `ANDROID_NDK_ROOT`,
`ANDROID_BUILD_TOOLS`, and `DEMIURGE_ANDROID_JAR` can select unpacked tools
outside the default SDK. `DEMIURGE_ANDROID_OUT` chooses the output
directory. The output is `Demiurge-wildlife-arm64-unsigned.apk`. The Android
version name and code come from `build-arm64.sh` at the checked-out commit.
An Eclipse compiler jar (`DEMIURGE_ECJ_JAR`) is an optional
Java compiler substitute for a standalone JRE; standard builds use javac.

The script checks the engine commit and clean state, compiles the Rust
static library, and links that with the platform JNI bridge and original
EIDOLITH Direct Vulkan renderer. The renderer's checked-in SPIR-V headers
are the compiled forms of its upstream GLSL 450 shaders; the build uses
them directly at the pinned revision and does not compile shaders on the
phone. The build checks that both exact upstream shader modules are
embedded in the linked Android library before publishing its local output.
The APK ships curated Apotheosis terrain and sprite atlases plus the custom
adaptive launcher emblem. PROMETHEUS and ETHELIA sprites are baked offline. EIDOLITH's Apache 2.0 license and source
revision are recorded as APK `META-INF` entries.

Native code is built as one ARM64 library with 16 KiB ELF segment
alignment; its APK entry is stored uncompressed and zipaligned to 16 KiB.
The command prints the unsigned artifact path and SHA-256. The installed
binary requires approved signing and runtime verification as separate
release steps.
