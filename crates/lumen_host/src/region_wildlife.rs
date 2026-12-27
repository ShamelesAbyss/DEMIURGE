//! Living occupants of the opt-in Surface Lab, using its real finite state.
use crate::{
    fauna_atlas::{FaunaPose, FaunaSprite},
    fauna_quad::{projected, FaunaPlacement, FAUNA_QUAD_FLAG},
    world_camera::WorldViewport,
};
use demiurge_core::{
    biome_field::Biome,
    surface_region::{REGION_SIDE, SurfaceRegion},
    wildlife_grid::{AnimalId, SpawnError, Species, WildlifeGrid, WildlifeTick, MAX_ANIMALS},
};

#[derive(Clone, Copy)]
struct Visual {
    id: AnimalId,
    energy: u16,
    pose: FaunaPlacement,
}

#[derive(Clone, Copy)]
pub(crate) enum HeatExposure {
    OnTile,
    Adjacent,
}

fn hot_tile(region: &SurfaceRegion, x: u16, y: u16) -> bool {
    region.tile(x,y).is_some_and(|tile| tile.burning || tile.lava > 0)
}

/// Reports current physical exposure only, not an animal's movement motive.
pub(crate) fn heat_exposure(region: &SurfaceRegion, x: u16, y: u16) -> Option<HeatExposure> {
    if !region.contains(x,y) { return None; }
    if hot_tile(region,x,y) { return Some(HeatExposure::OnTile); }
    [
        x.checked_sub(1).map(|x|(x,y)), x.checked_add(1).map(|x|(x,y)),
        y.checked_sub(1).map(|y|(x,y)), y.checked_add(1).map(|y|(x,y)),
    ].into_iter().flatten().any(|(x,y)|hot_tile(region,x,y)).then_some(HeatExposure::Adjacent)
}

/// The experimental patch can be uninhabitable and contain no animals.
pub struct RegionWildlife {
    grid: WildlifeGrid,
    origin: (u16, u16),
    display: Vec<Visual>,
    previous: Vec<Visual>,
}

impl RegionWildlife {
    pub(crate) fn restore(grid: WildlifeGrid, region: &SurfaceRegion) -> Option<Self> {
        if grid.dimensions() != (REGION_SIDE, REGION_SIDE)
            || grid.tick_count() != region.tick_count()
        {
            return None;
        }
        let mut restored = Self {
            grid,
            origin: region.origin(),
            display: Vec::with_capacity(MAX_ANIMALS),
            previous: Vec::with_capacity(MAX_ANIMALS),
        };
        restored.update_display();
        Some(restored)
    }

    pub(crate) fn grid(&self) -> &WildlifeGrid { &self.grid }

    /// Remaining conserved forage on one world tile, not food in the
    /// wider habitat or a prediction of the animal's next action.
    pub(crate) fn forage_at_tile(&self, x: u16, y: u16) -> Option<u16> {
        let local_x = x.checked_sub(self.origin.0)?;
        let local_y = y.checked_sub(self.origin.1)?;
        let (width, height) = self.grid.dimensions();
        if local_x >= width || local_y >= height { return None; }
        let idx = usize::from(local_y) * usize::from(width) + usize::from(local_x);
        self.grid.forage().get(idx).copied()
    }

    #[cfg(test)]
    /// Adds at most four wildlife food units at a single safe Lab tile.
    /// Saturation is a no-op; baseline habitat supply is the upper bound.
    pub(crate) fn sow_forage(&mut self, region: &SurfaceRegion, x: u16, y: u16) -> Option<u16> {
        if self.origin != region.origin() { return None; }
        let before = self.forage_at_tile(x, y)?;
        let cap: u16 = match region.baseline_biome(x, y)? {
            Biome::Grass => 28,
            Biome::Forest => 50,
            _ => return None,
        };
        let tile = region.tile(x, y)?;
        let base = region.baseline_tile(x, y)?;
        if tile.burning || tile.lava != 0 || tile.water > 4
            || tile.fuel != base.fuel || tile.stone != base.stone
            || heat_exposure(region, x, y).is_some()
        { return None; }
        let added = cap.saturating_sub(before).min(4);
        if added != 0 && !self.grid.set_forage(x - self.origin.0, y - self.origin.1, before + added) {
            return None;
        }
        Some(added)
    }

