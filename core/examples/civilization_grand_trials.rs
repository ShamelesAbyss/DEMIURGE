//! CIVILIZATION GRAND TRIALS — Repeatable Operation Pantheon benchmark suite
//! across 10, 100, 500, 1,000, 5,000, and 10,000 inhabitants.
//!
//! Run in release mode:
//!   `cargo run --release --locked --offline -p demiurge-core --example civilization_grand_trials`
//!
//! Physical Android GPU/panel FPS, battery drain, and thermal metrics are
//! explicitly reported as UNMEASURED pending genuine device testing.

use std::time::Instant;

use demiurge_core::biome_field::Biome;
use demiurge_core::civilization::CivilizationState;
use demiurge_core::civilization::codec::{self, MAX_DMCV_BYTES};
use demiurge_core::civilization::hominis::{HeritableTraits, Inhabitant, Occupation};
use demiurge_core::civilization::surface_access::{MultiRegionSurface, SingleRegionSurface, WorldSurfaceAccess};
use demiurge_core::surface_region::{SurfaceInput, SurfaceRegion};
use demiurge_core::terrain_edits::TerrainEdits;

struct TierResult {
    target_pop: usize,
    actual_pop: usize,
    settlements: usize,
    loaded_regions: usize,
    ticks_run: usize,
    mean_us: f64,
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    ticks_per_sec: f64,
    approx_mem_kb: usize,
    conserved: bool,
    dmcv_bytes: Option<usize>,
    restore_us: Option<u64>,
    replay_exact: Option<bool>,
}

fn build_regions(seed: u64, grid_side: usize) -> (TerrainEdits, Vec<SurfaceRegion>) {
    let base_x = 64u16;
    let base_y = 64u16;
    let mut regions = Vec::with_capacity(grid_side * grid_side);
    let mut first_terrain = None;
    for ry in 0..grid_side {
        for rx in 0..grid_side {
            let mut local_terrain = TerrainEdits::new(seed);
            let ox = base_x + (rx as u16) * 32;
            let oy = base_y + (ry as u16) * 32;
            // Paint two 16×32 strips so each stroke stays under MAX_BRUSH_TILES (625)
            // and each region stays well within TerrainEdits' per-world edit cap.
            local_terrain.paint((oy..oy + 16).flat_map(|y| (ox..ox + 32).map(move |x| (x, y))), Biome::Grass).unwrap();
            local_terrain.paint((oy + 16..oy + 32).flat_map(|y| (ox..ox + 32).map(move |x| (x, y))), Biome::Forest).unwrap();
            local_terrain.paint((oy..oy + 4).flat_map(|y| (ox..ox + 8).map(move |x| (x, y))), Biome::Hills).unwrap();
            let reg = SurfaceRegion::new(&local_terrain, ox + 16, oy + 16).unwrap();
            regions.push(reg);
            if first_terrain.is_none() {
                first_terrain = Some(local_terrain);
            }
        }
    }
    (first_terrain.unwrap_or_else(|| TerrainEdits::new(seed)), regions)
}

fn percentile(sorted: &[u64], pct: usize) -> u64 {
    if sorted.is_empty() { return 0; }
    let idx = ((sorted.len() - 1) * pct) / 100;
    sorted[idx]
}

fn approx_memory_bytes(civ: &CivilizationState) -> usize {
    civ.polis.len() * core::mem::size_of::<demiurge_core::civilization::polis::SettlementState>()
        + civ.buildings.capacity() * core::mem::size_of::<demiurge_core::civilization::architekton::BuildingRecord>()
        + civ.inhabitants.capacity() * core::mem::size_of::<Inhabitant>()
        + civ.polities.capacity() * core::mem::size_of::<demiurge_core::civilization::imperium::PolityRecord>()
        + civ.territory.len() * 24
        + civ.ledger.len() * 32
        + civ.chronicle.total_len() * core::mem::size_of::<demiurge_core::civilization::memoria::HistoricalEvent>()
}

