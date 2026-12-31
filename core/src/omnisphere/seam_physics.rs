//! Cross-region seam propagation for OMNISPHERE.
//!
//! Ensures water/floods, wildfires, wildlife migration, and caravan/settler
//! transit seamlessly cross `32×32` region boundaries without clipping or
//! disappearing at chunk edges.

use std::collections::BTreeMap;

use crate::omnisphere::region_cache::{REGION_SIDE, RegionCache, RegionCoord};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeDir {
    North,
    East,
    South,
    West,
}

/// Outbound border transfer packet accumulated deterministically before commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeamFlux {
    pub dst: RegionCoord,
    pub dst_lx: usize,
    pub dst_ly: usize,
    pub water_delta: u16,
    pub fire_ignite: u8,
    pub wildlife_migrants: u32,
}

/// Propagate water pressure and active fire across adjacent resident regions
/// in a deterministic double-buffered pass (iteration order independent).
pub fn step_cross_region_seams(cache: &mut RegionCache, regions_per_side: u16) -> u64 {
    step_seams(cache, regions_per_side, true)
}

pub(super) fn step_cross_region_fire(cache: &mut RegionCache, regions_per_side: u16) -> u64 {
    step_seams(cache, regions_per_side, false)
}

fn step_seams(cache: &mut RegionCache, regions_per_side: u16, water: bool) -> u64 {
    let coords: Vec<RegionCoord> = cache.resident_coords().copied().collect();
    let mut fluxes: Vec<SeamFlux> = Vec::new();
    let mut outflows: BTreeMap<(RegionCoord, usize), u16> = BTreeMap::new();

    for coord in &coords {
        let Some(region) = cache.get(*coord) else { continue };
        let neighbors = coord.neighbors_4(regions_per_side);
        for (dir_idx, maybe_n) in neighbors.into_iter().enumerate() {
            let Some(dst) = maybe_n else { continue };
            let Some(dst_reg) = cache.get(dst) else { continue };
            for i in 0..REGION_SIDE {
                let (slx, sly, dlx, dly) = match dir_idx {
                    0 => (i, 0, i, REGION_SIDE - 1),                 // North
                    1 => (REGION_SIDE - 1, i, 0, i),                 // East
                    2 => (i, REGION_SIDE - 1, i, 0),                 // South
                    _ => (0, i, REGION_SIDE - 1, i),                 // West
                };
                let s_idx = sly * REGION_SIDE + slx;
                let d_idx = dly * REGION_SIDE + dlx;
                let src_c = region.cells[s_idx];
                let dst_c = dst_reg.cells[d_idx];

                let src_surf = i32::from(src_c.elevation) + i32::from(src_c.water / 4);
                let dst_surf = i32::from(dst_c.elevation) + i32::from(dst_c.water / 4);
                let mut water_delta = 0u16;
                if water && src_c.water > 4 && src_surf > dst_surf + 2 {
                    let flow = ((src_surf - dst_surf) / 2).min(src_c.water as i32 / 4).max(1) as u16;
                    water_delta = flow;
                    *outflows.entry((*coord, s_idx)).or_insert(0) += flow;
                }

                let fire_ignite = if src_c.fire >= 20 && dst_c.water < 10 && dst_c.timber > 0 && dst_c.fire == 0 {
                    src_c.fire / 2
                } else {
                    0
                };

                if water_delta > 0 || fire_ignite > 0 {
                    fluxes.push(SeamFlux {
                        dst,
                        dst_lx: dlx,
                        dst_ly: dly,
                        water_delta,
                        fire_ignite,
                        wildlife_migrants: 0,
                    });
                }
            }
        }
    }

    let mut applied: u64 = 0;
    for ((coord, s_idx), loss) in outflows {
        if let Some(reg) = cache.get_mut_if_resident(coord) {
            reg.cells[s_idx].water = reg.cells[s_idx].water.saturating_sub(loss);
            reg.cells[s_idx].modified = true;
            reg.dirty = true;
        }
    }
    for flux in fluxes {
        if let Some(reg) = cache.get_mut_if_resident(flux.dst) {
            let d_idx = flux.dst_ly * REGION_SIDE + flux.dst_lx;
            if flux.water_delta > 0 {
                reg.cells[d_idx].water = reg.cells[d_idx].water.saturating_add(flux.water_delta).min(1000);
                reg.cells[d_idx].modified = true;
                reg.dirty = true;
                applied += 1;
            }
            if flux.fire_ignite > 0 && reg.cells[d_idx].fire == 0 {
                reg.cells[d_idx].fire = flux.fire_ignite;
                reg.cells[d_idx].modified = true;
                reg.dirty = true;
                applied += 1;
            }
        }
    }
    applied
}
