# APK update preflight (opt-in, host only)

Use Python 3.11+ and the Android SDK's existing AAPT2 and apksigner:

    python3 verification/android-upgrade-preflight/check.py --aapt2 /path/to/aapt2 --apksigner /path/to/apksigner baseline.apk candidate.apk
    python3 -m unittest discover -s verification/android-upgrade-preflight

Use the exact released APK and exact signed candidate under the existing
owner-controlled identity. The script does not sign, install, contact a
device, read a keystore, or read save data. It checks that both signatures
verify, their single current signer certificates and application IDs match,
and Android versionCode increases. Multiple signers and key rotation are
not supported by this preflight.

For a release handoff, also bind the signed output to the approved unsigned
build rather than comparing only package, signer and version:

    python3 verification/android-upgrade-preflight/check.py --aapt2 /path/to/aapt2 --apksigner /path/to/apksigner --approved-unsigned pending.apk --approved-unsigned-sha256 APPROVED_HASH baseline.apk signed.apk

The hash comes from the exact accepted unsigned build receipt. The check
requires all payload members to match, including the compiled game,
manifest and EIDOLITH provenance. ZIP rewrites and signing metadata are
allowed; other additions, omissions, changes and duplicate entries fail.
This does not replace the separate release APK alignment check. Compare the printed APK digests to the
independently verified release/build receipts.

A static pass is not a guarantee of update success. Separately, with an
authorized test device and disposable lab, install the candidate over the
release without uninstalling or clearing data, cold-reopen the same lab,
and verify the expected checkpoint and one manual Step. That storage smoke
does not establish physical Fold behavior or frame pacing. Default CI is
unchanged.
