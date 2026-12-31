"""Exercise compiled-shader gate and stale/corrupt package negatives."""
import importlib.util
from pathlib import Path
import struct
import subprocess
import tempfile
import unittest
from zipfile import ZipFile, ZipInfo


def load_checker():
    script = Path(__file__).with_name("verify-engine-apk.py")
    spec = importlib.util.spec_from_file_location("engine_apk", script)
    checker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checker)
    return checker


checker = load_checker()
PIN = "6851ad796e3737eb67159230f6e91e65a071a9bf"
VERSION = "0.7.0"
ARCHIVE_PIN = "df648a1e032a4903f7773ceb5f142f5d1baca695"
ARCHIVE_VERSION = "0.4.0"
SOURCE = "Source: https://github.com/ShamelesAbyss/EIDOLITH\n"
BASE_NOTICE = (f"EIDOLITH PROMETHEUS v{VERSION}\nCommit: {PIN}\n" + SOURCE).encode()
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
        self.package(notice=BASE_NOTICE.replace(b"PROMETHEUS", b"LEVIATHAN"))
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, VERSION, PIN)
        self.package(notice=ARCHIVE_NOTICE.replace(b"LEVIATHAN", b"PROMETHEUS"))
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, ARCHIVE_VERSION, ARCHIVE_PIN)

    def test_unknown_or_crossed_version_and_pin_pairs_fail(self):
        self.package()
        for version, pin in ((VERSION, ARCHIVE_PIN), (ARCHIVE_VERSION, PIN), ("0.9.0", PIN)):
            with self.subTest(version=version, pin=pin):
                with self.assertRaisesRegex(ValueError, "unknown engine release version and pin pair"):
                    checker.verify(self.apk, self.root, version, pin)

    def test_ethelia_release_accepts_exact_pin_and_rejects_old_family_label(self):
        pin = "e35589df9d6f43b42ec987c7b088bde65bf0afd4"
        notice = BASE_NOTICE.replace(PIN.encode(), pin.encode()).replace(b"v0.7.0", b"v0.8.0")
        self.package(notice=notice)
        with self.assertRaisesRegex(ValueError, "notice do not match"):
            checker.verify(self.apk, self.root, "0.8.0", pin)
        self.package(notice=notice.replace(b"PROMETHEUS", b"ETHELIA"))
        checker.verify(self.apk, self.root, "0.8.0", pin)

    def test_wrong_native_architecture_fails(self):
        self.package(machine=b"\x3e\x00")
        with self.assertRaisesRegex(ValueError, "ARM64 ELF"):
            checker.verify(self.apk, self.root, VERSION, PIN)


class ZipMemberModes(unittest.TestCase):
    def test_reproducible_members_under_private_umask(self):
        helper = Path(__file__).with_name("add-apk-members.sh").resolve()
        members = {
            "classes.dex": 0o644,
            "lib/arm64-v8a/libdemiurge.so": 0o755,
            "META-INF/LICENSE-EIDOLITH.txt": 0o644,
            "META-INF/NOTICE-EIDOLITH.txt": 0o644,
            "META-INF/EIDOLITH-DOWNSTREAM.json": 0o644,
            "META-INF/EIDOLITH-FOREGROUND-PARTICLE.patch": 0o644,
        }
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            archives = []
            for label, mask in (("legacy", "022"), ("default", "022"), ("private", "077")):
                parent = root / label
                pkg = parent / "pkg"
                pkg.mkdir(parents=True, mode=0o700)
                unrelated = pkg / "private-scratch"
                unrelated.touch(mode=0o600)
                for name, mode in members.items():
                    p = pkg / name
                    p.parent.mkdir(parents=True, exist_ok=True)
                    p.write_bytes(name.encode())
                    p.chmod(mode & ~int(mask, 8))
                archive = parent / "base.apk"
                with ZipFile(archive, "w") as base:
                    base.writestr(ZipInfo("AndroidManifest.xml"), b"manifest")
                archive.chmod(0o644 & ~int(mask, 8))
                if label == "legacy":
                    subprocess.run(
                        ["bash", "-c",
                         'export LC_ALL=C TZ=UTC; touch -t 198001010000 -- "${@:2}"; '
                         'zip -q -X -0 "$1" "${@:2}"', "test", str(archive), *members],
                        cwd=pkg, check=True,
                    )
                else:
                    subprocess.run(
                        ["bash", "-c", 'umask "$1"; bash "$2" "$3" "$4"', "test",
                         mask, str(helper), str(pkg), str(archive)], check=True,
                    )
                self.assertEqual(pkg.stat().st_mode & 0o777, 0o700)
                self.assertEqual(unrelated.stat().st_mode & 0o777, 0o600)
                self.assertEqual(archive.stat().st_mode & 0o777, 0o644 & ~int(mask, 8))
                with ZipFile(archive) as apk:
                    self.assertEqual(apk.namelist(), ["AndroidManifest.xml", *members])
                    self.assertEqual(apk.read("AndroidManifest.xml"), b"manifest")
                    for name, mode in members.items():
                        info = apk.getinfo(name)
                        self.assertEqual((info.external_attr >> 16) & 0o777, mode)
                        self.assertEqual(info.date_time, (1980, 1, 1, 0, 0, 0))
                        self.assertEqual(apk.read(name), name.encode())
                archives.append(archive.read_bytes())
            self.assertEqual(archives[0], archives[1])
            self.assertEqual(archives[1], archives[2])


if __name__ == "__main__":
    unittest.main()
