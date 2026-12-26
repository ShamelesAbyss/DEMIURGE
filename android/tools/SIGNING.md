# Privately signing an approved DEMIURGE build

This is an offline signing step for an existing, reproducible, **16 KiB-aligned unsigned APK**. It creates no key and performs no upload. It verifies package, version code, trusted public signer, ZIP alignment, and APK Signature Schemes v2/v3 before promoting a new output file. Device testing and release remain separate.

## Owner-held signing continuity

Use the authorized update identity for the package. If no identity exists, stop and obtain explicit approval for a first-release identity rather than quietly using a debug, disposable, or newly generated key. Record the **public certificate SHA-256** from an independently trusted reference (for example, an already verified earlier release or a separately approved owner record). Do not extract it from an unknown keystore and treat that result as the allowlist.

Keep a durable owner-controlled encrypted keystore backup and a separate password-manager record for credentials. Label the backup with package, alias, and public fingerprint, and periodically verify a recovery on a secure machine without modifying the original. Do not commit keystores, passwords, tokens, or secret-bearing logs to Git; do not send them in chat or add them to an APK. The public fingerprint and verified APK hashes are safe release metadata. After verifying the exact signed APK on Android, publish that APK and matching checksum on GitHub Releases. Keep release-signing inputs out of downloads and release assets.

## First release only: create and back up the owner key

Use this only after first-release identity creation is approved and you
have confirmed that no release identity exists for this package. On the
owner’s computer (Git Bash on Windows), run the helper with both existing,
secure directory paths. The backup should be on separately controlled
storage. The script refuses repository paths and existing key files.

```bash
bash android/tools/new-release-identity.sh /path/to/owner/keys /path/to/separate/backup
```

Keep the unique passphrase in your password manager; type it in the local
prompt, not into chat, logs, or a command. Both PKCS12 copies are encrypted.
The script verifies both byte-for-byte and reopens the backup, then prints
only the public certificate SHA-256. This is the signer reference for the
first release and subsequent updates. **Never rerun key creation for an update.**

## Use on a trusted build machine

Install JDK 21 and Android Build-Tools 35.0.0 as in [the build instructions](README.md). Run at the repository root, replace all examples with approved values, and keep terminal tracing off. These examples refer to your secured local key; do not copy secrets to a shared device. The environment inputs are scoped to the signing subprocess; avoid storing them in shell startup files, CI logs or local unencrypted files.

```bash
(
  set +x
  export JAVA_HOME=/absolute/path/to/openjdk-21
  export ANDROID_SDK_ROOT=/absolute/path/to/android-sdk
  export DEMIURGE_KEYSTORE=/secure/owner/storage/release.p12
  export DEMIURGE_KEY_ALIAS=authorized-owner-alias
  export DEMIURGE_SIGNER_SHA256=REPLACE_WITH_APPROVED_64_HEX_PUBLIC_CERTIFICATE_DIGEST
  export DEMIURGE_UNSIGNED_SHA256=REPLACE_WITH_APPROVED_64_HEX_UNSIGNED_APK_DIGEST
  read -rsp 'Keystore password: ' DEMIURGE_STORE_PASSWORD; printf '\n'
  read -rsp 'Key password: ' DEMIURGE_KEY_PASSWORD; printf '\n'
  export DEMIURGE_STORE_PASSWORD DEMIURGE_KEY_PASSWORD

  bash android/tools/sign-release.sh \
    local-build/android-arm64/Demiurge-wildlife-arm64-unsigned.apk \
    local-build/android-arm64/Demiurge-release-arm64-signed.apk \
    com.shamelessabyss.demiurge APPROVED_VERSION_CODE
)
```

`DEMIURGE_UNSIGNED_SHA256` is optional in the helper but recommended to bind approval to exact unsigned bytes when selecting a release artifact. `ANDROID_BUILD_TOOLS` may select an unpacked Build-Tools directory. The output directory must already exist and the output must not exist. If the helper stops, resolve the reported check rather than bypassing it. It does not realign a signed APK or replace files, and it prints no passwords.
