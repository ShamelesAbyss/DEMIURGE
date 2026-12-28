#!/usr/bin/env bash
# Normalize only the APK members passed to Info-ZIP. Archive modes are part of
# the reproducible bytes. Keep the caller's umask for scratch and final output.
set -euo pipefail
export LC_ALL=C TZ=UTC
cd -- "$1"
archive="$2"
members=(classes.dex lib/arm64-v8a/libdemiurge.so
    META-INF/*.txt META-INF/EIDOLITH-DOWNSTREAM.json META-INF/EIDOLITH-FOREGROUND-PARTICLE.patch)
chmod 0644 -- classes.dex META-INF/*.txt META-INF/EIDOLITH-DOWNSTREAM.json \
    META-INF/EIDOLITH-FOREGROUND-PARTICLE.patch
chmod 0755 -- lib/arm64-v8a/libdemiurge.so
if [[ -d assets ]]; then
    while IFS= read -r -d '' asset_file; do
        chmod 0644 -- "$asset_file"
        members+=("$asset_file")
    done < <(find assets -type f -print0 | sort -z)
fi
touch -t 198001010000 -- "${members[@]}"
zip -q -X -0 "$archive" "${members[@]}"
