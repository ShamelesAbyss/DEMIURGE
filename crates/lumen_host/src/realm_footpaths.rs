//! Read-only marks from recorded civilization traffic and completed roads.
//! The ledger does not record edges or wildlife movement; do not infer either.
use demiurge_core::{
    civilization::{CivilizationState, architekton::{BuildingKind, BuildingStage}},
    omnisphere::OmnisphereWorld,
};

const MAX_QUADS: usize = 128;
const MAX_CELLS: usize = 20_000;

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_footpaths(
    world: &OmnisphereWorld,
    civilization: &CivilizationState,
    cols: usize,
    rows: usize,
    start: [usize; 2],
    origin: [f32; 2],
    cell_px: f32,
    stride: usize,
    floats: &mut Vec<f32>,
    flags: &mut Vec<i32>,
) -> usize {
    let side = usize::from(world.side());
    let [sx, sy] = start;
    if stride != 1 || !(8.0..=2048.0).contains(&cell_px)
        || !origin.iter().all(|v| v.is_finite() && v.abs() < 1.0e7)
        || !matches!(cols.checked_mul(rows), Some(1..=MAX_CELLS))
        || !matches!(sx.checked_add(cols), Some(end) if end <= side)
        || !matches!(sy.checked_add(rows), Some(end) if end <= side)
        || flags.len().checked_mul(16) != Some(floats.len())
    {
        return 0;
    }

    let dry = |x, y| world.sample_or_cached(x, y).is_some_and(|cell|
        cell.water <= 4 && !cell.biome.is_water() && cell.lava == 0 && cell.fire == 0);
    let mut drawn_roads = std::collections::BTreeSet::new();
    let fade = ((cell_px - 8.0) / 16.0).clamp(0.25, 1.0);
    let mut emitted = 0;
    let mut push = |x: u16, y: u16, kind: Mark| {
        let (px, py) = (
            origin[0] + (usize::from(x) - sx) as f32 * cell_px,
            origin[1] + (usize::from(y) - sy) as f32 * cell_px,
        );
        let (half_w, half_h, top, bottom, opacity) = match kind {
            Mark::Stone => (0.34, 0.17, [0.57, 0.51, 0.40], [0.31, 0.28, 0.22], 0.46),
            Mark::Compacted => (0.28, 0.13, [0.51, 0.35, 0.20], [0.25, 0.16, 0.08], 0.32),
            Mark::Worn => (0.22, 0.10, [0.53, 0.37, 0.22], [0.30, 0.20, 0.12], 0.23),
            Mark::Trace => (0.13, 0.055, [0.54, 0.40, 0.26], [0.34, 0.24, 0.14], 0.16),
        };
        let a = opacity * fade;
        floats.extend_from_slice(&[
            px + (0.5 - half_w) * cell_px, py + (0.62 - half_h) * cell_px,
            px + (0.5 + half_w) * cell_px, py + (0.62 + half_h) * cell_px,
            0.0, 0.0, 1.0, 1.0, top[0], top[1], top[2], a, bottom[0], bottom[1], bottom[2], a,
        ]);
        flags.push(0);
    };

    // Give real infrastructure priority over accumulated wear. Tiles with
    // multiple records consume one quad; never connect their centers.
    for b in &civilization.buildings {
        if b.kind == BuildingKind::Road && b.stage == BuildingStage::Complete && b.hp > 0
            && (sx..sx + cols).contains(&usize::from(b.x))
            && (sy..sy + rows).contains(&usize::from(b.y))
            && dry(b.x, b.y) && drawn_roads.insert((b.x, b.y))
        {
            push(b.x, b.y, Mark::Stone);
            emitted += 1;
            if emitted == MAX_QUADS { return emitted; }
        }
    }
    for y in sy..sy + rows {
        for x in sx..sx + cols {
            let (x, y) = (x as u16, y as u16);
            let wear = civilization.ledger.get(x, y).map_or(0, |s| s.traffic_wear);
            let kind = match wear {
                0 => continue,
                1 => Mark::Trace,
                2..=7 => Mark::Worn,
                _ => Mark::Compacted,
            };
            if !drawn_roads.contains(&(x, y)) && dry(x, y) {
                push(x, y, kind);
                emitted += 1;
                if emitted == MAX_QUADS { return emitted; }
            }
        }
    }
    emitted
}

