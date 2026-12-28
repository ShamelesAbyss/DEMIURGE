import tempfile
import unittest
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile
from unittest.mock import patch
import check


class PreflightTest(unittest.TestCase):
    def test_manifest(self):
        self.assertEqual(check.manifest("package: name='org.example' versionCode='22'"), ("org.example", 22))
        for code in ("", "0", "-3", "2.1"):
            with self.subTest(code=code), self.assertRaises(check.PreflightError):
                check.manifest(f"package: name='org.example' versionCode='{code}'")

    def test_signer(self):
        one = "Signer #1 certificate SHA-256 digest: " + "A" * 64
        self.assertEqual(check.signer(one), "a" * 64)
        for invalid in ("", one + "\nSigner #2 certificate SHA-256 digest: " + "b" * 64, one[:-1]):
            with self.assertRaises(check.PreflightError):
                check.signer(invalid)

    def test_compare(self):
        base = ("org.example", 22, "a" * 64)
        check.compare(base, ("org.example", 35, "a" * 64))
        for candidate in (("org.other", 35, base[2]), ("org.example", 22, base[2]),
                          ("org.example", 21, base[2]), ("org.example", 35, "b" * 64)):
            with self.subTest(candidate=candidate), self.assertRaises(check.PreflightError):
                check.compare(base, candidate)

    def test_signed_payload_is_bound_to_approved_build(self):
        with tempfile.TemporaryDirectory() as directory:
            original = Path(directory, "original.apk")
            signed = Path(directory, "signed.apk")
            members = {"classes.dex": b"compiled game", "META-INF/NOTICE-EIDOLITH.txt": b"pinned engine"}
            with ZipFile(original, "w") as archive:
                for name, data in members.items():
                    archive.writestr(name, data)
            digest = check.sha256(original)
            with ZipFile(signed, "w", compression=ZIP_DEFLATED) as archive:
                for name, data in reversed(list(members.items())):
                    archive.writestr(name, data)
                archive.writestr("META-INF/CERT.RSA", b"signature fixture")
            check.compare_approved_payload(original, signed, digest, check.sha256(signed))
            with self.assertRaisesRegex(check.PreflightError, "expected SHA-256"):
                check.compare_approved_payload(original, signed, "a" * 64, check.sha256(signed))
            for modified in ({"classes.dex": b"stale game", "META-INF/NOTICE-EIDOLITH.txt": b"pinned engine"},
                             {"classes.dex": b"compiled game"},
                             members | {"assets/unexpected.bin": b"extra"}):
                with self.subTest(modified=modified):
                    with ZipFile(signed, "w") as archive:
                        for name, data in modified.items():
                            archive.writestr(name, data)
                    with self.assertRaisesRegex(check.PreflightError, "payload differs"):
                        check.compare_approved_payload(original, signed, digest, check.sha256(signed))

    def test_duplicate_signature_entries_are_not_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            signed = Path(directory, "duplicate.apk")
            with ZipFile(signed, "w") as archive:
                archive.writestr("META-INF/CERT.SF", b"first")
                with self.assertWarns(UserWarning):
                    archive.writestr("META-INF/CERT.SF", b"second")
            with ZipFile(signed) as archive, self.assertRaisesRegex(check.PreflightError, "duplicate"):
                check.payload_table(archive, allow_signature_entries=True)

    @patch("check.subprocess.run")
    def test_failed_apksigner_exit(self, run):
        run.return_value.returncode = 1
        run.return_value.stderr = "DOES NOT VERIFY"
        with self.assertRaisesRegex(check.PreflightError, "DOES NOT VERIFY"):
            check.run(["apksigner", "verify", "unsigned.apk"])


if __name__ == "__main__":
    unittest.main()
