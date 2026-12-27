# Operation Pantheon — EIDOLITH v0.6.0 AION & PR #113 Evaluation

**Pinned Engine Checkout:** `EIDOLITH v0.6.0` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`, verified clean and untouched)  
**Reproduction Harness:** [`verification/pantheon-aion-eval/`](../verification/pantheon-aion-eval/) (`reproduce_pr113.rs`, `aion_subsystem_eval.rs`, `run.ps1`, `run.sh`)

> **Important:** `DEMIURGE`'s `Cargo.toml` and `Cargo.lock` remain strictly zero-dependency and offline-compatible with Ubuntu CI (`rustc 1.100.1`). The evaluation harness runs out-of-tree against the pinned local `EIDOLITH` checkout.

---

## 1. PR #113 Reproduction Results

### Issue A — Feature-Combination Compilation Failure (`genesis-alife` alone)
Running `cargo check --offline` with `default-features = false, features = ["genesis-alife"]`:

```text
ALONE_EXIT_CODE=101
error[E0432]: unresolved import `crate::cortex`
  --> engine/eidolith/src/genesis_alife.rs:11:12
note: found an item that was configured out behind #[cfg(feature = "legacy-subsystems")]
  --> engine/eidolith/src/lib.rs:40:9

error[E0432]: unresolved import `crate::hereditas`
  --> engine/eidolith/src/genesis_alife.rs:14:12
note: found an item that was configured out behind #[cfg(feature = "legacy-subsystems")]
  --> engine/eidolith/src/lib.rs:48:9
```

**Recommended Upstream Engine Fix (for EIDOLITH maintainers, not applied here):**
In `engine/eidolith/src/lib.rs`, gate `pub mod cortex;` and `pub mod hereditas;` with `#[cfg(any(feature = "legacy-subsystems", feature = "genesis-alife"))]` (or declare the Cargo feature dependency cleanly in `engine/eidolith/Cargo.toml`).

### Issue B — `GNS2` Checkpoint Continuation Discrepancy
Running with `features = ["genesis-alife", "legacy-subsystems"]`, custom config (`juvenile: 2, elder: 4, max_age: 6, repro_e: 1_000_000, sexual: false`), stepping 2 ticks, encoding `GNS2`, decoding, and stepping 4 more ticks:

```text
GNS2_BYTES=296
TICK2_HASH_LIVE=03fc5cf63cbc46d0 TICK2_HASH_RESTORED=03fc5cf63cbc46d0
CONFIG_BEFORE=juvenile:2,elder:4,max_age:6,repro_e:1000000,sexual:false
CONFIG_AFTER=juvenile:8,elder:55,max_age:80,repro_e:140,sexual:true
TICK6_LIVE_COUNT=0 TICK6_RESTORED_COUNT=2
PR113_GNS2_CONTINUATION_GAP_REPRODUCED=true
WITH_LEGACY_EXIT_CODE=0
```

**Root Cause:** `GNS2` matches `state_hash()` immediately on decode, but silently drops custom `GenesisConfig` parameters (reverting to default lifecycle thresholds `8/55/80/140/true`). By tick 6, the live population dies of old age (`0`) while the restored runtime survives and reproduces (`2`).

**Recommended Upstream Engine Fix:**
Serialize the full `GenesisConfig` struct (lifecycle thresholds, reproduction energy, sexual reproduction flag, adaptation mode) in `GNS2` v2 with explicit version checking and reject unknown flags.

**Pantheon Policy:** `GNS2` persistence is **NOT enabled** in `DEMIURGE`. Operation Pantheon uses its own bit-exact `DMCV` v1 / `DME4` codec for `LogosController` persistence and maintains a verified conventional decision-making fallback.

---

## 2. AION / NOOSPHERE Subsystem Evaluation

Executed out-of-tree in `--release` (`SUBSYSTEM_EVAL_EXIT_CODE=0`):

| Subsystem | Measured Host Result | Pantheon Decision |
|---|---|---|
| **CORTEX** | `64` agents × `100` rounds = `5,506 µs` (`860 ns/infer`), `33,196 B` runtime, `hidden=6` | Reference validated; Pantheon uses compact integer **Q8 `LogosController`** aligned with Aliyah's `ANTHROPOS` for deterministic integer replay across platforms without float variance. |
| **MNEMOSYNE** | `compact_caps=4/bank`, `transfer_in_range=true`, `transfer_out_of_range=false` | Design adopted verbatim via 6-bank `CitizenMemoryBank` in `hominis.rs` with strict per-citizen locality. |
| **HEREDITAS** | `deterministic_eq=true`, `child=[40, 90, 80, 60, 75, 50]`, `inherited_mask=0x18`, `eff_mut=0x0` | Concept mirrored via integer `HeritableTraits::recombine` + `OutputAlleles` on birth. |
| **HYPERION** | `items=1024`, `workers_1_eq_4=true` | Ready for future multi-region worker sharding once Aliyah's `SurfaceRegistry` lands. |
| **CHRONOS** | `chr1_bytes=212`, `tracked_bytes=400`, `named=1`, `hash_eq=true` | Architectural alignment documented for future multi-frequency regional ticks; unloaded regions are never faked. |
| **AEGIS Governor** | `Efficiency` (`2w/24MB/512p`), `Balanced` (`4w/64MB/2048p`), `Performance` (`8w/128MB/4096p`), `Overdrive` (`16w/256MB/8192p`) | Directly mirrored in `titanheart_budget::RenderProfile` (`1024/2048/3072/4096` foreground quads). |
| **ORACLE** | `json_bytes=1033`, `present_fps_marked_unavailable=true` | Telemetry honesty rule enforced across all Pantheon reports (physical Android FPS/battery/thermals remain **`UNMEASURED`**). |
