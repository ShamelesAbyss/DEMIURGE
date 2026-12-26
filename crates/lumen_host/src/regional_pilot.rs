//! Experimental native camera-to-atlas adapter. Default builds do not expose it.
//! It neither owns the simulation nor enables regional saves or Android play.
use demiurge_core::{
    surface_registry::{RegionalTileSample, SurfaceRegistry},
    terrain_edits::TerrainEdits,
};
use crate::{
    climate_view::atlas_id,
    surface_overlay::{decorate_viewport, visible_tile},
    world_camera::{WorldCamera, WorldViewport},
};

/// Sample through the same native terrain display path as the single lab.
/// Active neighbours outside the view are still visible to shoreline sampling.
pub fn project(
    camera: &WorldCamera,
    width: i32,
    height: i32,
    terrain: &TerrainEdits,
    registry: &SurfaceRegistry,
) -> Option<(WorldViewport, Vec<i16>)> {
    if registry.seed() != terrain.seed() { return None; }
    let view = camera.viewport(width, height)?;
    let mut ids = Vec::with_capacity(usize::from(view.cols) * usize::from(view.rows));
    for y in view.offset_y..view.offset_y + view.rows {
        for x in view.offset_x..view.offset_x + view.cols {
            ids.push(atlas_id(terrain.biome_at(x, y)?));
        }
    }
    decorate_viewport(terrain, view, &mut ids, |x, y| {
        match registry.sample(x, y) {
            RegionalTileSample::Active { baseline, current } => visible_tile(baseline, current),
            _ => None,
        }
    });
    Some((view, ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::{biome_field::Biome, surface_dynamics::Weather, surface_region::SurfaceInput};

    type Tile = (u16, u16);

    fn sand_seam() -> (TerrainEdits, SurfaceRegistry, (Tile, Tile)) {
        (0..32u64).find_map(|seed| {
            let mut terrain = TerrainEdits::new(seed);
            for y in 0..40 { terrain.paint((0..64).map(|x| (x, y)), Biome::Sand).unwrap(); }
            let mut registry = SurfaceRegistry::new(seed);
            assert_eq!(registry.activate(&terrain, 0, 0), Ok(true));
            assert_eq!(registry.activate(&terrain, 32, 0), Ok(true));
            let seam = (1..31u16).find_map(|y| {
                [((31, y), (32, y)), ((32, y), (31, y))].into_iter().find(|&((sx, sy), (dx, dy))| {
                    let lower = registry.tile(dx, dy).unwrap().elevation;
                    registry.tile(sx, sy).unwrap().elevation > lower
                        && [(sx - 1, sy), (sx + 1, sy), (sx, sy - 1), (sx, sy + 1)].into_iter()
                            .filter(|&p| p != (dx, dy))
                            .all(|(x, y)| registry.tile(x, y).unwrap().elevation > lower)
                })
            });
            seam.map(|points| (terrain, registry, points))
        }).expect("a downhill crossing in a bounded seeded edge scan")
    }

    #[test]
    fn resident_donor_outside_real_camera_changes_the_receiving_tile() {
        let (terrain, mut registry, ((sx, sy), (dx, dy))) = sand_seam();
        let (cx, control) = if dx > sx { (dx + 5, dx + 3) } else { (dx - 4, dx - 3) };
        let mut camera = WorldCamera::centered_on(cx, dy).unwrap();
        camera.zoom_at(8.0, 160.0, 160.0, 320, 320).unwrap();
        let (view, dry) = project(&camera, 320, 320, &terrain, &registry).unwrap();
        let index = |x: u16, y: u16| {
            assert!((view.offset_x..view.offset_x + view.cols).contains(&x));
            assert!((view.offset_y..view.offset_y + view.rows).contains(&y));
            usize::from(y-view.offset_y) * usize::from(view.cols) + usize::from(x-view.offset_x)
        };
        assert!(!(view.offset_x..view.offset_x + view.cols).contains(&sx));
        let receiving = index(dx, dy);
        let control = index(control, dy);
        let sand = atlas_id(Biome::Sand);
        assert_eq!((dry[receiving], dry[control]), (sand, sand));
        assert_eq!(registry.inject(sx, sy, SurfaceInput::Water, 64).unwrap().accepted, 64);
        let checkpoint = registry.checkpoint();
        let (_, before) = project(&camera, 320, 320, &terrain, &registry).unwrap();
        assert!(crate::shoreline_atlas::is_shore(before[receiving]));
        assert_eq!(before[control], sand);
        assert_eq!(registry.tile(dx, dy).unwrap().water, 0);
        assert_eq!(registry.checkpoint(), checkpoint);

        let mut closed = SurfaceRegistry::from_checkpoint(&checkpoint).unwrap();
        assert_eq!(closed.unload(sx, sy), Ok(true));
        assert_eq!(closed.step(Weather::default()).unwrap().cross_region_water, 0);
        assert_eq!(project(&camera, 320, 320, &terrain, &closed).unwrap().1[receiving], sand);

        let report = registry.step(Weather::default()).unwrap();
        assert_eq!((report.cross_region_water, report.total.water_after), (32, 64));
        let (after_view, after) = project(&camera, 320, 320, &terrain, &registry).unwrap();
        assert_eq!(after_view, view);
        assert_eq!((after[receiving], after[control]), (atlas_id(Biome::Shallows), sand));
        let mut reopened = SurfaceRegistry::from_checkpoint(&checkpoint).unwrap();
        assert_eq!(reopened.step(Weather::default()).unwrap(), report);
        assert_eq!(project(&camera, 320, 320, &terrain, &reopened).unwrap().1, after);
    }

    #[test]
    fn late_activation_matches_a_frozen_donor_at_the_same_epoch() {
        let (terrain, mut frozen, ((sx, sy), (dx, dy))) = sand_seam();
        assert_eq!(frozen.unload(sx, sy), Ok(true));

        let mut late = SurfaceRegistry::new(terrain.seed());
        assert_eq!(late.activate(&terrain, dx, dy), Ok(true));
        let cx = if dx > sx { dx + 5 } else { dx - 4 };
        let mut camera = WorldCamera::centered_on(cx, dy).unwrap();
        camera.zoom_at(8.0, 160.0, 160.0, 320, 320).unwrap();
        let frame = |registry: &SurfaceRegistry| project(&camera, 320, 320, &terrain, registry).unwrap();
        assert_eq!(frame(&frozen), frame(&late));

        // Both receivers have the same real history; the frozen and absent
        // donors accrue no physics while unavailable.
        for _ in 0..3 {
            let a = frozen.step(Weather::default()).unwrap();
            assert_eq!(a, late.step(Weather::default()).unwrap());
            assert_eq!((a.regions_stepped, a.cross_region_water), (1, 0));
            assert_eq!(frame(&frozen), frame(&late));
        }
        assert_eq!(frozen.reload(sx, sy), Ok(true));
        assert_eq!(late.activate(&terrain, sx, sy), Ok(true));
        assert_eq!(frozen.checkpoint(), late.checkpoint());
        assert_eq!(frame(&frozen), frame(&late));

        for lane in [&mut frozen, &mut late] {
            assert_eq!(lane.inject(sx, sy, SurfaceInput::Water, 64).unwrap().accepted, 64);
        }
        let mut reopened = SurfaceRegistry::from_checkpoint(&late.checkpoint()).unwrap();
        for expected_epoch in 4..=6 {
            let a = frozen.step(Weather::default()).unwrap();
            assert_eq!(a.epoch, expected_epoch);
            if expected_epoch == 4 { assert_eq!(a.cross_region_water, 32); }
            assert_eq!(a, late.step(Weather::default()).unwrap());
            assert_eq!(a, reopened.step(Weather::default()).unwrap());
            assert_eq!(frozen.checkpoint(), late.checkpoint());
            assert_eq!(frozen.checkpoint(), reopened.checkpoint());
            assert_eq!(frame(&frozen), frame(&late));
            assert_eq!(frame(&frozen), frame(&reopened));
        }
    }

}
