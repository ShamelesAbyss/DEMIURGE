# OPERATION APOTHEOSIS — Grand Trials Benchmarks

**Command:** `cargo +1.100.1 run --release --locked --offline -p demiurge-core --example apotheosis_grand_trials`  
**Host Hardware:** Windows 11 x86_64, Intel Core i9-14900HX, 32 GB RAM, `rustc 1.100.1` (`--release`)  
**Physical Pixel 10 Pro Fold GPU FPS, Display Refresh & Thermals:** **`UNMEASURED`** *(no physical device attached during this session)*

## 1. OMNISPHERE Sparse World Scaling (`256²` .. `8192²`)
| Preset | Side | Regions | Resident | Tracked RAM | Stream (µs) | Tick (µs) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `TINY 256` | `256` | `64` | `24` | `338.7 KB` | `35,404` | `272` |
| `SMALL 512` | `512` | `256` | `24` | `338.7 KB` | `34,780` | `224` |
| `MEDIUM 1024` | `1024` | `1,024` | `24` | `338.7 KB` | `34,126` | `220` |
| `LARGE 2048` | `2048` | `4,096` | `24` | `338.7 KB` | `35,055` | `249` |
| `HUGE 4096` | `4096` | `16,384` | `24` | `338.7 KB` | `34,316` | `231` |
| `TITANIC 8192` | `8192` | `65,536` | `24` | `338.7 KB` | `34,042` | `231` |

*Key Result:* Constant `O(1)` memory footprint (`338.7 KB`) and constant `~231 µs` tick time even at `8192×8192` (`67.1M` addressable tiles).

## 2. BIOSPHERE 16-Species Ecosystem Scaling
| Population | Alive After 20 Ticks | p50 (µs) | p95 (µs) | p99 (µs) |
| ---: | ---: | ---: | ---: | ---: |
| `100` | `100` | `13` | `29` | `29` |
| `500` | `499` | `244` | `260` | `260` |
| `1,000` | `1,000` | `957` | `979` | `979` |
| `2,000` | `1,997` | `3,682` | `3,725` | `3,725` |
| `4,000` | `3,999` | `14,823` | `15,244` | `15,244` |

## 3. ANTHROPOS Neural Learning & `BRN1`/`MNM1` Persistence
- 20 full `CORTEX` forward + Hebbian backward steps: **`136 µs`**
- Confirmed learning events: **`20`**, `weight_delta_l1 = 70.6754`
- Live `MNEMOSYNE` records persisted: **`5`** (`compact` bounded budget)
- Encoded `ANT1` (`BRN1` + `MNM1`) payload size: **`1,827 bytes`**

## 4. 1,000-Tick Endurance Soak + `DME5` Save/Reload + Corruption Injection
- Events: `MeteorShower` (tick 250), `DME5` export + bit-flip corruption rejection + full reload (tick 500), `AegisBlessing` (tick 700)
- Continuous 1,000-tick run: **`92 ms`**
- Run with mid-soak `DME5` save/reload + corruption test: **`104 ms`**
- Portable `DME5` bundle size: **`102,476 bytes`**
- Deterministic replay hash match (`soak_with_dme5 == soak_continuous`): **`true`**
