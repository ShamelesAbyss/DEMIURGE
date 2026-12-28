#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
target="${CARGO_TARGET_DIR:-$ROOT/target}"
CARGO_TARGET_DIR="$target" "${CARGO:-cargo}" build --locked --offline --release -p demiurge-lumen-host
"${CXX:-c++}" -std=c++17 -O2 -Wall -Wextra -Werror -I android/native \
    verification/m1-renderer-packet/packet_test.cpp \
    "$target/release/libdemiurge_lumen_host.a" -lpthread -ldl -lm -o "$work/test"
"$work/test"

"${CXX:-c++}" -std=c++17 -O2 -Wall -Wextra -Werror -I android/native \
    verification/m1-renderer-packet/temporal_test.cpp \
    "$target/release/libdemiurge_lumen_host.a" -lpthread -ldl -lm -o "$work/temporal"
"$work/temporal"

"${CXX:-c++}" -std=c++17 -O2 -Wall -Wextra -Werror -I android/native \
    verification/m1-renderer-packet/apotheosis_test.cpp \
    "$target/release/libdemiurge_lumen_host.a" -lpthread -ldl -lm -o "$work/apotheosis"
"$work/apotheosis"
