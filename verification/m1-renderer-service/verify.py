#!/usr/bin/env python3
"""Static service/JNI packaging checks, not Android presentation evidence."""
import argparse
import re
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZipFile

p = argparse.ArgumentParser()
p.add_argument("apk")
p.add_argument("--aapt2", default="aapt2")
p.add_argument("--readelf", default="readelf")
a = p.parse_args()
def output(*argv):
    return subprocess.run(argv, check=True, text=True, capture_output=True).stdout

manifest = output(a.aapt2, "dump", "xmltree", a.apk, "--file", "AndroidManifest.xml")
matches = re.findall(r"(?m)^([ \t]+)E: service\b[^\n]*\n((?:(?!^[ \t]*E:)[^\n]*\n)*)", manifest)
attrs = [body for _, body in matches if '".LumenService"' in body]
assert len(attrs) == 1, "exactly one LumenService declaration required"
assert re.search(r'android:process\([^)]*\)=":lumen"', attrs[0]), attrs[0]
assert re.search(r'android:exported\([^)]*\)=(?:false|\(type 0x12\)0x0)\b', attrs[0]), attrs[0]
names = ("createWorld", "destroyWorld", "worldFrame", "worldSnapshot", "worldRestore", "createRenderer",
         "attachRenderer", "submitRenderer", "rendererProof", "rendererStatus")
with tempfile.TemporaryDirectory() as work, ZipFile(a.apk) as z:
    dst = Path(work) / "libdemiurge.so"
    dst.write_bytes(z.read("lib/arm64-v8a/libdemiurge.so"))
    symbols = output(a.readelf, "--wide", "--dyn-syms", str(dst))
    for name in names:
        assert "Java_com_shamelessabyss_demiurge_IsolatedNative_" + name in symbols, name
print("Private :lumen service manifest and isolated JNI exports verified; Binder and Vulkan presentation untested.")
