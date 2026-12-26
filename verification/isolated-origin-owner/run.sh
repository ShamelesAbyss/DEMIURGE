#!/usr/bin/env bash
set -euo pipefail
here="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
cd -- "$here/../.."
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$work/target" "${CARGO:-cargo}" build --locked --offline -p demiurge-lumen-host
"${CXX:-c++}" -std=c++17 -Wall -Wextra -Werror "$here/native_fixture.cpp" \
    "$work/target/debug/libdemiurge_lumen_host.a" -ldl -lpthread -lm -o "$work/native"
"$work/native" "$work"
"${JAVAC:-javac}" --release 8 -d "$work" "$here/OriginOwnerContract.java"
"${JAVA:-java}" -cp "$work" OriginOwnerContract "$work"
