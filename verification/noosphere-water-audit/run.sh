#!/usr/bin/env bash
# Cold, local host probe; never downloads, mutates a live world or links the app.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
engine="${1:?Provide the root of the EIDOLITH v0.5.0 source checkout or archive}"
test -f "$engine/engine/eidolith/Cargo.toml"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
mkdir -p "$out/eidolith" "$out/src"
cp -R "$engine/engine/eidolith/." "$out/eidolith/"
# Verify precise released Rust crate contents, independent of how the user
# obtained the source, without trusting an editable tag or a clean-worktree claim.
git -C "$out/eidolith" init -q
git -C "$out/eidolith" add -f -A
expected=8d46d81b5fe203a634798c9b3c9c599c89a4fe36
actual="$(git -C "$out/eidolith" write-tree)"
if [ "$actual" != "$expected" ]; then
  echo "Wrong EIDOLITH Rust crate tree: $actual (expected released v0.5.0 $expected)" >&2
  exit 2
fi
rm -rf "$out/eidolith/.git"
cp "$here/probe.rs" "$out/src/main.rs"
python3 - "$out" "$root" <<'PY'
import json
from pathlib import Path
import sys
out, root = map(Path, sys.argv[1:])
core = json.dumps(str(root / "core"))
(out / "Cargo.toml").write_text('''[workspace]
[package]
name = "demiurge-noosphere-water-audit"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "eidolith", default-features = false }
demiurge-core = { path = ''' + core + ''' }
''')
PY
CARGO_TARGET_DIR="$out/target" cargo test --offline --release --manifest-path "$out/Cargo.toml" -- --nocapture
