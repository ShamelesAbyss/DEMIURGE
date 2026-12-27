#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
source_root="$(cd "${1:?Supply local official AION source checkout or archive}" && pwd)"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
mkdir "$out/eidolith" "$out/src"
cp -R "$source_root/engine/eidolith/." "$out/eidolith/"
git -C "$out/eidolith" init -q
git -C "$out/eidolith" add -f -A
test "$(git -C "$out/eidolith" write-tree)" = a5890b90f642346821619cf2cf988558f70fa98f
rm -rf "$out/eidolith/.git"
cp "$here/replay.rs" "$out/src/lib.rs"
python3 - "$out" "$root" <<'PY'
import json
import sys
from pathlib import Path
out, root = map(Path, sys.argv[1:])
(out / "Cargo.toml").write_text("""[workspace]
[package]
name = "demiurge-aion-oracle-replay"
version = "0.0.0"
edition = "2024"
[dev-dependencies]
eidolith = { path = "eidolith", default-features = false }
demiurge-lumen-host = { path = """ + json.dumps(str(root / "crates/lumen_host")) + " }\n")
PY
CARGO_TARGET_DIR="$out/target" cargo test --manifest-path "$out/Cargo.toml" --offline --release -- --nocapture
