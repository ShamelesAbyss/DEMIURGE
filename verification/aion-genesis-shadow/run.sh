#!/usr/bin/env bash
# Local host verification, not part of the game build.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
game="$(cd "$here/../.." && pwd)"
if [[ $# != 1 ]]; then
    echo "Usage: $0 /path/to/official-eidolith-checkout" >&2
    exit 2
fi
engine="$(cd "$1" && pwd)"
engine_pin=2fd856309ec4ab59da8cbd4d62896404790d1c62
test "$(git -C "$engine" rev-parse HEAD)" = "$engine_pin"
git -C "$engine" diff --quiet
git -C "$engine" diff --cached --quiet
test -f "$engine/engine/eidolith/Cargo.toml"
scratch="$(mktemp -d "${TMPDIR:-/tmp}/demiurge-genesis-shadow.XXXXXX")"
trap 'rm -rf -- "$scratch"' EXIT
export CARGO_TARGET_DIR="$scratch/target"
cp "$here/shadow.rs" "$scratch/shadow.rs"
cp "$here/codec_gap.rs" "$scratch/codec_gap.rs"
python3 - "$game" "$engine" "$scratch/Cargo.toml" <<'PY'
import json
import sys
from pathlib import Path
game, engine, manifest = map(Path, sys.argv[1:])
quote = lambda p: json.dumps(str(p), ensure_ascii=False)
Path(manifest).write_text(f"""
[package]
name = "demiurge-aion-observation-probe"
version = "0.0.0"
edition = "2024"
[dependencies]
demiurge-core = {{ path = {quote(game / 'core')} }}
demiurge-lumen-host = {{ path = {quote(game / 'crates' / 'lumen_host')} }}
eidolith = {{ path = {quote(engine / 'engine' / 'eidolith')}, default-features = false, features = ["genesis-alife", "legacy-subsystems"] }}
[[bin]]
name = "shadow"
path = "shadow.rs"
[[bin]]
name = "codec_gap"
path = "codec_gap.rs"
""", encoding="utf-8")
PY
printf 'Game source: %s\nEngine source: %s\n' "$(git -C "$game" rev-parse HEAD)" "$engine_pin"
cargo generate-lockfile --offline --manifest-path "$scratch/Cargo.toml"
cargo run --quiet --locked --offline --manifest-path "$scratch/Cargo.toml" --bin shadow
cargo run --quiet --locked --offline --manifest-path "$scratch/Cargo.toml" --bin codec_gap