    /// Select by the actual occupied world tile, not an atlas pixel or a
    /// potentially stale pose. This is only called when Pan is tapped.
    pub(crate) fn id_at_tile(&self, world_x: u16, world_y: u16) -> Option<AnimalId> {
        let x = world_x.checked_sub(self.origin.0)?;
        let y = world_y.checked_sub(self.origin.1)?;
        self.grid.animals().iter().find(|a| a.x == x && a.y == y).map(|a| a.id)
    }

    /// Read the current authoritative animal by stable ID. The returned
    /// coordinates are world tiles; no rendering pose or last-event guess.
    pub(crate) fn current_by_id(&self, id: AnimalId) -> Option<demiurge_core::wildlife_grid::Animal> {
        let records = self.grid.animals();
        let i = records.binary_search_by_key(&id, |a| a.id).ok()?;
        let mut animal = records[i];
        animal.x = self.origin.0.checked_add(animal.x)?;
        animal.y = self.origin.1.checked_add(animal.y)?;
        Some(animal)
    }

    pub fn new(seed: u64, region: &SurfaceRegion) -> Option<Self> {
        let mut result = Self::empty(seed, region)?;
        let origin = result.origin;
        let grid = &mut result.grid;
        let area = u32::from(REGION_SIDE).pow(2);
        let start = (seed % u64::from(area)) as u32;
        let mut grazers = 0;
        // Walk all cells in a seed-based permutation (odd stride, power-of-two area).
        for i in 0..area {
            let index = (start + i * 73) % area;
            let x = (index % u32::from(REGION_SIDE)) as u16;
            let y = (index / u32::from(REGION_SIDE)) as u16;
            if grid.forage()[index as usize] > 0
                && grid.spawn(Species::Grazer, x, y, 32, |x,y| passable(origin,region,x,y)).is_ok()
            { grazers += 1; }
            if grazers >= 4 { break; }
        }
        if grazers != 0 {
            for i in 0..area {
                let index = (start + area/2 + i * 109) % area;
                let x = (index % u32::from(REGION_SIDE)) as u16;
                let y = (index / u32::from(REGION_SIDE)) as u16;
                if grid.animals().iter().all(|a| a.x.abs_diff(x) + a.y.abs_diff(y) >= 5)
                    && grid.spawn(Species::Predator, x, y, 46, |x,y| passable(origin,region,x,y)).is_ok()
                { break; }
            }
        }
        result.update_display();
        Some(result)
    }

    pub fn empty(seed: u64, region: &SurfaceRegion) -> Option<Self> {
        let origin = region.origin();
        let mut forage = Vec::with_capacity(usize::from(REGION_SIDE).pow(2));
        for y in 0..REGION_SIDE {
            for x in 0..REGION_SIDE {
                let count = match region.baseline_biome(origin.0 + x, origin.1 + y)? {
                    Biome::Forest => 50,
                    Biome::Grass => 28,
                    Biome::Hills => 6,
                    _ => 0,
                };
                forage.push(count);
            }
        }
        Some(Self {
            grid: WildlifeGrid::new(seed, REGION_SIDE, REGION_SIDE, forage)?,
            origin,
            display: Vec::with_capacity(MAX_ANIMALS),
            previous: Vec::with_capacity(MAX_ANIMALS),
        })
    }

    pub fn spawn(&mut self, region: &SurfaceRegion, species: Species, x: u16, y: u16)
        -> Result<AnimalId, SpawnError>
    {
        if region.origin() != self.origin || !region.contains(x, y) {
            return Err(SpawnError::OutOfBounds);
        }
        let origin = self.origin;
        let energy = match species { Species::Grazer => 32, Species::Predator => 46 };
        let id = self.grid.spawn(species, x - origin.0, y - origin.1, energy,
            |x, y| passable(origin, region, x, y))?;
        // IDs increase monotonically, preserving binary search and quad ordering.
        // Do not reset other actors' current pose: spawning is not a sim tick.
        self.display.push(Visual { id, energy, pose: FaunaPlacement {
            x, y, west: false, kind: sprite(species), pose: FaunaPose::Idle,
        }});
        Ok(id)
    }

