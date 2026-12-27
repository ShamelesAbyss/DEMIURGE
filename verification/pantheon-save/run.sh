#!/usr/bin/env bash
# Host-only replay of public source. No Android, signing or private user data.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
release=988511824518ae25d2709b4a50c03adf9a3a2bb7
candidate="$(git -C "$root" rev-parse --verify "${1:-HEAD}^{commit}")"
test "$(git -C "$root" rev-parse --verify 'v0.0.2^{commit}')" = "$release"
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
    if [[ "$leg" == candidate ]]; then
        cat "$here/migrate.rs" >> "$src/crates/lumen_host/src/world_ffi.rs"
    fi
    (cd "$src"; PROBE_LEG="$leg" "${CARGO:-cargo}" test --locked --offline --lib -p demiurge-lumen-host pantheon_save)
done
(cd "$d"; sha256sum -c <<'FIXTURE_SHA256'
d075d33a973c47d7216c22292549b941082cf01e5c610ce1f49d9ce73d72881d  source.dme
036818ff7ea746cb970ea10b557b42ab1ad2b38cc3bb8a09af58ad41fadd1f45  release-after.dme
FIXTURE_SHA256
)
printf 'PASS: v0.0.2 native sandbox fixture preserves legacy bytes and explicitly migrates to deterministic DME4.\n'
