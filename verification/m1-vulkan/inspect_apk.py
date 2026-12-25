#!/usr/bin/env python3
"""Static qualification gate; never asserts Vulkan presentation or device behavior."""
import argparse
import json
from pathlib import Path
import re
import struct
import subprocess
import tempfile
import zipfile

ALIGNMENT = 16384
MAX_NATIVE_BYTES = 128 * 1024 * 1024
MAX_DEX_BYTES = 32 * 1024 * 1024
PACKAGE = "com.shamelessabyss.demiurge"
ACTIVITY = PACKAGE + ".DemiurgeActivity"
LIB = "lib/arm64-v8a/libdemiurge.so"
RENDER_SYMBOLS = frozenset(
    ("vkCreateSwapchainKHR", "vkAcquireNextImageKHR", "vkCmdDraw", "vkQueueSubmit", "vkQueuePresentKHR")
)
EIDOLITH_METHODS = ("attachSurface", "renderFrame", "proofSnapshot")
JNI_SYMBOLS = frozenset(
    f"Java_com_shamelessabyss_demiurge_DemiurgeActivity_{name}"
    for name in ("attach", "draw", "proof")
)
FORBIDDEN_ASSET = re.compile(
    r"\.(?:png|bmp|jpe?g|gif|webp|avif|ico|tiff?|dds|ktx2?|astc|tga|ttc|ttf|otf|woff2?|fnt|"
    r"svg|glb|gltf|obj|fbx|html?|wasm)$", re.IGNORECASE
)
FORBIDDEN_DEX = (
    b"Landroid/graphics/Canvas;", b"Landroid/webkit/WebView;",
    b"Landroid/graphics/BitmapFactory;", b"Landroid/opengl/GLSurfaceView;",
)


class AuditError(ValueError):
    """A failed artifact assertion."""


def require(ok, message):
    if not ok:
        raise AuditError(message)


def unpack(fmt, data, offset):
    require(offset >= 0 and len(data) - offset >= struct.calcsize(fmt), "truncated ELF")
    return struct.unpack_from(fmt, data, offset)


def inspect_elf(data):
    require(data[:7] == b"\x7fELF\x02\x01\x01",
            "native library is not little-endian ELF64")
    elf_type, machine, version = unpack("<HHI", data, 16)
    require((elf_type, machine, version) == (3, 183, 1), "library is not AArch64 ELF ET_DYN")
    phoff, = unpack("<Q", data, 32)
    ehsize, phentsize, phnum = unpack("<HHH", data, 52)
    require(ehsize == 64 and phoff >= ehsize and phentsize == 56 and 0 < phnum <= 1024,
            "invalid ELF program header metadata")
    loads = []
    seen_exec = False
    for i in range(phnum):
        typ, flags, offset, addr, _, filesz, memsz, alignment = unpack(
            "<IIQQQQQQ", data, phoff + i * phentsize)
        if typ != 1:  # PT_LOAD
            continue
        require(alignment >= ALIGNMENT and alignment & (alignment - 1) == 0,
                f"PT_LOAD {i} has unsupported p_align={alignment}; require 16 KiB or larger")
        require((addr - offset) % alignment == 0, f"misaligned PT_LOAD {i} offsets")
        require(0 <= filesz <= memsz and offset + filesz <= len(data), f"invalid PT_LOAD {i} bounds")
        loads.append(alignment)
        seen_exec |= bool(flags & 1)
    require(bool(loads) and seen_exec, "missing executable PT_LOAD")
    return loads


def library_zip_offset(entry, apk):
    require(entry.compress_type == zipfile.ZIP_STORED, "native library must be uncompressed")
    require(0 < entry.file_size <= MAX_NATIVE_BYTES, "native library has unsupported size")
    with apk.open("rb") as f:
        f.seek(entry.header_offset)
        fields = f.read(30)
    require(len(fields) == 30 and fields[:4] == b"PK\x03\x04", "invalid native local header")
    flags, compression = struct.unpack_from("<HH", fields, 6)
    require(flags & 1 == 0 and compression == 0, "invalid encrypted/compressed local header")
    name_len, extra_len = struct.unpack_from("<HH", fields, 26)
    offset = entry.header_offset + 30 + name_len + extra_len
    require(offset % ALIGNMENT == 0, f"native ZIP data offset {offset} is not 16 KiB aligned")
    return offset


def run(*args):
    try:
        return subprocess.run(args, check=True, capture_output=True, text=True, timeout=30).stdout
    except (OSError, subprocess.SubprocessError) as exc:
        err = getattr(exc, "stderr", "") or ""
        raise AuditError(f"{args[0]} failed: {err.strip() or str(exc)}") from exc


def inspect_symbol_table(text, needed):
    require(re.search(r"\(NEEDED\).*\[libvulkan\.so\]", needed) is not None,
            "ELF does not list libvulkan.so as a runtime dependency")
    imports = set()
    exports = set()
    for line in text.splitlines():
        r = re.match(r"\s*\d+:\s+\S+\s+\d+\s+\S+\s+\S+\s+\S+\s+(\S+)\s+(\S+)", line)
        if r:
            index, name = r.groups()
            (imports if index == "UND" else exports).add(name.split("@", 1)[0])
    require(RENDER_SYMBOLS <= imports, "missing Vulkan imports: " + ", ".join(sorted(RENDER_SYMBOLS - imports)))
    require(JNI_SYMBOLS <= exports, "missing native bridge exports: " + ", ".join(sorted(JNI_SYMBOLS - exports)))
    return {"vulkan_imports": sorted(RENDER_SYMBOLS), "jni_exports": sorted(JNI_SYMBOLS)}