    pub fn step(&mut self, region: &SurfaceRegion) -> Option<WildlifeTick> {
        if region.origin() != self.origin { return None; }
        let origin = self.origin;
        let result = self.grid.step_with_habitat(|x,y| passable(origin,region,x,y),
            |x,y| hot_tile(region,origin.0+x,origin.1+y),
            |x,y,tick| forest_forage_cap(region,origin.0+x,origin.1+y,tick))?;
        self.update_display();
        Some(result)
    }

    fn update_display(&mut self) {
        core::mem::swap(&mut self.display, &mut self.previous);
        self.display.clear();
        for a in self.grid.animals() {
            let (x, y) = (self.origin.0 + a.x, self.origin.1 + a.y);
            let old = self.previous.binary_search_by_key(&a.id, |v| v.id).ok().map(|i| self.previous[i]);
            let moved = old.is_some_and(|v| (v.pose.x, v.pose.y) != (x, y));
            let west = old.is_some_and(|v| if v.pose.x != x { x < v.pose.x } else { v.pose.west });
            // A surviving grazer pays one metabolism and only receives
            // energy by actually eating (at least three per forage). This
            // is a display cue, never a new simulation or save field.
            let fed = a.species == Species::Grazer && old.is_some_and(|v| a.energy > v.energy);
            let pose = if moved {
                FaunaPose::Walk(((self.grid.tick_count().wrapping_add(a.id.0)) % 4) as u8)
            } else if fed {
                FaunaPose::Feeding
            } else {
                FaunaPose::Idle
            };
            self.display.push(Visual { id: a.id, energy: a.energy,
                pose: FaunaPlacement { x,y,west,kind:sprite(a.species),pose } });
        }
    }

    pub fn emit(
        &self, viewport: &WorldViewport, width: i32, height: i32,
        quads: &mut [[f32;16]], flags: &mut [i32],
    ) -> usize {
        let cap = quads.len().min(flags.len());
        let mut written = 0;
        for actor in &self.display {
            if written == cap { break; }
            if let Some(quad) = projected(viewport, width, height, actor.pose) {
                quads[written] = quad;
                flags[written] = FAUNA_QUAD_FLAG;
                written += 1;
            }
        }
        written
    }
}

fn sprite(species: Species) -> FaunaSprite {
    match species { Species::Grazer => FaunaSprite::Grazer, Species::Predator => FaunaSprite::Prowler }
}

/// Uses only this completed authoritative step, not a claimed period of
/// moist history. Fully intact forest can recover a small wildlife ration;
/// charred terrain, drained ground and floods get no credit.
fn forest_forage_cap(region: &SurfaceRegion, x:u16, y:u16, tick:u64) -> Option<u16> {
    if !tick.is_multiple_of(4) || region.baseline_biome(x,y) != Some(Biome::Forest) {
        return None;
    }
    let base=region.baseline_tile(x,y)?;
    let tile=region.tile(x,y)?;
    (base.fuel!=0 && tile.fuel==base.fuel && tile.stone==base.stone && (1..=3).contains(&tile.water)
        && !tile.burning && tile.lava==0).then_some(15)
}