fn run_tier(target_pop: usize, ticks: usize) -> TierResult {
    let seed = 4507u64;
    let settlements = match target_pop {
        10 => 1,
        100 => 4,
        500 => 12,
        1_000 => 16,
        5_000 => 25,
        _ => 36,
    };
    let grid_side = match target_pop {
        10 => 1,
        100 => 2,
        500 => 3,
        1_000 => 4,
        5_000 => 5,
        _ => 6,
    };
    let (_terrain, regions) = build_regions(seed, grid_side);
    let surface = MultiRegionSurface::new(seed, 0, &regions);
    let mut civ = CivilizationState::new(seed);
    civ.neural_enabled = true;

    let per_settlement = (target_pop / settlements).max(1);
    let mut spawned = 0usize;
    for s_idx in 0..settlements {
        let reg = &regions[s_idx % regions.len()];
        let (ox, oy) = reg.origin();
        // Spread settlements across valid sub-sites inside the region.
        let slot = s_idx / regions.len();
        let sx = ox + 8 + ((slot as u16 % 2) * 14);
        let sy = oy + 8 + ((slot as u16 / 2) * 14);
        let initial = per_settlement.min(target_pop.saturating_sub(spawned)).min(16).max(1) as u16;
        if let Ok(sid) = civ.found_settlement(&surface, sx, sy, initial) {
            spawned += usize::from(initial);
            let want = if s_idx + 1 == settlements {
                target_pop.saturating_sub(spawned)
            } else {
                per_settlement.saturating_sub(usize::from(initial))
            };
            for k in 0..want {
                let cid = civ.allocate_inhabitant_id();
                let occ = Occupation::ALL[k % Occupation::ALL.len()];
                let traits = HeritableTraits::seeded(seed, cid);
                let px = sx + (k as u16 % 5).saturating_sub(2);
                let py = sy + ((k as u16 / 5) % 5).saturating_sub(2);
                civ.inhabitants.push(Inhabitant::new(seed, cid, sid, occ, px, py, traits, true));
                spawned += 1;
            }
            if let Some(st) = civ.polis.get_mut(sid) {
                st.population_count = civ.inhabitants.iter().filter(|c| c.settlement_id == sid).count() as u16;
                st.housing_capacity = st.population_count.max(16);
                st.inventory.food = u32::from(st.population_count) * 4;
                st.inventory.wood = 40;
            }
        }
    }
    let actual_pop = civ.inhabitants.len();

    let mut samples_us = Vec::with_capacity(ticks);
    for _ in 0..ticks {
        let t0 = Instant::now();
        let _ = civ.step(&surface);
        samples_us.push(t0.elapsed().as_micros() as u64);
    }
    samples_us.sort_unstable();
    let total_us: u64 = samples_us.iter().sum();
    let mean_us = total_us as f64 / ticks.max(1) as f64;
    let ticks_per_sec = if mean_us > 0.0 { 1_000_000.0 / mean_us } else { 0.0 };
    let conserved = civ.validate();
    let approx_mem_kb = approx_memory_bytes(&civ) / 1024;

    let (dmcv_bytes, restore_us, replay_exact) = match civ.to_bytes() {
        Ok(bytes) if bytes.len() <= MAX_DMCV_BYTES => {
            let t_res = Instant::now();
            let mut restored = CivilizationState::from_bytes(&bytes).expect("decode dmcv");
            let r_us = t_res.elapsed().as_micros() as u64;
            let mut live_clone = civ.clone();
            let _ = live_clone.step(&surface);
            let _ = restored.step(&surface);
            let eq = live_clone.state_hash() == restored.state_hash();
            (Some(bytes.len()), Some(r_us), Some(eq))
        }
        _ => (None, None, None),
    };

    TierResult {
        target_pop,
        actual_pop,
        settlements: civ.polis.len(),
        loaded_regions: regions.len(),
        ticks_run: ticks,
        mean_us,
        p50_us: percentile(&samples_us, 50),
        p95_us: percentile(&samples_us, 95),
        p99_us: percentile(&samples_us, 99),
        ticks_per_sec,
        approx_mem_kb,
        conserved,
        dmcv_bytes,
        restore_us,
        replay_exact,
    }
}

fn verify_unloaded_boundary() -> bool {
    let (_terrain, regions) = build_regions(4507, 1);
    let access = SingleRegionSurface::new(4507, &regions[0]);
    let (ox, oy) = regions[0].origin();
    let mut civ = CivilizationState::new(4507);
    // Place right on the eastern loaded edge (ox + 31).
    let _ = civ.found_settlement(&access, ox + 31, oy + 16, 3);
    for _ in 0..10 {
        let _ = civ.step(&access);
    }
    let no_unloaded_claims = civ.territory.iter().all(|(&(tx, ty), _)| access.is_loaded(tx, ty));
    let no_unloaded_citizens = civ.inhabitants.iter().all(|c| access.is_loaded(c.x, c.y));
    no_unloaded_claims && no_unloaded_citizens
}

