param(
    [string]$EidolithPath = "C:\Users\Shame\.gemini\antigravity\scratch\EIDOLITH"
)
$ErrorActionPreference = "Continue"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$pin = "2fd856309ec4ab59da8cbd4d62896404790d1c62"
$head = (git -C $EidolithPath rev-parse HEAD).Trim()
if ($head -ne $pin) {
    Write-Error "EIDOLITH HEAD ($head) != pinned $pin"
    exit 1
}
$dirty = git -C $EidolithPath status --porcelain --untracked-files=all
if ($dirty) {
    Write-Error "EIDOLITH checkout is not clean!"
    exit 1
}

$scratch = Join-Path $env:TEMP ("pantheon-aion-eval-" + [System.Guid]::NewGuid().ToString("N").Substring(0, 8))
$dirAlone = Join-Path $scratch "alone"
$dirLegacy = Join-Path $scratch "with_legacy"
$dirEval = Join-Path $scratch "subsystem_eval"
New-Item -ItemType Directory -Path $dirAlone, $dirLegacy, $dirEval -Force | Out-Null
try {
    $eidCrate = ($EidolithPath + "\engine\eidolith") -replace '\\', '/'
    Write-Output "=== CHECK 1: genesis-alife alone (reproducing PR #113 compile issue) ==="
    @"
[package]
name = "pantheon-pr113-alone"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "$eidCrate", default-features = false, features = ["genesis-alife"] }
[[bin]]
name = "reproduce_pr113"
path = "reproduce_pr113.rs"
"@ | Set-Content -Path (Join-Path $dirAlone "Cargo.toml") -Encoding UTF8
    Copy-Item (Join-Path $here "reproduce_pr113.rs") (Join-Path $dirAlone "reproduce_pr113.rs")
    $aloneOut = cargo check --offline --manifest-path (Join-Path $dirAlone "Cargo.toml") 2>&1 | Out-String
    $aloneCode = $LASTEXITCODE
    Write-Output "ALONE_EXIT_CODE=$aloneCode"
    $aloneOut -split "`n" | Select-Object -First 35 | ForEach-Object { Write-Output $_ }

    Write-Output "=== CHECK 2: genesis-alife + legacy-subsystems (GNS2 continuation gap) ==="
    @"
[package]
name = "pantheon-pr113-eval"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "$eidCrate", default-features = false, features = ["genesis-alife", "legacy-subsystems"] }
[[bin]]
name = "reproduce_pr113"
path = "reproduce_pr113.rs"
"@ | Set-Content -Path (Join-Path $dirLegacy "Cargo.toml") -Encoding UTF8
    Copy-Item (Join-Path $here "reproduce_pr113.rs") (Join-Path $dirLegacy "reproduce_pr113.rs")
    cargo run --quiet --offline --manifest-path (Join-Path $dirLegacy "Cargo.toml") --bin reproduce_pr113
    Write-Output "WITH_LEGACY_EXIT_CODE=$LASTEXITCODE"

    Write-Output "=== CHECK 3: AION / NOOSPHERE subsystem evaluation ==="
    @"
[package]
name = "pantheon-aion-subsystems"
version = "0.0.0"
edition = "2024"
[dependencies]
eidolith = { path = "$eidCrate", default-features = false, features = ["legacy-subsystems", "chronos", "aegis-resource", "genesis-alife"] }
[[bin]]
name = "aion_subsystem_eval"
path = "aion_subsystem_eval.rs"
"@ | Set-Content -Path (Join-Path $dirEval "Cargo.toml") -Encoding UTF8
    Copy-Item (Join-Path $here "aion_subsystem_eval.rs") (Join-Path $dirEval "aion_subsystem_eval.rs")
    cargo run --quiet --release --offline --manifest-path (Join-Path $dirEval "Cargo.toml") --bin aion_subsystem_eval
    Write-Output "SUBSYSTEM_EVAL_EXIT_CODE=$LASTEXITCODE"
} finally {
    Remove-Item -Path $scratch -Recurse -Force -ErrorAction SilentlyContinue
}
