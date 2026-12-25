# Milestone 1 static APK gate

Run the offline Python 3 fixture suite from this directory:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest -v
```

Run against the actual unsigned ARM64 APK, with Android SDK `aapt2` and GNU or
LLVM `readelf`:

```sh
python3 inspect_apk.py /path/to/DEMIURGE-unsigned.apk \
  --aapt2 /path/to/aapt2 --readelf /path/to/readelf
```

The gate requires the EIDOLITH LUMEN method definitions retained in the ELF
symbol table, Vulkan dynamic imports, JNI exports, ARM64 ELF load alignment,
uncompressed 16 KiB ZIP placement, the intended launcher/ABI/Vulkan manifest,
and no bundled image/font/web assets or direct DEX canvas/WebView references.
M1 intentionally uses one packaged native library. A future change adding a
permitted native runtime library or actual procedural UI code may need an
explicit gate revision rather than silently relaxing it.

This is static evidence only. It does not install or charge for an Android
device, verify a signing identity, prove loaded code is the pinned upstream
revision, or establish that a device rendered a frame. The build itself must
check the exact engine revision. Runtime requires a real Vulkan surface with
reported active presentation and an independently observed quad that moves on
pan and scales under focal zoom. Test surface recreation with no fake fallback,
and report real-device vs emulator evidence separately.