def inspect_eidolith_symbols(text):
    defined = set()
    for line in text.splitlines():
        row = re.match(r"\s*\d+:\s+\S+\s+\d+\s+FUNC\s+\S+\s+\S+\s+(\d+)\s+"
                       r"eidolith::lumen::DirectVulkanRenderer::(\w+)\(", line)
        if row:
            defined.add(row.group(2))
    require(set(EIDOLITH_METHODS) <= defined,
            "missing defined EIDOLITH LUMEN methods (retain .symtab in candidate): "
            + ", ".join(sorted(set(EIDOLITH_METHODS) - defined)))
    return sorted(EIDOLITH_METHODS)


def inspect_manifest(badging, xmltree):
    require(re.search(rf"^package: name='{re.escape(PACKAGE)}' ", badging, re.MULTILINE) is not None,
            "wrong manifest package")
    require(re.search(rf"^launchable-activity: name='{re.escape(ACTIVITY)}'(?: |$)", badging, re.MULTILINE) is not None,
            "wrong or absent launchable Activity")
    sdk = re.search(r"^(?:minSdkVersion|sdkVersion):'(\d+)'", badging, re.MULTILINE)
    require(sdk is not None and int(sdk.group(1)) >= 26, "missing or unsupported min SDK")
    require(re.search(r"^native-code: 'arm64-v8a'\s*$", badging, re.MULTILINE) is not None,
            "aapt2 did not report ARM64-only native code")
    require(re.search(r"android:extractNativeLibs(?:\(0x[\da-fA-F]+\))?=(?:\(type 0x12\)0x0\b|false\b)",
                      xmltree) is not None, "manifest does not explicitly disable native library extraction")
    require(re.search(r"^\s*uses-feature: name='android\.hardware\.vulkan\.(?:level|version)'", badging, re.MULTILINE) is not None,
            "manifest does not require Vulkan hardware")
    return int(sdk.group(1))


def inspect_archive(apk):
    with zipfile.ZipFile(apk) as zf:
        entries = zf.infolist()
        names = {entry.filename for entry in entries}
        require(len(names) == len(entries), "duplicate ZIP entries")
        require(all(not n.startswith("/") and "\\" not in n and ".." not in n.split("/")
                    for n in names), "invalid ZIP paths")
        require({"AndroidManifest.xml", "classes.dex", LIB} <= names, "missing manifest, DEX or native library")
        files = [n for n in names if not n.endswith("/")]
        require({n for n in files if n.startswith("lib/")} == {LIB},
                "archive must contain exactly one native library, libdemiurge.so, ARM64 only")
        require(not any(FORBIDDEN_ASSET.search(n) for n in files), "prepackaged visual/font/web asset found")
        require(not any(n.startswith("assets/") for n in files), "M1 is not expected to contain any asset files")
        for n in files:
            if not re.fullmatch(r"classes(?:\d+)?\.dex", n):
                continue
            require(0 < zf.getinfo(n).file_size <= MAX_DEX_BYTES, "DEX has unsupported size")
            dex = zf.read(n)
            require(dex.startswith(b"dex\n"), "invalid DEX header")
            for token in FORBIDDEN_DEX:
                require(token not in dex, "unexpected DEX reference: " + token.decode())
        entry = zf.getinfo(LIB)
        offset = library_zip_offset(entry, apk)
        elf = zf.read(entry)
        loads = inspect_elf(elf)
        return offset, elf, loads


def inspect_apk(apk, aapt2, readelf):
    offset, elf, loads = inspect_archive(apk)
    min_sdk = inspect_manifest(run(aapt2, "dump", "badging", str(apk)),
                               run(aapt2, "dump", "xmltree", str(apk), "--file", "AndroidManifest.xml"))
    with tempfile.TemporaryDirectory() as tmp:
        native = Path(tmp) / "libdemiurge.so"
        native.write_bytes(elf)
        dynamic = run(readelf, "--dynamic", "--wide", str(native))
        symbols = run(readelf, "--dyn-syms", "--wide", str(native))
        symbol_proof = inspect_symbol_table(symbols, dynamic)
        full_symbols = run(readelf, "--syms", "--demangle", "--wide", str(native))
        symbol_proof["defined_eidolith_lumen_methods"] = inspect_eidolith_symbols(full_symbols)
    return {
        "status": "STATIC_PASS", "package": PACKAGE, "activity": ACTIVITY, "min_sdk": min_sdk,
        "abi": "arm64-v8a", "zip_data_offset": offset, "elf_load_alignments": loads,
        "presentation": "UNTESTED", "signing": "NOT_INSPECTED", **symbol_proof,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("apk", type=Path)
    parser.add_argument("--aapt2", default="aapt2")
    parser.add_argument("--readelf", default="readelf")
    args = parser.parse_args()
    try:
        print(json.dumps(inspect_apk(args.apk, args.aapt2, args.readelf), sort_keys=True))
    except (AuditError, OSError, zipfile.BadZipFile) as exc:
        print(json.dumps({"status": "STATIC_FAIL", "error": str(exc)}))
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
