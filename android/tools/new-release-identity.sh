#!/usr/bin/env bash
# Run only on the owner's trusted machine, with a terminal the owner controls.
set +x
set -euo pipefail
umask 077

fail() { printf 'DEMIURGE: %s\n' "$*" >&2; exit 1; }
[[ $# == 2 ]] || fail 'usage: new-release-identity.sh EXISTING_KEY_DIRECTORY EXISTING_BACKUP_DIRECTORY'
[[ -t 0 && -t 1 ]] || fail 'requires an interactive owner terminal'
command -v git >/dev/null || fail 'Git was not found'
primary="$(cd "$1" && pwd -P)"
backup="$(cd "$2" && pwd -P)"
[[ "$primary" != "$backup" ]] || fail 'choose a separate backup directory, preferably on another device'
for dir in "$primary" "$backup"; do
    [[ -w "$dir" ]] || fail 'both directories must be writable'
    if git -C "$dir" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
        fail 'key and backup directories must be outside Git worktrees'
    fi
    for path in "$dir/demiurge-release.p12" "$dir/demiurge-release.der"; do
        [[ ! -e "$path" && ! -L "$path" ]] || fail 'an identity file already exists; refusing to replace it'
    done
done
keytool="${JAVA_HOME:+$JAVA_HOME/bin/}keytool"
command -v "$keytool" >/dev/null || fail 'JDK keytool was not found'
command -v sha256sum >/dev/null || fail 'sha256sum was not found'

stage="$(mktemp -d "$primary/.demiurge-key.XXXXXXXX")"
capture_cleanup() { unset DEMIURGE_NEW_STORE_PASSWORD again; rm -rf -- "$stage"; }
trap capture_cleanup EXIT
trap 'exit 1' HUP INT TERM
printf 'Use a unique passphrase from your password manager. It is not displayed or saved by this script.\n'
IFS= read -rs -p 'New key passphrase: ' DEMIURGE_NEW_STORE_PASSWORD
printf '\n'
IFS= read -rs -p 'Confirm key passphrase: ' again
printf '\n'
[[ "${#DEMIURGE_NEW_STORE_PASSWORD}" -ge 16 && "$DEMIURGE_NEW_STORE_PASSWORD" == "$again" ]] ||
    fail 'passphrases must match and be at least 16 characters'
unset again
export DEMIURGE_NEW_STORE_PASSWORD
model="$stage/demiurge-release.p12"
certificate="$stage/demiurge-release.der"
alias=demiurge-release
"$keytool" -genkeypair -keystore "$model" -storetype PKCS12 -alias "$alias" \
    -storepass:env DEMIURGE_NEW_STORE_PASSWORD -keyalg RSA -keysize 4096 -sigalg SHA256withRSA \
    -validity 36500 -dname 'CN=DEMIURGE Android Release'
"$keytool" -exportcert -alias "$alias" -keystore "$model" -storetype PKCS12 \
    -storepass:env DEMIURGE_NEW_STORE_PASSWORD -file "$certificate"
"$keytool" -list -alias "$alias" -keystore "$model" -storetype PKCS12 \
    -storepass:env DEMIURGE_NEW_STORE_PASSWORD >/dev/null

# noclobber creates new files only. If a storage error leaves a partial file,
# retain it and report the failure; never erase a possible owner key.
write_new() { (set -o noclobber; cat -- "$1" > "$2"); }
write_new "$model" "$primary/demiurge-release.p12"
write_new "$certificate" "$primary/demiurge-release.der"
write_new "$model" "$backup/demiurge-release.p12"
write_new "$certificate" "$backup/demiurge-release.der"
cmp -s "$model" "$primary/demiurge-release.p12" && cmp -s "$model" "$backup/demiurge-release.p12" ||
    fail 'copied bytes differ; keep the owner files for inspection and do not sign'
cmp -s "$certificate" "$primary/demiurge-release.der" && cmp -s "$certificate" "$backup/demiurge-release.der" ||
    fail 'copied certificates differ; do not sign'
"$keytool" -list -alias "$alias" -keystore "$backup/demiurge-release.p12" -storetype PKCS12 \
    -storepass:env DEMIURGE_NEW_STORE_PASSWORD >/dev/null
unset DEMIURGE_NEW_STORE_PASSWORD
printf 'Owner keystore and backup written and verified. Keep the passphrase in your password manager.\n'
printf 'Public certificate SHA-256: %s\n' "$(sha256sum "$certificate" | cut -d' ' -f1)"
