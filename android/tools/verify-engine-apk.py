#!/usr/bin/env python3
"""Confirm the version notice and exact pinned shader payload reached the APK."""
import argparse
import re
import struct
from pathlib import Path
from zipfile import BadZipFile, ZipFile


def load_spirv(header, variable):
    pattern = rf"\b{variable}\s*\[\]\s*=\s*\{{(.*?)\}}\s*;"
    match = re.search(pattern, header.read_text(encoding="utf-8"), re.DOTALL)
    if not match:
        raise ValueError(f"missing shader array in {header.name}")
    tokens = [token.strip() for token in match[1].split(",") if token.strip()]
    if not tokens or any(not re.fullmatch(r"0x[0-9A-Fa-f]{1,8}(?:[uU])?", t) for t in tokens):
        raise ValueError(f"invalid SPIR-V word in {header.name}")
    words = [int(t.rstrip("uU"), 16) for t in tokens]
    if len(words) <= 5 or words[0] != 0x07230203:
        raise ValueError(f"invalid SPIR-V header in {header.name}")
    return struct.pack(f"<{len(words)}I", *words)


# An archived package must explicitly select that version and exact pin.
# Matching shared SPIR-V alone cannot identify a release family.
KNOWN_RELEASES = {
    ("0.8.0", "e35589df9d6f43b42ec987c7b088bde65bf0afd4"): "ETHELIA",
    ("0.4.0", "df648a1e032a4903f7773ceb5f142f5d1baca695"): "LEVIATHAN",
    ("0.5.0", "8be5e885e94770352b965be508c9e097e6425de0"): "NOOSPHERE",
    ("0.7.0", "6851ad796e3737eb67159230f6e91e65a071a9bf"): "PROMETHEUS",
    ("0.6.0", "2fd856309ec4ab59da8cbd4d62896404790d1c62"): "AION",
}


def verify(apk, lumen, version, pin):
    release_name = KNOWN_RELEASES.get((version, pin))
    if release_name is None:
        raise ValueError("unknown engine release version and pin pair")
    notice = (
        f"EIDOLITH {release_name} v{version}\nCommit: {pin}\n"
        "Source: https://github.com/ShamelesAbyss/EIDOLITH\n"
    ).encode("ascii")
    with ZipFile(apk) as archive:
        if archive.read("META-INF/NOTICE-EIDOLITH.txt") != notice:
            raise ValueError("engine release and pin in the APK notice do not match the build")
        native = archive.read("lib/arm64-v8a/libdemiurge.so")
    if native[:7] != b"\x7fELF\x02\x01\x01" or native[18:20] != b"\xb7\x00":
        raise ValueError("shader verification requires the packaged ARM64 ELF")
    for stage, title in [("vert", "Vert"), ("frag", "Frag")]:
        shader = load_spirv(lumen / f"lumen_quad_{stage}_spv.hpp", f"kLumenQuad{title}Spv")
        if shader not in native:
            raise ValueError(f"packaged native library lacks the exact pinned {stage} shader bytes")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("apk", type=Path)
    cli.add_argument("lumen", type=Path)
    cli.add_argument("version")
    cli.add_argument("pin")
    args = cli.parse_args()
    try:
        verify(args.apk, args.lumen, args.version, args.pin)
    except (BadZipFile, KeyError, OSError, ValueError) as error:
        cli.exit(1, f"verify-engine-apk: {error}\n")
    print(f"Embedded EIDOLITH v{args.version} vertex and fragment SPIR-V verified: {args.pin}")


if __name__ == "__main__":
    main()
