#!/usr/bin/env bash
set -euo pipefail
if [[ $# != 2 ]]; then
  echo "usage: $0 local-DEMIURGE-checkout local-EIDOLITH-checkout" >&2
  exit 2
fi
dem=64e8a1145e089cdbf5264ccfe05ef93a25e2064d
eid=2fd856309ec4ab59da8cbd4d62896404790d1c62
[[ $(git -C "$1" rev-parse HEAD) == "$dem" ]]
[[ $(git -C "$2" rev-parse HEAD) == "$eid" ]]
fixture=$(cd "$(dirname "$0")" && pwd)/main.rs
d=$(mktemp -d "${TMPDIR:-/tmp}/demiurge-entropy.XXXXXX")
trap 'rm -rf "$d"' EXIT
mkdir -p "$d"/{dem,eid,src}
git -C "$1" archive "$dem" core | tar -x -C "$d/dem"
git -C "$2" archive "$eid" engine/eidolith | tar -x -C "$d/eid"
cp "$fixture" "$d/src/main.rs"
cat > "$d/Cargo.toml" <<'TOML'
[package]
name="entropy-frost-pocket"
version="0.0.0"
edition="2024"
[dependencies]
demiurge-core={path="dem/core"}
eidolith={path="eid/engine/eidolith",default-features=false,features=["entropy"]}
TOML
cd "$d"
CARGO_HOME="$d/cargo" CARGO_TARGET_DIR="$d/target" cargo run --offline
