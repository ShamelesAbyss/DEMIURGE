#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
pin=df648a1e032a4903f7773ceb5f142f5d1baca695
if [[ "$(git -C ../../upstream rev-parse HEAD 2>/dev/null)" != "$pin" ]] ||
   [[ -n "$(git -C ../../upstream status --porcelain --untracked-files=all)" ]]; then
    printf 'Quench Chamber requires a clean EIDOLITH checkout at %s in upstream/\n' "$pin" >&2
    exit 1
fi
command=${1:-test}
if [[ $# -gt 0 ]]; then shift; fi
case "$command" in
    test|run) exec cargo "$command" --locked --offline "$@" ;;
    *) printf 'Usage: %s {test|run} [arguments]\n' "$0" >&2; exit 2 ;;
esac
