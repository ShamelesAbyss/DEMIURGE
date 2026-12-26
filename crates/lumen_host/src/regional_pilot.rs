//! Experimental native camera-to-atlas adapter. Default builds do not expose it.
//! It neither owns the simulation nor enables regional saves or Android play.
use demiurge_core::{
    biome_field::MAX_COORD,
    surface_dynamics::Weather as PairWeather,
    surface_region::{DrainReceipt, REGION_SIDE},
    surface_registry::{RegionalTileSample, RegistryError, RegistryRain, RegistryTick, RegistryWorkspace, SurfaceRegistry},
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

/// The lab chooses its two neighbouring regions explicitly. Camera motion never
/// creates or loads regions, and the simulation cannot escape the selected pair.
pub struct PilotPair {
    origins: [(u16, u16); 2],
    registry: SurfaceRegistry,
    workspace: RegistryWorkspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResidenceAction {
    Activate,
    Freeze,
    Reload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairError {
    NotNeighbours,
    OutsidePair,
    Registry(RegistryError),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Residency {
    pub active: u8,
    pub frozen: u8,
}

impl PilotPair {
    pub fn new(seed: u64, a: (u16, u16), b: (u16, u16)) -> Result<Self, PairError> {
        let a = region_origin(a)?;
        let b = region_origin(b)?;
        let (dx, dy) = (a.0.abs_diff(b.0), a.1.abs_diff(b.1));
        if !matches!((dx, dy), (REGION_SIDE, 0) | (0, REGION_SIDE)) {
            return Err(PairError::NotNeighbours);
        }
        Ok(Self {
            origins: [a, b],
            registry: SurfaceRegistry::new(seed),
            workspace: RegistryWorkspace::default(),
        })
    }

    /// Residency is per region, not per view or render quad. Inspecting it
    /// requires no checkpoint allocation or terrain mutation.
    pub fn residency(&self) -> Residency {
        let mut state = Residency::default();
        for (x, y) in self.origins {
            match self.registry.sample(x, y) {
                RegionalTileSample::Active { .. } => state.active += 1,
                RegionalTileSample::Dormant => state.frozen += 1,
                _ => {}
            }
        }
        state
    }

    pub fn change_residence(
        &mut self,
        terrain: &TerrainEdits,
        at: (u16, u16),
        action: ResidenceAction,
    ) -> Result<bool, PairError> {
        let (x, y) = self.member_origin(at)?;
        if terrain.seed() != self.registry.seed() {
            return Err(PairError::Registry(RegistryError::SeedMismatch));
        }
        match action {
            ResidenceAction::Activate => self.registry.activate(terrain, x, y),
            ResidenceAction::Freeze => self.registry.unload(x, y),
            ResidenceAction::Reload => self.registry.reload(x, y),
        }
        .map_err(PairError::Registry)
    }

    /// Apply the real fixed-radius Rain brush to the explicit pair. A frozen
    /// or unopened neighbour never receives water or becomes resident here.
    pub fn rain(&mut self, at: (u16, u16), amount: u16) -> Result<RegistryRain, PairError> {
        self.member_origin(at)?;
        self.registry.rain(at.0, at.1, amount).map_err(PairError::Registry)
    }

    /// Drains only this active region, even beside a live seam. Rain may
    /// spread its brush across the pair; the closed-lab Drain never does.
    pub fn drain_local(&mut self, at: (u16, u16)) -> Result<DrainReceipt, PairError> {
        self.member_origin(at)?;
        self.registry.drain_local(at.0, at.1).map_err(PairError::Registry)
    }

    fn member_origin(&self, at: (u16, u16)) -> Result<(u16, u16), PairError> {
        let origin = region_origin(at)?;
        if self.origins.contains(&origin) { Ok(origin) } else { Err(PairError::OutsidePair) }
    }

    pub fn step(&mut self, weather: PairWeather) -> Result<RegistryTick, RegistryError> {
        self.registry.step_with_workspace(weather, &mut self.workspace)
    }

    pub fn project(
        &self,
        camera: &WorldCamera,
        width: i32,
        height: i32,
        terrain: &TerrainEdits,
    ) -> Option<(WorldViewport, Vec<i16>)> {
        project(camera, width, height, terrain, &self.registry)
    }
}

fn region_origin((x, y): (u16, u16)) -> Result<(u16, u16), PairError> {
    if x > MAX_COORD || y > MAX_COORD {
        return Err(PairError::Registry(RegistryError::OutOfWorld));
    }
    Ok((x / REGION_SIDE * REGION_SIDE, y / REGION_SIDE * REGION_SIDE))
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


    #[test]
    fn pair_commands_reject_extra_regions_before_visible_or_simulated_change() {
        use ResidenceAction::{Activate, Freeze, Reload};

        let seed = 9182;
        let mut terrain = TerrainEdits::new(seed);
        terrain.paint([(33, 8)], Biome::Sand).unwrap();
        assert!(matches!(PilotPair::new(seed, (0, 0), (32, 32)), Err(PairError::NotNeighbours)));
        assert!(matches!(PilotPair::new(seed, (1, 0), (31, 12)), Err(PairError::NotNeighbours)));
        let mut pair = PilotPair::new(seed, (3, 6), (41, 21)).unwrap();
        let camera = WorldCamera::centered_on(32, 10).unwrap();
        let far = WorldCamera::centered_on(65, 10).unwrap();

        assert_eq!(pair.change_residence(&terrain, (33, 8), Activate), Ok(true));
        assert_eq!(pair.change_residence(&terrain, (31, 8), Activate), Ok(true));
        assert_eq!(pair.change_residence(&terrain, (40, 10), Activate), Ok(false));
        assert_eq!(pair.residency(), Residency { active: 2, frozen: 0 });
        let before = pair.registry.checkpoint();
        let near_frame = pair.project(&camera, 320, 320, &terrain).unwrap();
        let far_frame = pair.project(&far, 320, 320, &terrain).unwrap();
        for action in [Activate, Freeze, Reload] {
            assert_eq!(pair.change_residence(&terrain, (65, 8), action), Err(PairError::OutsidePair));
        }
        assert_eq!(pair.change_residence(&TerrainEdits::new(seed+1), (33, 8), Freeze),
            Err(PairError::Registry(RegistryError::SeedMismatch)));
        assert_eq!(pair.registry.checkpoint(), before);
        assert_eq!(pair.project(&camera, 320, 320, &terrain).unwrap(), near_frame);
        assert_eq!(pair.project(&far, 320, 320, &terrain).unwrap(), far_frame);

        assert_eq!(pair.change_residence(&terrain, (40, 8), Freeze), Ok(true));
        assert_eq!(pair.residency(), Residency { active: 1, frozen: 1 });
        let dormant = pair.registry.checkpoint().dormant_pages;
        assert_eq!(dormant.len(), 1);
        for _ in 0..3 { assert_eq!(pair.step(Weather::default()).unwrap().regions_stepped, 1); }
        assert_eq!(pair.registry.checkpoint().dormant_pages, dormant);
        assert_eq!(pair.change_residence(&terrain, (33, 8), Activate),
            Err(PairError::Registry(RegistryError::DormantRequiresReload)));
        assert_eq!(pair.change_residence(&terrain, (33, 8), Reload), Ok(true));
        let rejoined = pair.registry.checkpoint();
        assert_eq!(rejoined.epoch, 3);
        assert_eq!((rejoined.regions[0].ticks, rejoined.regions[1].ticks), (3, 0));
        assert_eq!(pair.residency(), Residency { active: 2, frozen: 0 });
        assert_eq!(pair.step(Weather::default()).unwrap().regions_stepped, 2);
    }


    #[test]
    fn pair_rain_changes_a_visible_seam_and_accounts_for_unavailable_ground() {
        use ResidenceAction::{Activate, Freeze, Reload};

        let seed = 911;
        let mut terrain = TerrainEdits::new(seed);
        for y in 23..41 {
            terrain.paint((23..45).map(|x| (x, y)), Biome::Sand).unwrap();
        }
        terrain.paint([(26, 26)], Biome::Shallows).unwrap();
        let mut pair = PilotPair::new(seed, (31, 31), (32, 31)).unwrap();
        pair.change_residence(&terrain, (31, 31), Activate).unwrap();
        pair.change_residence(&terrain, (32, 31), Activate).unwrap();

        let mut camera = WorldCamera::centered_on(33, 31).unwrap();
        camera.zoom_at(8.0, 160.0, 160.0, 320, 320).unwrap();
        let (view, dry) = pair.project(&camera, 320, 320, &terrain).unwrap();
        let index = |(x,y)| {
            assert!((view.offset_x..view.offset_x + view.cols).contains(&x));
            assert!((view.offset_y..view.offset_y + view.rows).contains(&y));
            usize::from(y-view.offset_y) * usize::from(view.cols) + usize::from(x-view.offset_x)
        };
        let center = index((31,31));
        let near = index((32,31));
        let excluded = index((31,32));
        let control = index((36,34));
        let sand = atlas_id(Biome::Sand);
        assert_eq!((dry[near], dry[excluded], dry[control]), (sand,sand,sand));
        let saved = pair.registry.checkpoint();
        assert_eq!(pair.rain((31,32),40), Err(PairError::OutsidePair));
        assert_eq!(pair.registry.checkpoint(), saved);

        let live = pair.rain((31,31),40).unwrap();
        assert_eq!(live, RegistryRain {
            requested:200, accepted:160, inactive:40, cross_region_accepted:40,
            changed_cells:4, ..RegistryRain::default()
        });
        assert_eq!(pair.registry.tile(32,31).unwrap().water,40);
        assert!(matches!(pair.registry.sample(31,32), RegionalTileSample::Inactive));
        assert_eq!(pair.registry.checkpoint().epoch, 0);
        let wet = pair.project(&camera,320,320,&terrain).unwrap().1;
        assert_eq!(wet[near], atlas_id(Biome::Shallows));
        // Inactive ground may display a shoreline edge from a real wet
        // neighbour, but distant dry control ground and its authority stay dry.
        assert_eq!(wet[control], sand);
        assert!(crate::shoreline_atlas::is_shore(wet[excluded]));

        pair.change_residence(&terrain,(32,31),Freeze).unwrap();
        let frozen = pair.registry.checkpoint().dormant_pages;
        assert_eq!(pair.rain((32,31),40), Err(PairError::Registry(RegistryError::InactiveCenter)));
        assert_eq!(pair.drain_local((32,31)), Err(PairError::Registry(RegistryError::InactiveCenter)));
        assert_eq!(pair.drain_local((31,32)), Err(PairError::OutsidePair));
        let partial = pair.rain((31,31),40).unwrap();
        assert_eq!(partial, RegistryRain {
            requested:200, accepted:120, inactive:40, frozen:40,
            changed_cells:3, ..RegistryRain::default()
        });
        assert_eq!(pair.registry.checkpoint().dormant_pages, frozen);
        pair.change_residence(&terrain,(32,31),Reload).unwrap();
        assert_eq!(pair.registry.tile(32,31).unwrap().water,40);
        assert_eq!(pair.registry.tile(31,31).unwrap().water,80);
        assert_eq!(pair.drain_local((26,26)).unwrap(), DrainReceipt {
            held_by_activation: true, ..DrainReceipt::default()
        });
        assert_eq!(pair.registry.tile(26,26).unwrap().water,32);
        assert_eq!(pair.drain_local((31,31)).unwrap(), DrainReceipt {
            removed:192, changed_cells:3, held_by_activation:false,
        });
        assert_eq!(pair.registry.tile(31,31).unwrap().water,16);
        assert_eq!(pair.drain_local((31,31)).unwrap(), DrainReceipt {
            removed:48, changed_cells:3, held_by_activation:false,
        });
        assert_eq!(pair.registry.tile(31,31).unwrap().water,0);
        assert_eq!(pair.registry.tile(32,31).unwrap().water,40);
        let final_frame = pair.project(&camera,320,320,&terrain).unwrap().1;
        assert!(crate::shoreline_atlas::is_shore(final_frame[center]));
        assert_eq!(final_frame[near], atlas_id(Biome::Shallows));
        assert_eq!(final_frame[control], sand);
        assert_eq!(pair.residency(), Residency { active:2, frozen:0 });
        assert_eq!(pair.registry.checkpoint().epoch,0);
    }


    #[test]
    fn camera_motion_never_ticks_loads_or_diverges_from_an_unobserved_pair() {
        use ResidenceAction::{Activate, Freeze, Reload};
        let seed = 911;
        let mut terrain = TerrainEdits::new(seed);
        for y in 23..41 { terrain.paint((23..45).map(|x| (x,y)), Biome::Sand).unwrap(); }
        let mut watched = PilotPair::new(seed,(0,0),(32,0)).unwrap();
        let mut unobserved = PilotPair::new(seed,(32,0),(0,0)).unwrap();
        watched.change_residence(&terrain,(31,31),Activate).unwrap();
        watched.change_residence(&terrain,(32,31),Activate).unwrap();
        unobserved.change_residence(&terrain,(32,31),Activate).unwrap();
        unobserved.change_residence(&terrain,(31,31),Activate).unwrap();

        for turn in 0..12 {
            let checkpoint = watched.registry.checkpoint();
            let sizes = [(320,320),(588,1174),(1076,1635),(2076,2152)];
            for ((x,y),(w,h)) in [(31,31),(300,230),(33,31),(481,481)].into_iter().zip(sizes) {
                let mut camera = WorldCamera::centered_on(x,y).unwrap();
                camera.zoom_at(8., w as f32 / 2., h as f32 / 2., w,h).unwrap();
                let (_, ids) = watched.project(&camera,w,h,&terrain).unwrap();
                assert!(!ids.is_empty());
            }
            assert_eq!(watched.change_residence(&terrain,(64,32),Activate),Err(PairError::OutsidePair));
            assert_eq!(watched.registry.checkpoint(),checkpoint);
            let action = if turn == 3 { Some(Freeze) } else if turn == 8 { Some(Reload) } else { None };
            if let Some(action) = action {
                assert_eq!(watched.change_residence(&terrain,(32,31),action),Ok(true));
                assert_eq!(unobserved.change_residence(&terrain,(32,31),action),Ok(true));
            }
            assert_eq!(watched.rain((31,31),40),unobserved.rain((31,31),40));
            if turn % 3 == 0 {
                assert_eq!(watched.drain_local((30,31)),unobserved.drain_local((30,31)));
            }
            assert_eq!(watched.step(Weather::default()),unobserved.step(Weather::default()));
            assert_eq!(watched.registry.checkpoint(),unobserved.registry.checkpoint());
        }

        let camera = WorldCamera::centered_on(32,31).unwrap();
        assert_eq!(watched.project(&camera,320,320,&terrain),unobserved.project(&camera,320,320,&terrain));
        assert_eq!(watched.residency(),unobserved.residency());
    }

}
