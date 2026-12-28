#!/usr/bin/env python3
"""Verify that APK painterly assets match the release's provenance ledger."""

import hashlib
import json
import struct
import sys
from pathlib import Path
from zipfile import ZipFile

PNG_HEADER = b"\x89PNG\r\n\x1a\n"
ATLASES = {
    "assets/runtime/aesthera_painterly_2048.png": (2048, 2048),
    "assets/runtime/terrain_painterly_448.png": (448, 420),
}
REQUIRED = {*ATLASES, "assets/runtime/aesthera_painterly_manifest.json",
            "assets/art/demiurge_key_art_banner.jpg"}


def verify(apk, source_ledger):
    with ZipFile(apk) as archive:
        names = archive.namelist()
        if len(set(names)) != len(names):
            raise ValueError("duplicate APK entries")
        if archive.read("assets/manifest.json") != source_ledger:
            raise ValueError("APK asset ledger differs from the pinned source")
        ledger = json.loads(source_ledger)
        rows = ledger["runtime_gpu_atlases"] + ledger["generated_source_art"]
        entries = {entry["path"]: entry for entry in rows}
        if len(rows) != len(entries):
            raise ValueError("duplicate asset provenance entries")
        atlas_bytes = 0
        for name in sorted(REQUIRED):
            asset = archive.read(name)
            entry = entries[name]
            if len(asset) != entry["bytes"] or hashlib.sha256(asset).hexdigest() != entry["sha256"]:
                raise ValueError(f"asset digest or size mismatch: {name}")
            if name in ATLASES:
                if (len(asset) < 29 or asset[:16] != PNG_HEADER + b"\x00\x00\x00\x0dIHDR"
                        or struct.unpack(">II", asset[16:24]) != ATLASES[name]):
                    raise ValueError(f"wrong PNG atlas dimensions: {name}")
                atlas_bytes += len(asset)
        return atlas_bytes


if __name__ == "__main__":
    try:
        verified = verify(Path(sys.argv[1]), Path(sys.argv[2]).read_bytes())
    except (OSError, ValueError, KeyError, IndexError) as exc:
        sys.exit(f"painterly APK verification failed: {exc}")
    print(f"Painterly APK ledger: two attested PNG atlases ({verified:,} bytes), manifest and banner")