fn run_endurance_and_fault_injection() -> (bool, usize, bool) {
    let (terrain, regions) = build_regions(9001, 1);
    let mut region = regions.into_iter().next().unwrap();
    let (ox, oy) = region.origin();
    let mut civ = CivilizationState::new(9001);
    civ.neural_enabled = true;
    {
        let access = SingleRegionSurface::new(9001, &region);
        let _ = civ.found_settlement(&access, ox + 8, oy + 16, 4);
        let _ = civ.found_settlement(&access, ox + 22, oy + 16, 4);
    }
    // Inject localized rain/fire disturbance mid-run and complete 500 ticks.
    for t in 0..500u64 {
        if t == 120 {
            let _ = region.inject(ox + 8, oy + 16, SurfaceInput::Water, 24);
        } else if t == 140 {
            let _ = region.drain_with_radius(ox + 8, oy + 16, 1);
        } else if t == 220 {
            let _ = region.inject(ox + 15, oy + 16, SurfaceInput::Ignite, 1);
        }
        let access = SingleRegionSurface::new(9001, &region);
        let _ = civ.step(&access);
    }
    let endurance_ok = civ.validate() && civ.chronicle.total_len() <= 512;
    let events = civ.chronicle.total_len();

    // Fault injection on encoded DMCV payload.
    let valid = civ.to_bytes().expect("valid dmcv");
    let mut flipped = valid.clone();
    flipped[valid.len() - 1] ^= 0x5a;
    let mut bad_magic = valid.clone();
    bad_magic[0] = b'X';
    let faults_rejected = codec::decode_dmcv(&valid[..valid.len() / 2]).is_err()
        && codec::decode_dmcv(&flipped).is_err()
        && codec::decode_dmcv(&bad_magic).is_err()
        && codec::decode_dmcv(&[]).is_err()
        && {
            let _ = terrain.edit_count();
            codec::decode_dmcv(&valid).is_ok()
        };
    (endurance_ok, events, faults_rejected)
}

fn main() {
    println!("=== OPERATION PANTHEON: CIVILIZATION GRAND TRIALS ===");
    println!("Host: x86_64 release | Neural: LOGOS Q8 enabled | Android FPS/Battery/Thermals: UNMEASURED\n");
    println!("| Target | Actual | Sets | Regions | Ticks | Mean us | p50 us | p95 us | p99 us | Ticks/s | Mem KB | Conserved | DMCV Bytes | Restore us | Replay |");
    println!("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|:---:|---:|---:|:---:|");

    let tiers = [
        (10, 40),
        (100, 30),
        (500, 20),
        (1_000, 15),
        (5_000, 8),
        (10_000, 5),
    ];
    let mut all_ok = true;
    for (pop, ticks) in tiers {
        let r = run_tier(pop, ticks);
        if !r.conserved || r.replay_exact == Some(false) {
            all_ok = false;
        }
        let dmcv = r.dmcv_bytes.map_or_else(|| ">460KB".to_string(), |b| b.to_string());
        let rus = r.restore_us.map_or_else(|| "N/A".to_string(), |u| u.to_string());
        let rep = match r.replay_exact {
            Some(true) => "EXACT",
            Some(false) => "DIFF!",
            None => "N/A(>460KB)",
        };
        println!(
            "| {} | {} | {} | {} | {} | {:.1} | {} | {} | {} | {:.1} | {} | {} | {} | {} | {} |",
            r.target_pop,
            r.actual_pop,
            r.settlements,
            r.loaded_regions,
            r.ticks_run,
            r.mean_us,
            r.p50_us,
            r.p95_us,
            r.p99_us,
            r.ticks_per_sec,
            r.approx_mem_kb,
            if r.conserved { "PASS" } else { "FAIL" },
            dmcv,
            rus,
            rep
        );
    }

    let boundary_ok = verify_unloaded_boundary();
    let (endurance_ok, events, faults_ok) = run_endurance_and_fault_injection();
    println!("\nUNLOADED_BOUNDARY_REFUSAL={}", if boundary_ok { "PASS" } else { "FAIL" });
    println!("ENDURANCE_500_TICKS={} (bounded_chronicle_events={events}/512)", if endurance_ok { "PASS" } else { "FAIL" });
    println!("FAULT_INJECTION_REJECTION={}", if faults_ok { "PASS" } else { "FAIL" });
    println!("PHYSICAL_ANDROID_FPS_BATTERY_THERMAL=UNMEASURED (pending physical device testing)");

    assert!(all_ok && boundary_ok && endurance_ok && faults_ok, "Grand Trials invariant failure!");
}
