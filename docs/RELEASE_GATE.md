# First owner-installable release gate

Do not hand off the internal renderer or terrain-view smoke APK. Their
disposable certificates are for separate cloud installations only.

- Run the exact release candidate on Android: verify real EIDOLITH pixels,
  touch tools changing the intended tile, foreground return, and save/reopen
  if persistence is part of the handoff. Report untested Fold, pinch and
  performance cases separately. Static APK alignment and signature verification
  are not device evidence.
- Before handing a build to the owner, use a durable, owner-controlled signing
  identity for the chosen application ID. Keep the signing key and credential
  in approved protected storage independent of the build computer, with
  recovery verified. Never commit or attach secret material. If only an
  internal test identity is available, hold the owner install instead of
  quietly shipping an incompatible same-ID update.
- For each private release retain source commit, pinned engine, package,
  version name and code, APK size, SHA-256, public signer certificate SHA-256,
  known issues and test results. Re-download and compare the exact artifact
  before announcing it. A subsequent update needs a compatible signer and
  increasing version code; validate a real install-over-update before claiming
  that existing saves carry over.