fn passable(origin: (u16,u16), region: &SurfaceRegion, x: u16, y: u16) -> bool {
    region.tile(origin.0+x,origin.1+y).is_some_and(|c| c.water <= 4 && c.lava == 0 && !c.burning)
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::{terrain_edits::TerrainEdits, surface_region::SurfaceInput};

    #[test]
    fn forage_gate_rejects_dry_deep_burning_charred_and_nonforest_tiles() {
        use demiurge_core::{surface_region::SurfaceInput, surface_dynamics::Weather,
            terrain_edits::TerrainEdits};
        let (x,y)=(80,79);
        let mut terrain=TerrainEdits::new(1);
        terrain.paint([(x,y)],Biome::Forest).unwrap();
        let dry=SurfaceRegion::new(&terrain,x,y).unwrap();
        assert_eq!(forest_forage_cap(&dry,x,y,4),None);
        let mut shallow=dry.clone();
        shallow.inject(x,y,SurfaceInput::Water,3).unwrap();
        assert_eq!(forest_forage_cap(&shallow,x,y,3),None);
        assert_eq!(forest_forage_cap(&shallow,x,y,4),Some(15));
        shallow.inject(x,y,SurfaceInput::Water,29).unwrap();
        assert_eq!(forest_forage_cap(&shallow,x,y,4),None);
        let mut charred=dry;
        assert_eq!(charred.inject(x,y,SurfaceInput::Ignite,1).unwrap().accepted,1);
        assert_eq!(forest_forage_cap(&charred,x,y,4),None);
        charred.step(Weather::default()).unwrap();
        charred.quench(x,y).unwrap();
        charred.inject(x,y,SurfaceInput::Water,3).unwrap();
        assert_eq!(forest_forage_cap(&charred,x,y,4),None);
        terrain.paint([(x,y)],Biome::Grass).unwrap();
        let mut grass=SurfaceRegion::new(&terrain,x,y).unwrap();
        grass.inject(x,y,SurfaceInput::Water,3).unwrap();
        assert_eq!(forest_forage_cap(&grass,x,y,4),None);
    }

    #[test]
    fn closed_habitat_spawns_deterministically_and_emits_textured_fauna() {
        let center = (256,256);
        let mut land = TerrainEdits::new(7);
        for y in center.1..center.1+32 {
            land.paint((center.0..center.0+32).map(|x|(x,y)), Biome::Forest).unwrap();
        }
        let mut region = SurfaceRegion::new(&land, center.0, center.1).unwrap();
        let mut a = RegionWildlife::new(4507, &region).unwrap();
        let mut b = RegionWildlife::new(4507, &region).unwrap();
        assert_eq!(a.grid.animals().len(), 5);
        assert_eq!(a.grid, b.grid);
        let initial = a.grid.animals()[0];
        region.inject(center.0+initial.x, center.1+initial.y, SurfaceInput::Water, 64).unwrap();
        for _ in 0..4 {
            assert_eq!(a.step(&region), b.step(&region));
            assert_eq!(a.grid, b.grid);
        }
        let viewport = WorldViewport { offset_x: center.0, offset_y: center.1, cols: 32, rows: 32,
                                       origin_x: 0.0, origin_y: 0.0, tile_pitch: 20. };
        let mut quads = [[0.0;16];10];
        let mut flags = [0;10];
        let n = a.emit(&viewport, 640, 640, &mut quads, &mut flags);
        assert!(n > 0);
        assert!(flags[..n].iter().all(|flag| *flag == FAUNA_QUAD_FLAG));
        assert!(quads[..n].iter().all(|q| q[4] != q[6]));
    }

    #[test]
    fn stationary_grazing_uses_real_food_and_ends_when_depleted() {
        let (x,y) = (264,264);
        let mut land = TerrainEdits::new(901);
        land.paint((y-3..=y+3).flat_map(|yy|(x-3..=x+3).map(move|xx|(xx,yy))),Biome::Grass).unwrap();
        let mut region = SurfaceRegion::new(&land,x,y).unwrap();
        let origin=region.origin();
        let local=(x-origin.0,y-origin.1);
        let mut food = vec![0;usize::from(REGION_SIDE).pow(2)];
        food[usize::from(local.1)*usize::from(REGION_SIDE)+usize::from(local.0)] = 4;
        let mut grid = WildlifeGrid::new(901,REGION_SIDE,REGION_SIDE,food).unwrap();
        let id=grid.spawn(Species::Grazer,local.0,local.1,32,|_,_|true).unwrap();
        let mut wildlife=RegionWildlife::restore(grid,&region).unwrap();
        assert_eq!(wildlife.display[0].pose.pose,FaunaPose::Idle);
        region.step(Default::default()).unwrap();
        let report=wildlife.step(&region).unwrap();
        assert_eq!((report.moved,report.forage_eaten),(0,4));
        assert_eq!(wildlife.current_by_id(id).unwrap().energy,43);
        assert_eq!(wildlife.display[0].pose.pose,FaunaPose::Feeding);
        let reopened=RegionWildlife::restore(wildlife.grid.clone(),&region).unwrap();
        assert_eq!(reopened.display[0].pose.pose,FaunaPose::Idle);
        assert_eq!(reopened.grid,wildlife.grid);
        region.step(Default::default()).unwrap();
        let report=wildlife.step(&region).unwrap();
        assert_eq!(report.forage_eaten,0);
        assert_eq!(wildlife.current_by_id(id).unwrap().energy,42);
        assert_ne!(wildlife.display[0].pose.pose,FaunaPose::Feeding);
    }

    #[test]
    fn default_camera_experiment_is_inhabited_on_the_real_seed() {
        let land = TerrainEdits::new(4507);
        let region = SurfaceRegion::new(&land, 256, 256).unwrap();
        let wildlife = RegionWildlife::new(4507, &region).unwrap();
        assert!(wildlife.grid.animals().iter().any(|a| a.species == Species::Grazer));
        assert!(wildlife.grid.animals().iter().any(|a| a.species == Species::Predator));
    }

    #[test]
    fn completely_flooded_patch_does_not_spawn_land_fauna() {
        let mut land = TerrainEdits::new(7);
        for y in 0..32 { land.paint((0..32).map(|x|(x,y)), Biome::DeepOcean).unwrap(); }
        let region = SurfaceRegion::new(&land, 0, 0).unwrap();
        let state = RegionWildlife::new(4507, &region).unwrap();
        assert!(state.grid.animals().is_empty());
    }
}

