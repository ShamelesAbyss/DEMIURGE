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


def verify(apk, lumen, version, pin):
    if not re.fullmatch(r"[0-9a-f]{40}", pin) or not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("expected a full commit pin and numeric release version")
    notice = (
        f"EIDOLITH LEVIATHAN v{version}\nCommit: {pin}\n"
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
