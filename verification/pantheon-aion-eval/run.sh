#!/usr/bin/env bash
# Companion POSIX runner for Operation Pantheon AION evaluation & PR #113 reproduction.
# Skips gracefully when no clean pinned EIDOLITH checkout is present (e.g. offline CI).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
PIN="2fd856309ec4ab59da8cbd4d62896404790d1c62"
EIDOLITH_PATH="${EIDOLITH_ROOT:-$HERE/../../../EIDOLITH}"

if [[ ! -d "$EIDOLITH_PATH/engine/eidolith" ]]; then
  echo "SKIP: EIDOLITH checkout not found at $EIDOLITH_PATH"
  exit 0
fi

HEAD="$(git -C "$EIDOLITH_PATH" rev-parse HEAD)"
if [[ "$HEAD" != "$PIN" ]]; then
  echo "ERROR: EIDOLITH HEAD ($HEAD) != pinned $PIN" >&2
  exit 1
fi

SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
mkdir -p "$SCRATCH/alone" "$SCRATCH/with_legacy" "$SCRATCH/eval"

cat >"$SCRATCH/alone/Cargo.toml" <<TOML
[package]
name = "pantheon-pr113-alone"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "$EIDOLITH_PATH/engine/eidolith", default-features = false, features = ["genesis-alife"] }
[[bin]]
name = "reproduce_pr113"
path = "reproduce_pr113.rs"
TOML
cp "$HERE/reproduce_pr113.rs" "$SCRATCH/alone/"
echo "=== CHECK 1: genesis-alife alone ==="
set +e
cargo check --offline --manifest-path "$SCRATCH/alone/Cargo.toml"
echo "ALONE_EXIT_CODE=$?"
set -e

cat >"$SCRATCH/with_legacy/Cargo.toml" <<TOML
[package]
name = "pantheon-pr113-eval"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "$EIDOLITH_PATH/engine/eidolith", default-features = false, features = ["genesis-alife", "legacy-subsystems"] }
[[bin]]
name = "reproduce_pr113"
path = "reproduce_pr113.rs"
TOML
cp "$HERE/reproduce_pr113.rs" "$SCRATCH/with_legacy/"
echo "=== CHECK 2: genesis-alife + legacy-subsystems ==="
cargo run --quiet --offline --manifest-path "$SCRATCH/with_legacy/Cargo.toml" --bin reproduce_pr113

cat >"$SCRATCH/eval/Cargo.toml" <<TOML
[package]
name = "pantheon-aion-subsystems"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "$EIDOLITH_PATH/engine/eidolith", default-features = false, features = ["legacy-subsystems", "chronos", "aegis-resource", "genesis-alife"] }
[[bin]]
name = "aion_subsystem_eval"
path = "aion_subsystem_eval.rs"
TOML
cp "$HERE/aion_subsystem_eval.rs" "$SCRATCH/eval/"
echo "=== CHECK 3: AION / NOOSPHERE subsystem evaluation ==="
cargo run --quiet --release --offline --manifest-path "$SCRATCH/eval/Cargo.toml" --bin aion_subsystem_eval
