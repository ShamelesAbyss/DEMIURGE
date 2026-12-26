#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
JAVAC="${JAVA_HOME:+$JAVA_HOME/bin/}javac"
JAVA="${JAVA_HOME:+$JAVA_HOME/bin/}java"
"$JAVAC" -d "$OUT" \
  "$ROOT/android/app/src/main/java/com/shamelessabyss/demiurge/RendererFrameMailbox.java" \
  "$ROOT/android/app/src/main/java/com/shamelessabyss/demiurge/RendererRecoveryGate.java" \
  "$ROOT/verification/m1-renderer-mailbox/RendererFrameMailboxTest.java"
"$JAVA" -cp "$OUT" com.shamelessabyss.demiurge.RendererFrameMailboxTest
