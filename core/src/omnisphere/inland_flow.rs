//! Bounded, resident-only inland water transport for the Living Kingdoms.
//! No new persistence fields or runtime dependency. Marine/ice/lava basins
//! are closed boundaries here, as are archived regions.

use std::collections::BTreeMap;

use crate::cosmogenesis::{BiomeKind, WorldGenSettings, sample_tile};

use super::InlandCascade;
use super::region_cache::{REGION_CELLS, REGION_SIDE, RegionCache, RegionCell, RegionCoord};

const MAX_SOURCES: usize = 192;
const MAX_SAMPLE_CELLS: usize = REGION_CELLS * 48;
const MAX_CELL_WATER: u16 = 1000;
const MAX_CASCADES: usize = 96;
const MAX_EDGE_FLOW: u16 = 16;
const MAX_SOURCE_FLOW: u16 = 28;
const DIRS: [(i16, i16); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

type Tile = (u16, u16);

#[derive(Debug, Default)]
pub(super) struct InlandFlux {
    pub transfers: u64,
    pub seam_transfers: u64,
}

#[derive(Clone, Copy, Default)]
struct Reservation {
    incoming: u16,
    outgoing: u16,
}

fn head(c: RegionCell) -> i32 {
    i32::from(c.elevation) + i32::from(c.water / 4)
}

/// Baseline shoreline sampling is needed only for the few candidates that can
/// actually move water. A carved new Shallows tile stays an inland channel,
/// but painting a native coast does not make the original reservoir eligible.
fn eligible(
    cache: &mut BTreeMap<Tile, bool>,
    settings: &WorldGenSettings,
    tile: Tile,
    cell: RegionCell,
) -> bool {
    if cell.lava != 0 || matches!(cell.biome, BiomeKind::DeepOcean | BiomeKind::FrozenLake) {
        return false;
    }
    if cell.biome == BiomeKind::Shallows && !cell.modified {
        return false;
    }
    *cache.entry(tile).or_insert_with(|| {
        !matches!(sample_tile(settings, tile.0, tile.1).biome,
            BiomeKind::DeepOcean | BiomeKind::Shallows | BiomeKind::FrozenLake)
    })
}

pub(super) fn step(cache: &mut RegionCache, settings: &WorldGenSettings, tick: u64, cascades: &mut Vec<InlandCascade>) -> InlandFlux {
    let coords: Vec<_> = cache.resident_coords().copied().collect();
    let count = coords.len() * REGION_CELLS;
    if count == 0 {
        return InlandFlux::default();
    }

    let mut result = InlandFlux::default();
    let mut reserved = BTreeMap::<Tile, Reservation>::new();
    let mut eligible_tiles = BTreeMap::new();
    let mut examined_sources = 0;
    {
        let live = |(x, y)| cache.get(RegionCoord::from_tile(x, y))
            .map(|r| r.cells[RegionCoord::local_index(x, y)]);
        // Rotate the start independently of access order, so the source limit
        // doesn't permanently favor low-coordinate regions. No runtime cursor
        // needs to be serialized: tick is already part of DME5.
        let start = (tick.wrapping_mul(1543) % count as u64) as usize;
        for n in 0..count.min(MAX_SAMPLE_CELLS) {
            let scan = (start + n) % count;
            let coord = coords[scan / REGION_CELLS];
            let i = scan % REGION_CELLS;
            let (ox, oy) = coord.origin_tile();
            let from = (ox + (i % REGION_SIDE) as u16, oy + (i / REGION_SIDE) as u16);
            let Some(source) = live(from) else { continue; };
            if !source.modified || source.water <= 1 || source.lava != 0
                || matches!(source.biome, BiomeKind::DeepOcean | BiomeKind::FrozenLake)
            {
                continue;
            }
            if examined_sources == MAX_SOURCES {
                break;
            }
            examined_sources += 1;
            if !eligible(&mut eligible_tiles, settings, from, source) {
                continue;
            }
            let source_head = head(source);
            let mut available = (source.water / 3).clamp(1, MAX_SOURCE_FLOW);
            // All offers use the input snapshot, so newly received water does
            // not flow onward until another tick. Cap the amount at the
            // destination using incoming reservation (never assumed outflow).
            let tie = ((u64::from(from.0) ^ u64::from(from.1) ^ tick) & 3) as usize;
            let mut reachable = [(i32::MAX, 0u8, (0, 0), RegionCell::default()); 4];
            for (r, &dir) in DIRS.iter().cycle().skip(tie).take(4).enumerate() {
                let (Some(x), Some(y)) =
                    (from.0.checked_add_signed(dir.0), from.1.checked_add_signed(dir.1))
                else { continue; };
                let dest = (x, y);
                let Some(target) = live(dest) else { continue; };
                let h = head(target);
                if target.water >= MAX_CELL_WATER || source_head <= h + 2
                    || !eligible(&mut eligible_tiles, settings, dest, target)
                {
                    continue;
                }
                reachable[r] = (h, r as u8, dest, target);
            }
            reachable.sort_unstable_by_key(|x| (x.0, x.1));
            for (target_head, _, dest, target) in reachable {
                if available == 0 || target_head == i32::MAX {
                    break;
                }
                let destination = reserved.entry(dest).or_default();
                let room = MAX_CELL_WATER - target.water - destination.incoming;
                let desired = ((source_head - target_head) / 2) as u16;
                let amount = desired.min(MAX_EDGE_FLOW).min(available).min(room);
                if amount == 0 {
                    continue;
                }
                destination.incoming += amount;
                reserved.entry(from).or_default().outgoing += amount;
                available -= amount;
                result.transfers += 1;
                // Evidence is added after both reservations succeed, from
                // the same input snapshot as the real transfer. The cap can
                // drop visual evidence only; it never changes water flow.
                let drop = i32::from(source.elevation) - i32::from(target.elevation);
                if cascades.len() < MAX_CASCADES && (7..=20).contains(&drop)
                    && source_head - target_head >= 5
                {
                    cascades.push(InlandCascade { from, to: dest, amount });
                }
                if coord != RegionCoord::from_tile(dest.0, dest.1) {
                    result.seam_transfers += 1;
                }
            }
        }
    }

    // Both sides commit from the same base state. Do not refresh access/LRU
    // while writing environmental state: this is not camera or player access.
    let mut by_region = BTreeMap::<RegionCoord, Vec<(usize, Reservation)>>::new();
    for ((x, y), edit) in reserved {
        if edit.outgoing != edit.incoming {
            by_region.entry(RegionCoord::from_tile(x, y)).or_default()
                .push((RegionCoord::local_index(x, y), edit));
        }
    }
    for (coord, region) in cache.iter_resident_mut() {
        let Some(changes) = by_region.remove(coord) else { continue; };
        for (i, edit) in changes {
            let cell = &mut region.cells[i];
            cell.water = cell.water - edit.outgoing + edit.incoming;
            cell.modified = true;
        }
        region.dirty = true;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biosphere::BiosphereEcosystem,
        divinity::{BrushSize, PowerId, PowerIntensity, cast_power},
        omnisphere::OmnisphereWorld,
    };

    fn lane_world() -> (OmnisphereWorld, u16, u16) {
        let mut world = OmnisphereWorld::new(WorldGenSettings::default(), 8);
        let dry = |x, y| {
            !matches!(sample_tile(&world.settings, x, y).biome,
                BiomeKind::DeepOcean | BiomeKind::Shallows | BiomeKind::FrozenLake)
        };
        // Find real inland generated ground across a 32-tile resident seam.
        let (seam, y) = (32..world.side() - 3).step_by(32)
            .flat_map(|seam| (1..world.side() - 1).map(move |y| (seam, y)))
            .find(|&(seam, y)| y % 32 != 0 && y % 32 != 31
                && (seam - 2..=seam + 2).all(|x| dry(x, y)))
            .expect("default seed contains an inland route across a resident seam");
        for cy in (y - 1)..=(y + 1) {
            for x in seam - 3..=seam + 3 {
                let cell = world.cell_mut(x, cy).unwrap();
                *cell = RegionCell {
                    biome: BiomeKind::Grassland,
                    elevation: 250, // dry ridges isolate the lane
                    modified: true,
                    ..RegionCell::default()
                };
            }
        }
        for (x, elevation) in [(seam - 2, 120), (seam - 1, 100), (seam, 80), (seam + 1, 62), (seam + 2, 45)] {
            world.cell_mut(x, y).unwrap().elevation = elevation;
        }
        (world, seam, y)
    }

    fn water(world: &OmnisphereWorld, x: u16, y: u16) -> u16 {
        world.sample_or_cached(x, y).unwrap().water
    }

    fn resident_water(world: &OmnisphereWorld) -> u64 {
        world.cache.iter_resident().flat_map(|(_, r)| r.cells.iter())
            .map(|c| u64::from(c.water)).sum()
    }

    #[test]
    fn accepted_cascade_is_exact_ephemeral_and_never_a_two_hop_tick() {
        let (mut world, seam, y) = lane_world();
        world.cell_mut(seam - 2, y).unwrap().water = 140;
        let initial = resident_water(&world);
        let lru = |world: &OmnisphereWorld| world.cache.iter_resident()
            .map(|(coord, region)| (*coord,region.last_access_seq)).collect::<Vec<_>>();
        world.step_tick_with_inland_flow(None);
        let order = lru(&world);
        let expected = InlandCascade { from: (seam - 2,y), to: (seam - 1,y), amount: 16 };
        assert_eq!(world.last_inland_cascades(), &[expected]);
        assert_eq!(water(&world,seam-2,y), 140 - expected.amount);
        assert_eq!(water(&world,seam-1,y), expected.amount);
        assert_eq!(water(&world,seam,y), 0);
        assert_eq!(resident_water(&world), initial);
        assert_eq!(lru(&world), order);

        let persisted = world.export_dme5(vec![],vec![]).unwrap();
        let (mut reopened, _, _) = OmnisphereWorld::import_dme5(&persisted,8).unwrap();
        assert!(reopened.last_inland_cascades().is_empty());
        for coord in world.cache.resident_coords() {
            reopened.cache.ensure_resident(&reopened.settings,*coord);
        }
        assert!(reopened.last_inland_cascades().is_empty());
        assert_eq!(world.state_hash(), reopened.state_hash());
        assert_eq!(persisted, reopened.export_dme5(vec![],vec![]).unwrap());
        world.step_tick_with_inland_flow(None);
        reopened.step_tick_with_inland_flow(None);
        assert_eq!(world.last_inland_cascades(), reopened.last_inland_cascades());
        assert!(reopened.last_inland_cascades().iter().any(|edge| edge.from == (seam-1,y)
            && edge.to == (seam,y) && edge.amount == water(&reopened,seam,y)));
        world.step_tick(None);
        assert!(world.last_inland_cascades().is_empty());
    }

    #[test]
    fn sculpted_water_advances_interior_and_seam_then_reopens_exactly() {
        let (mut world, seam, y) = lane_world();
        let mut ecosystem = BiosphereEcosystem::new(world.settings.seed, world.side(), 8);
        let effect = cast_power(PowerId::SculptRiver, &mut world, &mut ecosystem, seam - 2, y,
            BrushSize::Single, PowerIntensity::Gentle);
        assert_eq!(effect.tiles_changed, 1);
        assert_eq!(water(&world, seam - 2, y), 140);
        let initial = resident_water(&world);
        world.step_tick_with_inland_flow(None);
        assert!(water(&world, seam - 1, y) > 0);
        assert_eq!(water(&world, seam, y), 0, "snapshot prevents a two-hop tick");
        assert_eq!(resident_water(&world), initial);
        let first_checkpoint = world.export_dme5(vec![], vec![]).unwrap();
        let (mut reopened, _, _) = OmnisphereWorld::import_dme5(&first_checkpoint, 8).unwrap();
        for coord in world.cache.resident_coords() {
            reopened.cache.ensure_resident(&reopened.settings, *coord);
        }
        for _ in 0..5 {
            world.step_tick_with_inland_flow(None);
            reopened.step_tick_with_inland_flow(None);
            assert_eq!(resident_water(&world), initial);
            assert_eq!(resident_water(&reopened), initial);
            assert_eq!(world.export_dme5(vec![], vec![]).unwrap(), reopened.export_dme5(vec![], vec![]).unwrap());
        }
        assert!(water(&world, seam, y) > 0);
        assert!(water(&world, seam + 1, y) > 0);
        assert!(world.seam_transfers > 0);
        let dst = RegionCoord::from_tile(seam, y);
        let expected = world.cache.get(dst).unwrap().cells.iter().map(|c| u32::from(c.water)).sum::<u32>();
        assert_eq!(world.region_summary(dst).unwrap().total_water, expected);
    }

    #[test]
    fn near_capacity_multi_source_writes_reserve_the_last_two_units() {
        let (mut world, seam, y) = lane_world();
        for x in [seam - 1, seam + 1] {
            let c = world.cell_mut(x, y).unwrap();
            c.water = 400;
            c.elevation = 240;
        }
        let center = world.cell_mut(seam, y).unwrap();
        center.elevation = 0;
        center.water = 998;
        let initial = resident_water(&world);
        world.step_tick_with_inland_flow(None);
        assert_eq!(resident_water(&world), initial);
        assert_eq!(water(&world, seam, y), 1000);
        assert!(world.cache.iter_resident().all(|(_, r)| r.cells.iter().all(|c| c.water <= 1000)));
    }

    #[test]
    fn expired_residency_and_seeded_coasts_are_closed() {
        let (mut world, seam, y) = lane_world();
        let ocean = (0..world.side()).flat_map(|x| (0..world.side()).map(move |y| (x, y)))
            .find(|&(x, y)| matches!(sample_tile(&world.settings, x, y).biome,
                BiomeKind::DeepOcean | BiomeKind::Shallows)).expect("default seed contains coast");
        // Even if a prior player edit painted the ocean floor as land,
        // generator baseline protection keeps its original reservoir stable.
        let marine = world.cell_mut(ocean.0, ocean.1).unwrap();
        marine.biome = BiomeKind::Grassland;
        marine.water = 600;
        marine.elevation = u8::MAX;
        world.step_tick_with_inland_flow(None);
        assert_eq!(water(&world, ocean.0, ocean.1), 600);

        // Clear egress except the neighboring chunk, then cold reopen
        // just the source region. An archived region is
        // not a solver neighbor and must not be loaded by the inland pass.
        for (x, cy) in [(seam - 2, y), (seam - 1, y - 1), (seam - 1, y + 1)] {
            world.cell_mut(x, cy).unwrap().elevation = u8::MAX;
        }
        let source = world.cell_mut(seam - 1, y).unwrap();
        source.elevation = 115;
        source.water = 120;
        let src_coord = RegionCoord::from_tile(seam - 1, y);
        let dst_coord = RegionCoord::from_tile(seam, y);
        let saved = world.export_dme5(vec![], vec![]).unwrap();
        let (mut world, _, _) = OmnisphereWorld::import_dme5(&saved, 8).unwrap();
        world.cache.ensure_resident(&world.settings, src_coord);
        assert!(world.cache.archived_dirty.contains_key(&dst_coord));
        assert!(world.cache.get(src_coord).is_some());
        assert!(world.cache.get(dst_coord).is_none());
        let before_dst = world.sample_or_cached(seam, y).unwrap();
        world.step_tick_with_inland_flow(None);
        assert_eq!(water(&world, seam - 1, y), 120);
        assert_eq!(world.sample_or_cached(seam, y).unwrap(), before_dst);
        assert!(world.cache.get(dst_coord).is_none());
    }
}
