"""Exercise compiled-shader gate and stale/corrupt package negatives."""
import importlib.util
from pathlib import Path
import struct
import tempfile
import unittest
from zipfile import ZipFile


def load_checker():
    script = Path(__file__).with_name("verify-engine-apk.py")
    spec = importlib.util.spec_from_file_location("engine_apk", script)
    checker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checker)
    return checker


checker = load_checker()
PIN = "8be5e885e94770352b965be508c9e097e6425de0"
VERSION = "0.5.0"
ARCHIVE_PIN = "df648a1e032a4903f7773ceb5f142f5d1baca695"
ARCHIVE_VERSION = "0.4.0"
SOURCE = "Source: https://github.com/ShamelesAbyss/EIDOLITH\n"
BASE_NOTICE = (f"EIDOLITH NOOSPHERE v{VERSION}\nCommit: {PIN}\n" + SOURCE).encode()
ARCHIVE_NOTICE = (f"EIDOLITH LEVIATHAN v{ARCHIVE_VERSION}\nCommit: {ARCHIVE_PIN}\n" + SOURCE).encode()


class ShaderGate(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)
        self.root = Path(self.work.name)
        self.apk = self.root / "fixture.apk"
        self.modules = []
        for stage, title in [("vert", "Vert"), ("frag", "Frag")]:
            words = [0x07230203, 0x00010300, 0, 2, 0,
                     0xAAAAAB if stage == "vert" else 0xBBBBBA, 0x12345678]
            (self.root / f"lumen_quad_{stage}_spv.hpp").write_text(
                f"uint32_t kLumenQuad{title}Spv[] = {{"
                + ", ".join(f"0x{w:08x}u" for w in words) + ",};\n")
            self.modules.append(struct.pack("<7I", *words))

    def package(self, notice=BASE_NOTICE, missing_fragment=False, machine=b"\xb7\x00"):
        native = b"\x7fELF\x02\x01\x01" + bytes(11) + machine
        native += self.modules[0] + b"padding"
        native += self.modules[1] if not missing_fragment else self.modules[1][:-1] + b"\x00"
        with ZipFile(self.apk, "w") as zf:
            zf.writestr("lib/arm64-v8a/libdemiurge.so", native)
            zf.writestr("META-INF/NOTICE-EIDOLITH.txt", notice)

    def test_exact_notice_and_embedded_stages(self):
        self.package()
        checker.verify(self.apk, self.root, VERSION, PIN)

    def test_notice_alone_is_not_enough(self):
        self.package(missing_fragment=True)
        with self.assertRaisesRegex(ValueError, "exact pinned frag"):
            checker.verify(self.apk, self.root, VERSION, PIN)

    def test_old_pin_fails_with_exact_spirv(self):
        self.package(notice=BASE_NOTICE.replace(PIN.encode(), b"b" * 40))
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, VERSION, PIN)

    def test_legacy_notice_requires_explicit_archived_arguments(self):
        self.package(notice=ARCHIVE_NOTICE)
        checker.verify(self.apk, self.root, ARCHIVE_VERSION, ARCHIVE_PIN)
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, VERSION, PIN)

    def test_wrong_release_family_fails_even_with_correct_version_and_pin(self):
        self.package(notice=BASE_NOTICE.replace(b"NOOSPHERE", b"LEVIATHAN"))
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, VERSION, PIN)
        self.package(notice=ARCHIVE_NOTICE.replace(b"LEVIATHAN", b"NOOSPHERE"))
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, ARCHIVE_VERSION, ARCHIVE_PIN)

    def test_unknown_or_crossed_version_and_pin_pairs_fail(self):
        self.package()
        for version, pin in ((VERSION, ARCHIVE_PIN), (ARCHIVE_VERSION, PIN), ("0.9.0", PIN)):
            with self.subTest(version=version, pin=pin):
                with self.assertRaisesRegex(ValueError, "unknown engine release version and pin pair"):
                    checker.verify(self.apk, self.root, version, pin)

    def test_wrong_native_architecture_fails(self):
        self.package(machine=b"\x3e\x00")
        with self.assertRaisesRegex(ValueError, "ARM64 ELF"):
            checker.verify(self.apk, self.root, VERSION, PIN)


if __name__ == "__main__":
    unittest.main()