enum Mark { Stone, Compacted, Worn, Trace }

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::{
        biosphere::BiosphereEcosystem,
        divinity::{BrushSize, PowerId, PowerIntensity, cast_power},
        living_kingdoms::{LivingKingdoms, river_scenario as river},
    };

    fn mark(world: &OmnisphereWorld, kingdoms: &LivingKingdoms, stride: usize) -> Vec<f32> {
        let mut floats = Vec::new();
        let mut flags = Vec::new();
        let (x, y) = river::CROSSING;
        let n = emit_footpaths(world, kingdoms.civilization(), 1, 1,
            [usize::from(x), usize::from(y)], [0.0; 2], 24.0, stride, &mut floats, &mut flags);
        assert_eq!(flags, vec![0; n]);
        assert_eq!(floats.len(), n * 16);
        floats
    }

    #[test]
    fn completed_roads_have_priority_and_respect_cap_and_hazards() {
        use demiurge_core::{
            civilization::{architekton::BuildingRecord, ids::{BuildingId, SettlementId}},
            cosmogenesis::BiomeKind,
        };
        let (mut world, kingdoms) = river::build().unwrap();
        let mut civ = kingdoms.civilization().clone();
        civ.buildings.clear();
        for x in 0..131 {
            let cell = world.cell_mut(x, 0).unwrap();
            cell.biome = BiomeKind::Grassland;
            cell.water = 0;
            cell.fire = u8::from(x == 1);
            cell.lava = 0;
            civ.buildings.push(if x == 0 {
                BuildingRecord::new_site(BuildingId(x.into()), SettlementId(0), BuildingKind::Road, x, 0)
            } else {
                BuildingRecord::new_complete(BuildingId(x.into()), SettlementId(0), BuildingKind::Road, x, 0)
            });
        }
        let mut floats = Vec::new();
        let mut flags = Vec::new();
        assert_eq!(emit_footpaths(&world, &civ, 131, 1, [0; 2], [0.0; 2], 16.0, 1,
            &mut floats, &mut flags), MAX_QUADS);
        assert_eq!(flags.len(), MAX_QUADS);
        assert_eq!(floats.len(), MAX_QUADS * 16);
        assert_eq!(floats[8], 0.57);
        assert!(floats[0] > 2.0 * 16.0 && floats[0] < 3.0 * 16.0);
    }

    #[test]
    fn real_caravan_wear_is_dry_only_and_matches_cold_reopen() {
        let (mut world, mut kingdoms) = river::build().unwrap();
        let mut wildlife = BiosphereEcosystem::new(river::SEED, world.side(), 16);
        let (x, y) = river::CROSSING;
        assert!(mark(&world, &kingdoms, 1).is_empty());
        for _ in 0..20 {
            kingdoms.refresh_residency(&mut world);
            world.step_tick(None);
            kingdoms.step(&mut world, &wildlife);
            if kingdoms.civilization().ledger.get(x, y).is_some_and(|s| s.traffic_wear > 0) {
                break;
            }
        }
        let dry_mark = mark(&world, &kingdoms, 1);
        assert_eq!(dry_mark.len(), 16);
        assert!(mark(&world, &kingdoms, 2).is_empty());
        let save = world.export_dme5(kingdoms.encode_checkpoint(), Vec::new()).unwrap();
        let (cold, bytes, _) = OmnisphereWorld::import_dme5(&save, 48).unwrap();
        let cold_kingdoms = LivingKingdoms::decode_checkpoint(&bytes, river::SEED, cold.side()).unwrap();
        assert_eq!(mark(&cold, &cold_kingdoms, 1), dry_mark);
        assert_eq!(world.export_dme5(kingdoms.encode_checkpoint(), Vec::new()).unwrap(), save);

        let cast = |power, world: &mut OmnisphereWorld, wildlife: &mut BiosphereEcosystem| {
            assert_eq!(cast_power(power, world, wildlife, x, y, BrushSize::Single,
                PowerIntensity::Standard).tiles_changed, 1);
        };
        let ledger = kingdoms.encode_checkpoint();
        cast(PowerId::Flood, &mut world, &mut wildlife);
        assert!(mark(&world, &kingdoms, 1).is_empty());
        for _ in 0..4 { cast(PowerId::Drought, &mut world, &mut wildlife); }
        assert_eq!(mark(&world, &kingdoms, 1), dry_mark);
        assert_eq!(kingdoms.encode_checkpoint(), ledger);
    }
}
