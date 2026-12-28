#!/usr/bin/env bash
# Host-only regression over exact public source. No device, signing or private saves.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
release=03a5db9c71f3507c78fd4c589a0747768b7b52f5
candidate="$(git -C "$root" rev-parse --verify "${1:-HEAD}^{commit}")"
test "$(git -C "$root" rev-parse --verify 'v0.0.3^{commit}')" = "$release"
d="$(mktemp -d)"
trap 'rm -rf -- "$d"' EXIT
export PROBE_DIR="$d" CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0
for leg in release candidate; do
    src="$d/$leg"
    mkdir "$src"
    ref="$release"
    [[ "$leg" == release ]] || ref="$candidate"
    printf '%s %s\n' "$leg" "$ref"
    git -C "$root" archive "$ref" | tar -xf - -C "$src"
    cat "$here/probe.rs" >> "$src/crates/lumen_host/src/world_ffi.rs"
    (cd "$src"; PROBE_LEG="$leg" "${CARGO:-cargo}" test --locked --offline --lib -p demiurge-lumen-host pantheon_stable_release_two_camps)
done
sha256sum "$d/stable.dme" "$d/stable-step.dme"
printf 'PASS: signed Pantheon release source two-camp DME4 and next native Step matched byte-for-byte.\n'
