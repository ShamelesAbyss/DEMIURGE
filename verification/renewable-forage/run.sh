#!/usr/bin/env bash
# Injects a test module into a detached source archive. Never changes shipping sources.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(git -C "$here" rev-parse --show-toplevel)"
pin=a3966fd9e7d1ac0f57920fa688c8f3935e4e0926
d="$(mktemp -d "${TMPDIR:-/tmp}/dem-renew-forage.XXXXXX")"
trap 'rm -rf -- "$d"' EXIT
git -C "$repo" archive "$pin" Cargo.toml Cargo.lock core crates/lumen_host | tar -x -C "$d"
cat "$here/probe.rs" >> "$d/crates/lumen_host/src/world_ffi.rs"
(cd "$d"; CARGO_INCREMENTAL=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_TARGET_DIR="$d/target" \
    "${CARGO:-cargo}" test --offline --locked --lib -j 1 -p demiurge-lumen-host \
    prepared_shallow_dme3_credit -- --nocapture)
