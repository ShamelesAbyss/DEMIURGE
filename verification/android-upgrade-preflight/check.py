#!/usr/bin/env python3
"""Offline static preflight for two exact single-signer APKs."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import sys
from zipfile import BadZipFile, ZipFile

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


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


# These are the only entries produced by apksigner's optional JAR signature.
# Do not ignore the rest of META-INF: it contains the engine pin and provenance.
JAR_SIGNATURE = re.compile(r"META-INF/(?:MANIFEST\.MF|[A-Z0-9_-]{1,8}\.(?:SF|RSA|DSA|EC))", re.I)


def payload_table(archive, allow_signature_entries):
    table = {}
    for entry in archive.infolist():
        if entry.filename in table:
            raise PreflightError(f"duplicate APK member: {entry.filename}")
        if JAR_SIGNATURE.fullmatch(entry.filename):
            if not allow_signature_entries:
                raise PreflightError("approved APK has JAR signature entries")
            table[entry.filename] = None
        else:
            with archive.open(entry) as f:
                table[entry.filename] = (entry.file_size, hashlib.file_digest(f, "sha256").hexdigest())
    return {name: data for name, data in table.items() if data is not None}


def compare_approved_payload(approved, candidate, expected_approved_sha256, signed_digest):
    if not re.fullmatch(r"[0-9a-fA-F]{64}", expected_approved_sha256):
        raise PreflightError("approved unsigned SHA-256 must be 64 hex characters")
    expected = expected_approved_sha256.lower()
    if sha256(approved) != expected:
        raise PreflightError("approved unsigned APK does not have the expected SHA-256")
    if expected == signed_digest:
        raise PreflightError("approved unsigned APK is identical to the signed candidate")
    with ZipFile(approved) as source, ZipFile(candidate) as signed:
        if source.start_dir >= 16:
            with open(approved, "rb") as f:
                f.seek(source.start_dir - 16)
                if f.read(16) == b"APK Sig Block 42":
                    raise PreflightError("approved APK already has an APK signing block")
        before = payload_table(source, allow_signature_entries=False)
        after = payload_table(signed, allow_signature_entries=True)
    for name in sorted(before.keys() | after.keys()):
        if before.get(name) != after.get(name):
            raise PreflightError(f"signed APK payload differs from approved build: {name}")
    if sha256(approved) != expected or sha256(candidate) != signed_digest:
        raise PreflightError("APK changed during payload inspection")


def inspect(path, aapt2, apksigner):
    path = str(Path(path).resolve(strict=True))
    before = sha256(path)
    name, code = manifest(run([aapt2, "dump", "badging", path]))
    fingerprint = signer(run([apksigner, "verify", "--print-certs", path]))
    after = sha256(path)
    if before != after:
        raise PreflightError("APK changed during inspection")
    return (name, code, fingerprint), after


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--aapt2", default="aapt2")
    parser.add_argument("--apksigner", default="apksigner")
    parser.add_argument("--approved-unsigned", type=Path)
    parser.add_argument("--approved-unsigned-sha256")
    parser.add_argument("baseline_apk")
    parser.add_argument("candidate_apk")
    args = parser.parse_args(argv)
    if bool(args.approved_unsigned) != bool(args.approved_unsigned_sha256):
        parser.error("--approved-unsigned and --approved-unsigned-sha256 must be provided together")
    try:
        base, base_digest = inspect(args.baseline_apk, args.aapt2, args.apksigner)
        new, new_digest = inspect(args.candidate_apk, args.aapt2, args.apksigner)
        compare(base, new)
        if args.approved_unsigned:
            compare_approved_payload(args.approved_unsigned, args.candidate_apk,
                                     args.approved_unsigned_sha256, new_digest)
    except (BadZipFile, OSError, PreflightError) as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        return 1
    print(f"STATIC PASS: {base[0]} versionCode {base[1]} → {new[1]}")
    print(f"Baseline APK SHA-256: {base_digest}")
    print(f"Candidate APK SHA-256: {new_digest}")
    if args.approved_unsigned:
        print(f"Approved unsigned APK SHA-256: {args.approved_unsigned_sha256.lower()}")
        print("Signed APK matches the approved build's package members.")
    print("Not an install, data migration, or device test.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
