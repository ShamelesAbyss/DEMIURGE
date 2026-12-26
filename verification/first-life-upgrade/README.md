# First Life save compatibility (opt-in Linux host check)

From a Git checkout with Rust 1.100.1, Bash, Git, tar, cmp and sha256sum:

    bash verification/first-life-upgrade/run.sh [candidate-git-ref]

The default candidate is committed HEAD, not uncommitted work. If the exact
First Life release commit is absent, the script fetches only the official tag
into a temporary Git repository and checks that it still resolves to the
pinned release. Both builds run offline in isolated temporary targets. Set
TMPDIR to a writable directory with ample space if needed.

The tests invoke the native tap, snapshot, staged restore and clock entry
points. The release creates a fresh camp, rains on it and saves at tick 4.
The candidate must reject invalid bytes without mutation, leave valid input
detached until confirmation, consume confirmation once, reopen byte-identically
and remain paused. The next manual Step must produce the exact release
checkpoint. The baseline fixture hashes are checked, but no saves are bundled.

This check does not change default CI. No APK, Android package upgrade,
Vulkan presentation, or physical device behavior is tested.
