# First owner-installable release gate

A GitHub source preview is not an APK release. Label previews explicitly and
leave the assets empty rather than attaching an unqualified build.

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
- For each installable release retain source commit, pinned engine, package,
  version name and code, APK size, SHA-256, public signer certificate SHA-256,
  known issues and test results. Re-download and compare the exact artifact
  before announcing it. A subsequent update needs a compatible signer and
  increasing version code; validate a real install-over-update before claiming
  that existing saves carry over. Saves currently live in app-private
  storage, with Android backup disabled and no user export. GitHub and Drive
  artifact copies do not back up a played world. Do not suggest uninstall,
  clearing app data, or downgrading to recover a DME2 lab.
- Test lab cold reopen with data intact: start a lab, make a recognizable
  fluid footprint, place an animal, pause, and allow the checkpoint to finish.
  Cold-launch, verify the paused lab and unchanged control terrain. Test
  Home-return separately without force-stop; a cold launch never passes that
  gate.
