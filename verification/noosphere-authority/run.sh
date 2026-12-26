#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 1 ]]; then
    echo "usage: $0 /path/to/local/EIDOLITH-checkout" >&2
    exit 2
fi
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
game="$(cd -- "$here/../.." && pwd)"
engine="$(cd -- "$1" && pwd)"
expected=8be5e885e94770352b965be508c9e097e6425de0

if [[ "$(git -C "$engine" rev-parse --verify HEAD)" != "$expected" ]]; then
    echo "Expected the official EIDOLITH v0.5.0 commit $expected; not fetching anything." >&2
    exit 2
fi

# Archive both dependency trees so working-tree changes cannot affect the proof.
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/engine" "$work/game" "$work/check/src" "$work/check/tests"
git -C "$engine" archive "$expected" engine/eidolith | tar -x -C "$work/engine"
git -C "$game" archive HEAD core | tar -x -C "$work/game"
cp -- "$here/authority.rs" "$work/check/tests/authority.rs"
printf '%s\n' '#![no_std]' > "$work/check/src/lib.rs"
cat >"$work/check/Cargo.toml" <<'TOML'
[package]
name = "demiurge-noosphere-authority-verification"
version = "0.0.0"
edition = "2024"

[dependencies]
eidolith = { path = "../engine/engine/eidolith", default-features = false }
demiurge-core = { path = "../game/core" }
TOML
cd -- "$work/check"
CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$work/target" \
    "${CARGO:-cargo}" test --offline --test authority -- --nocapture
