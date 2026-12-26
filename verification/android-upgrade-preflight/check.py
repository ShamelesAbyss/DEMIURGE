#!/usr/bin/env python3
"""Offline static preflight for two exact single-signer APKs."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys

class PreflightError(ValueError):
    pass


def manifest(stdout):
    lines = [line for line in stdout.splitlines() if line.startswith("package: ")]
    if len(lines) != 1:
        raise PreflightError("expected exactly one aapt2 package record")
    fields = dict(re.findall(r"(\w+)='([^']*)'", lines[0]))
    name, code = fields.get("name"), fields.get("versionCode", "")
    if not name or not re.fullmatch(r"[1-9][0-9]*", code):
        raise PreflightError("missing application ID or positive versionCode")
    return name, int(code)


def signer(stdout):
    identities = re.findall(
        r"^Signer #\d+ certificate SHA-256 digest: ([0-9a-fA-F]{64})\s*$",
        stdout, re.MULTILINE,
    )
    if len(identities) != 1 or not re.search(r"^Signer #1 certificate SHA-256 digest:", stdout, re.MULTILINE):
        raise PreflightError("expected exactly one current signer certificate")
    return identities[0].lower()


def compare(base, candidate):
    if base[0] != candidate[0]:
        raise PreflightError("application ID changed")
    if candidate[1] <= base[1]:
        raise PreflightError("candidate versionCode must be strictly higher")
    if base[2] != candidate[2]:
        raise PreflightError("current signer certificate changed; rotation unsupported")


def run(tool_args):
    proc = subprocess.run(tool_args, text=True, capture_output=True, check=False)
    if proc.returncode:
        detail = (proc.stderr or proc.stdout).strip().splitlines()
        raise PreflightError(f"{Path(tool_args[0]).name} rejected APK: "
                             f"{detail[-1] if detail else proc.returncode}")
    return proc.stdout


def inspect(path, aapt2, apksigner):
    path = str(Path(path).resolve(strict=True))
    with open(path, "rb") as f:
        before = hashlib.file_digest(f, "sha256").hexdigest()
    name, code = manifest(run([aapt2, "dump", "badging", path]))
    fingerprint = signer(run([apksigner, "verify", "--print-certs", path]))
    with open(path, "rb") as f:
        after = hashlib.file_digest(f, "sha256").hexdigest()
    if before != after:
        raise PreflightError("APK changed during inspection")
    return (name, code, fingerprint), after


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--aapt2", default="aapt2")
    parser.add_argument("--apksigner", default="apksigner")
    parser.add_argument("baseline_apk")
    parser.add_argument("candidate_apk")
    args = parser.parse_args(argv)
    try:
        base, base_digest = inspect(args.baseline_apk, args.aapt2, args.apksigner)
        new, new_digest = inspect(args.candidate_apk, args.aapt2, args.apksigner)
        compare(base, new)
    except (OSError, PreflightError) as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print(f"STATIC PASS: {base[0]} versionCode {base[1]} → {new[1]}")
    print(f"Baseline APK SHA-256: {base_digest}")
    print(f"Candidate APK SHA-256: {new_digest}")
    print("Not an install, data migration, or device test.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