#[cfg(test)]
mod sow_foraging {
    use super::*;
    use demiurge_core::{surface_dynamics::Weather, terrain_edits::TerrainEdits};

    #[test]
    fn sow_is_bounded_and_an_actual_grazer_eats_the_restored_supply() {
        let terrain = TerrainEdits::new(42);
        let mut region = SurfaceRegion::new(&terrain,256,256).unwrap();
        let (ox,oy)=region.origin();
        let (x,y)=(oy..oy+REGION_SIDE).flat_map(|y|(ox..ox+REGION_SIDE).map(move |x|(x,y)))
            .find(|&(x,y)| matches!(region.baseline_biome(x,y), Some(Biome::Grass | Biome::Forest))
                && region.tile(x,y).is_some_and(|c|c.water==0)).unwrap();
        let mut wildlife = RegionWildlife::empty(42,&region).unwrap();
        assert_eq!(wildlife.sow_forage(&region,x,y),Some(0));
        assert_eq!(wildlife.sow_forage(&region,ox-1,oy),None);
        // Model an exhausted forage stock via the existing typed restore initializer.
        let mut state=wildlife.grid.checkpoint();
        state.forage.fill(0);
        wildlife=RegionWildlife::restore(WildlifeGrid::from_checkpoint(state).unwrap(),&region).unwrap();
        let id=wildlife.spawn(&region,Species::Grazer,x,y).unwrap();
        let mut control=RegionWildlife::restore(WildlifeGrid::from_checkpoint(wildlife.grid.checkpoint()).unwrap(),&region).unwrap();
        assert_eq!(wildlife.sow_forage(&region,x,y),Some(4));
        assert_eq!(wildlife.grid.tick_count(),0);
        let bytes=demiurge_core::lab_snapshot::snapshot(&terrain,&region,&wildlife.grid).unwrap();
        let saved=demiurge_core::lab_snapshot::restore(&bytes).unwrap();
        let (mut restored_surface, restored_grid)=saved.experiment.unwrap();
        assert_eq!(demiurge_core::lab_snapshot::snapshot(&saved.terrain,&restored_surface,&restored_grid).unwrap(),bytes);
        let mut restored=RegionWildlife::restore(restored_grid,&restored_surface).unwrap();
        region.step(Weather::default()).unwrap();
        let a=wildlife.step(&region).unwrap();
        restored_surface.step(Weather::default()).unwrap();
        let b=restored.step(&restored_surface).unwrap();
        assert_eq!(demiurge_core::lab_snapshot::snapshot(&terrain,&region,&wildlife.grid).unwrap(),
            demiurge_core::lab_snapshot::snapshot(&saved.terrain,&restored_surface,&restored.grid).unwrap());
        let c=control.step(&region).unwrap();
        assert_eq!((a.forage_eaten,b.forage_eaten,c.forage_eaten),(4,4,0));
        assert_eq!(wildlife.grid.checkpoint(),restored.grid.checkpoint());
        assert!(wildlife.current_by_id(id).unwrap().energy > control.current_by_id(id).unwrap().energy);
    }
}
