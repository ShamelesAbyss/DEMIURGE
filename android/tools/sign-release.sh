#!/usr/bin/env bash
# Stage and verify an already-built APK with the owner's approved signing identity.
# Never print credentials, create a keystore, modify the input APK, or upload files.
set +x
set -euo pipefail
umask 077
export LC_ALL=C

fail() { printf 'sign-release: %s\n' "$*" >&2; exit 1; }
[[ $# -eq 4 ]] || fail "usage: $0 ALIGNED_UNSIGNED.apk NEW_SIGNED.apk EXPECTED_PACKAGE EXPECTED_VERSION_CODE"
unsigned=$1
output=$2
package=$3
version=$4

[[ -f "$unsigned" && ! -L "$unsigned" ]] || fail 'unsigned input must be a regular, non-symlink file'
[[ ! -e "$output" && ! -L "$output" ]] || fail 'output exists'
[[ "$package" =~ ^[a-zA-Z][a-zA-Z0-9_]*(\.[a-zA-Z][a-zA-Z0-9_]*)+$ ]] || fail 'invalid expected package'
[[ "$version" =~ ^[1-9][0-9]{0,9}$ ]] && (( version <= 2100000000 )) || fail 'invalid expected version code'
[[ -n "${DEMIURGE_KEYSTORE:-}" && -f "$DEMIURGE_KEYSTORE" ]] || fail 'set DEMIURGE_KEYSTORE to the durable owner keystore'
[[ -n "${DEMIURGE_KEY_ALIAS:-}" ]] || fail 'set DEMIURGE_KEY_ALIAS'
[[ -v DEMIURGE_STORE_PASSWORD && -v DEMIURGE_KEY_PASSWORD ]] || fail 'provide both passwords through the documented environment inputs'
[[ "${DEMIURGE_SIGNER_SHA256:-}" =~ ^[0-9a-fA-F]{64}$ ]] || fail 'set independently allowlisted public certificate SHA-256'
expect="${DEMIURGE_SIGNER_SHA256,,}"
if [[ -n "${DEMIURGE_UNSIGNED_SHA256:-}" ]]; then
    [[ "$DEMIURGE_UNSIGNED_SHA256" =~ ^[0-9a-fA-F]{64}$ ]] || fail 'invalid allowlisted unsigned APK SHA-256'
fi

sdk="${ANDROID_SDK_ROOT:-}"
bt="${ANDROID_BUILD_TOOLS:-$sdk/build-tools/35.0.0}"
keytool="${JAVA_HOME:+$JAVA_HOME/bin/}keytool"
for tool in "$bt/aapt2" "$bt/zipalign" "$bt/apksigner" "$keytool" python3 sha256sum; do
    command -v "$tool" >/dev/null || fail "missing executable: $tool"
done
stage_dir="$(dirname -- "$output")"
[[ -d "$stage_dir" ]] || fail 'output directory must already exist'
stage="$(mktemp -d -- "$stage_dir/.demiurge-sign.XXXXXXXX")"
trap 'rm -rf -- "$stage"' EXIT
trap 'exit 1' HUP INT TERM
# Freeze bytes in a private staging copy; all checks and signing use that copy.
source_apk="$stage/source.apk"
signed="$stage/signed.apk"
cp -- "$unsigned" "$source_apk"
chmod 600 "$source_apk"

check_identity() {
    local badging line
    badging="$("$bt/aapt2" dump badging "$1" 2>/dev/null)" || fail 'aapt2 could not read the APK manifest'
    line="${badging%%$'\n'*}"
    [[ "$line" == "package: name='$package' versionCode='$version' "* ]] || fail 'package or version code differs from the approved candidate'
}

check_identity "$source_apk"
"$bt/zipalign" -c -P 16 4 "$source_apk" >/dev/null 2>&1 || fail 'unsigned input is not aligned for 16 KiB pages'
# A failed signature verification alone cannot distinguish unsigned from damaged/signed.
# Refuse known v1 entries and any APK signing block; do not replace a prior signer.
python3 - "$source_apk" <<'PY' || fail 'input is not a clean unsigned APK'
import pathlib, re, sys, zipfile

try:
    path = pathlib.Path(sys.argv[1])
    with zipfile.ZipFile(path) as apk, path.open("rb") as data:
        names = apk.namelist()
        if len(set(names)) != len(names):
            raise ValueError("duplicate ZIP entries")
        if any(re.fullmatch(r"META-INF/(MANIFEST\.MF|[^/]+\.(SF|RSA|DSA|EC))", n, re.I) for n in names):
            raise ValueError("v1 signature material")
        if apk.start_dir >= 16:
            data.seek(apk.start_dir - 16)
            if data.read(16) == b"APK Sig Block 42":
                raise ValueError("APK signing block")
except (OSError, ValueError, zipfile.BadZipFile):
    sys.exit(1)
PY
unsigned_hash="$(sha256sum < "$source_apk")"
unsigned_hash="${unsigned_hash%% *}"
if [[ -n "${DEMIURGE_UNSIGNED_SHA256:-}" ]]; then
    [[ "$unsigned_hash" == "${DEMIURGE_UNSIGNED_SHA256,,}" ]] || fail 'input SHA-256 differs from the approved unsigned candidate'
fi

export DEMIURGE_STORE_PASSWORD DEMIURGE_KEY_PASSWORD
# keytool uses DER output by default. Hash only the public certificate, not the keystore.
owner_cert="$("$keytool" -exportcert -keystore "$DEMIURGE_KEYSTORE" -alias "$DEMIURGE_KEY_ALIAS" \
    -storepass:env DEMIURGE_STORE_PASSWORD 2>/dev/null | sha256sum)" || fail 'could not read owner signing certificate'
[[ "${owner_cert%% *}" == "$expect" ]] || fail 'owner signing certificate is not allowlisted'

"$bt/apksigner" sign --ks "$DEMIURGE_KEYSTORE" --ks-key-alias "$DEMIURGE_KEY_ALIAS" \
    --ks-pass env:DEMIURGE_STORE_PASSWORD --key-pass env:DEMIURGE_KEY_PASSWORD \
    --v1-signing-enabled false --v2-signing-enabled true \
    --v3-signing-enabled true --v4-signing-enabled false \
    --out "$signed" "$source_apk" >/dev/null 2>&1 || fail 'APK signing failed; check the keystore, alias, and credentials'
unset DEMIURGE_STORE_PASSWORD DEMIURGE_KEY_PASSWORD

check_identity "$signed"
"$bt/zipalign" -c -P 16 4 "$signed" >/dev/null 2>&1 || fail 'signed APK lost 16 KiB alignment'
verification="$("$bt/apksigner" verify --verbose --print-certs "$signed" 2>/dev/null)" || fail 'apksigner rejected the signed APK'
for profile in \
    'Verified using v1 scheme (JAR signing): false' \
    'Verified using v2 scheme (APK Signature Scheme v2): true' \
    'Verified using v3 scheme (APK Signature Scheme v3): true' \
    'Verified using v4 scheme (APK Signature Scheme v4): false' \
    'Number of signers: 1'; do
    grep -Fxq -- "$profile" <<< "$verification" || fail 'unexpected signature scheme or signer count'
done
grep -Fxq -- "Signer #1 certificate SHA-256 digest: $expect" <<< "$verification" ||
    fail 'signed APK contains the wrong certificate'

# Create the destination in one operation without replacing any file or symlink.
ln -T -- "$signed" "$output" || fail 'could not publish locally without replacing an existing file'
signed_hash="$(sha256sum < "$output")"
printf 'Signed APK verified: %s\nUnsigned SHA-256: %s\nSigned SHA-256: %s\nSigner SHA-256: %s\n' \
    "$output" "$unsigned_hash" "${signed_hash%% *}" "$expect"
