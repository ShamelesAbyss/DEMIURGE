import unittest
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

    @patch("check.subprocess.run")
    def test_failed_apksigner_exit(self, run):
        run.return_value.returncode = 1
        run.return_value.stderr = "DOES NOT VERIFY"
        with self.assertRaisesRegex(check.PreflightError, "DOES NOT VERIFY"):
            check.run(["apksigner", "verify", "unsigned.apk"])


if __name__ == "__main__":
    unittest.main()
