import struct
import tempfile
import unittest
import warnings
import zipfile
from pathlib import Path

from inspect_apk import (
    ACTIVITY, ALIGNMENT, EIDOLITH_METHODS, JNI_SYMBOLS, LIB, PACKAGE, RENDER_SYMBOLS, AuditError,
    inspect_archive, inspect_eidolith_symbols, inspect_elf, inspect_manifest, inspect_symbol_table,
)


def fake_elf(machine=183, alignment=ALIGNMENT):
    data = bytearray(128)
    data[:7] = b"\x7fELF\x02\x01\x01"
    struct.pack_into("<HHIQQQIHHHHHH", data, 16, 3, machine, 1, 0, 64, 0, 0, 64, 56, 1, 0, 0, 0)
    struct.pack_into("<IIQQQQQQ", data, 64, 1, 5, 0, 0, 0, len(data), len(data), alignment)
    return bytes(data)


def fake_apk(path, *, alignment=ALIGNMENT, elf=None, dex=b"dex\n039", extra_name=None, compressed=False):
    with zipfile.ZipFile(path, "w") as f:
        entry = zipfile.ZipInfo(LIB)
        padding = (-(30 + len(LIB))) % alignment
        if padding:
            if padding < 4:
                padding += alignment
            entry.extra = struct.pack("<HH", 0xD935, padding - 4) + b"\0" * (padding - 4)
        entry.compress_type = zipfile.ZIP_DEFLATED if compressed else zipfile.ZIP_STORED
        f.writestr(entry, elf or fake_elf())
        f.writestr("classes.dex", dex)
        f.writestr("AndroidManifest.xml", b"binary XML dummy")
        if extra_name:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                f.writestr(extra_name, b"extra")


def manifest_fixture():
    return (
        f"package: name='{PACKAGE}' versionCode='1'\nminSdkVersion:'26'\n"
        f"launchable-activity: name='{ACTIVITY}'  label=''\n"
        "native-code: 'arm64-v8a'\n  uses-feature: name='android.hardware.vulkan.level'\n",
        "A: android:extractNativeLibs(0x010104ea)=(type 0x12)0x0",
    )


class ArtifactAuditTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.apk = Path(self.temp.name) / "any.apk"

    def rejects_zip(self, regex, **kwargs):
        fake_apk(self.apk, **kwargs)
        with self.assertRaisesRegex(AuditError, regex):
            inspect_archive(self.apk)

    def test_aligned_archive(self):
        fake_apk(self.apk)
        offset, elf, loads = inspect_archive(self.apk)
        self.assertEqual((offset, elf, loads), (ALIGNMENT, fake_elf(), [ALIGNMENT]))

    def test_reject_wrong_arch(self):
        self.rejects_zip("AArch64", elf=fake_elf(machine=62))

    def test_reject_4k_elf(self):
        self.rejects_zip("p_align=4096", elf=fake_elf(alignment=4096))

    def test_reject_4k_zip(self):
        self.rejects_zip("ZIP data offset", alignment=4096)

    def test_reject_compression(self):
        self.rejects_zip("uncompressed", compressed=True)

    def test_reject_invalid_program_table(self):
        with self.assertRaisesRegex(AuditError, "truncated"):
            inspect_elf(fake_elf()[:64])

    def test_reject_images_fonts_other_libraries(self):
        for entry, error in (("res/icon.PNG", "asset"), ("res/a.ttf", "asset"),
                             ("assets/binary", "asset"), ("lib/x86/libdemiurge.so", "one native")):
            with self.subTest(entry): self.rejects_zip(error, extra_name=entry)

    def test_reject_duplicate(self):
        self.rejects_zip("duplicate", extra_name=LIB)

    def test_reject_canvas_webview(self):
        for name in (b"graphics/Canvas", b"webkit/WebView"):
            with self.subTest(name): self.rejects_zip("DEX reference", dex=b"dex\nxxLandroid/"+name+b";")

    def test_manifest_scope(self):
        b,x = manifest_fixture()
        self.assertEqual(inspect_manifest(b,x), 26)
        with self.assertRaisesRegex(AuditError, "package"):
            inspect_manifest(b.replace(PACKAGE,"other.app"),x)
        with self.assertRaisesRegex(AuditError, "extraction"):
            inspect_manifest(b,x.replace("0x0","0xffffffff",1).replace(")0x0",")0xffffffff"))
        with self.assertRaisesRegex(AuditError, "Vulkan hardware"):
            inspect_manifest(b.replace("android.hardware.vulkan.level","android.hardware.touchscreen"),x)

    def test_defined_eidolith_method_provenance(self):
        methods = "\n".join(" 123: 1234 0 FUNC GLOBAL HIDDEN 9 eidolith::lumen::DirectVulkanRenderer::"
                            + method + "(int)" for method in EIDOLITH_METHODS)
        self.assertEqual(inspect_eidolith_symbols(methods), sorted(EIDOLITH_METHODS))
        with self.assertRaisesRegex(AuditError, "missing defined EIDOLITH"):
            inspect_eidolith_symbols(methods.replace(" HIDDEN 9 ", " HIDDEN UND "))
        with self.assertRaisesRegex(AuditError, "proofSnapshot"):
            inspect_eidolith_symbols(methods.replace("proofSnapshot", "other"))

    def test_native_provenance(self):
        symbols = "\n".join(" 123: 0000 0 FUNC GLOBAL DEFAULT UND "+s+"@LIBVULKAN"
                            for s in RENDER_SYMBOLS)
        symbols += "\n" + "\n".join(" 124: 1234 0 FUNC GLOBAL DEFAULT 9 "+s for s in JNI_SYMBOLS)
        dynamic = " 0x0001 (NEEDED) Shared library: [libvulkan.so]"
        self.assertTrue(inspect_symbol_table(symbols,dynamic)["vulkan_imports"])
        with self.assertRaisesRegex(AuditError, "imports"):
            inspect_symbol_table(symbols.replace("vkQueuePresentKHR","unrelated"),dynamic)
        with self.assertRaisesRegex(AuditError, "runtime dependency"):
            inspect_symbol_table(symbols,"")
        with self.assertRaisesRegex(AuditError, "bridge exports"):
            inspect_symbol_table(symbols.replace(next(iter(JNI_SYMBOLS)),"unrelated"),dynamic)


if __name__ == "__main__":
    unittest.main()
