//! Terrain-aware wildlife decisions for a bounded, live Apotheosis realm.
//! No RNG, camera reference, or separate persistent habitat state.
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    WADE_MAX,
    biosphere::{SpeciesId, TrophicClass},
    cosmogenesis::BiomeKind,
    realm_seasons::Season,
    omnisphere::{OmnisphereWorld, region_cache::{REGION_SIDE, RegionCell, RegionCoord}},
};

type Point = (f32, f32);
const BIRD_FEEDING_HEIGHT_MIN: u8 = 100;
const MAX_MOVE: f32 = 0.4;
const TEMPERATURE_GRACE: i16 = 18;

pub struct RealmHabitat<'a> {
    world: &'a mut OmnisphereWorld,
    regions: Option<BTreeSet<RegionCoord>>,
    forage_debits: BTreeMap<(u16,u16),u16>,
}

impl<'a> RealmHabitat<'a> {
    pub fn new(world: &'a mut OmnisphereWorld) -> Self {
        Self { world, regions: None, forage_debits: BTreeMap::new() }
    }

    pub fn restricted(world: &'a mut OmnisphereWorld, regions: BTreeSet<RegionCoord>) -> Self {
        Self { world, regions: Some(regions), forage_debits: BTreeMap::new() }
    }

    /// Offscreen/archived animals are dormant in this first implementation.
    /// They cannot withdraw stock, and callers should not debit their
    /// metabolism while their local simulation is unavailable.
    pub fn locally_simulated(&self, position: Point) -> bool {
        self.cell(position).is_some()
    }

    fn cell(&self, position: Point) -> Option<RegionCell> {
        let (x, y) = tile(position, self.world.side())?;
        let coord = RegionCoord::from_tile(x, y);
        if self.regions.as_ref().is_some_and(|regions| !regions.contains(&coord)) {
            return None;
        }
        self.world.cache.get(coord).map(|region| region.cells[RegionCoord::local_index(x, y)])
    }

    /// Test the proposal, then horizontal and vertical sliding candidates.
    /// An actor stranded in its original tile may approach an immediately
    /// adjacent viable tile at its normal speed. No jump over dry/flooded gaps.
    pub fn route(&self, species: SpeciesId, origin: Point, proposal: Point, season_temp_shift: i16) -> Point {
        let Some(origin_cell) = self.cell(origin) else { return origin };
        let extent = f32::from(self.world.side().saturating_sub(2));
        if !proposal.0.is_finite() || !proposal.1.is_finite() { return origin; }
        let target = (
            (origin.0 + (proposal.0 - origin.0).clamp(-MAX_MOVE, MAX_MOVE)).clamp(1.0, extent),
            (origin.1 + (proposal.1 - origin.1).clamp(-MAX_MOVE, MAX_MOVE)).clamp(1.0, extent),
        );

        // A diagonal segment cannot cut the corner between two unsupported
        // blocks. Try a single-axis slide instead if the corner is blocked.
        let x_only = (target.0, origin.1);
        let y_only = (origin.0, target.1);
        let ok = |p| self.cell(p).is_some_and(|c| terrain_allows(species, c));
        if terrain_allows(species, origin_cell) {
            if ok(target) && (ok(x_only) || ok(y_only)) { return target; }
            if ok(x_only) { return x_only; }
            if ok(y_only) { return y_only; }
            return origin;
        }

        // Rescue uses only the four shared edges of the actor's current tile.
        // If none is viable, it waits for a real change to its habitat.
        let Some((x,y)) = tile(origin,self.world.side()) else { return origin };
        let x_center = f32::from(x)+0.5;
        let y_center = f32::from(y)+0.5;
        let mut best: Option<(i16, Point)> = None;
        for p in [(x_center-1.0,y_center),(x_center+1.0,y_center),
                  (x_center,y_center-1.0),(x_center,y_center+1.0)] {
            if p.0 < 1.0 || p.1 < 1.0 || p.0 > extent || p.1 > extent { continue; }
            let Some(c) = self.cell(p) else { continue };
            if !terrain_allows(species,c) { continue; }
            let discomfort = temperature_discomfort(species,c,season_temp_shift);
            if best.is_none_or(|(last,_)| discomfort < last) {
                best = Some((discomfort,p));
            }
        }
        if let Some((_,safe)) = best {
            let requested = (target.0-origin.0).hypot(target.1-origin.1).min(MAX_MOVE);
            let dx = safe.0-origin.0;
            let dy = safe.1-origin.1;
            let dist = dx.hypot(dy);
            let scale = if dist > requested && dist > 0.0 { requested/dist } else { 1.0 };
            let escape = (origin.0+dx*scale,origin.1+dy*scale);
            if tile(escape,self.world.side()) == Some((x,y)) || ok(escape) {
                return escape;
            }
        }
        origin
    }

    /// Withdraw at most one actual tile unit per call. Unsupported positions,
    /// absent stock, and fire do not produce energy or a successful pollination.
    pub fn feed(&mut self, species: SpeciesId, position: Point, season_temp_shift: i16) -> u16 {
        let Some((x,y)) = tile(position,self.world.side()) else { return 0 };
        let Some(cell) = self.cell(position) else { return 0 };
        let Some((source,gain)) = food_source(species,cell,season_temp_shift) else { return 0 };
        let coord = RegionCoord::from_tile(x,y);
        let Some(region) = self.world.cache.get_mut_if_resident(coord) else { return 0 };
        let cell = &mut region.cells[RegionCoord::local_index(x,y)];
        let stock = match source { Stock::Forage => &mut cell.forage, Stock::Magic => &mut cell.magic };
        if *stock == 0 { return 0; }
        *stock -= 1;
        cell.modified = true;
        region.dirty = true;
        if matches!(source,Stock::Forage) {
            let count = self.forage_debits.entry((x,y)).or_default();
            *count = count.saturating_add(1);
        }
        gain
    }

    /// Live shallow cells grow a small finite food stock; the consumer still
    /// withdraws a real unit. No nutrition is minted directly into an animal.
    pub fn grow_coastal_forage(&mut self) {
        let tick = self.world.tick;
        if tick % 8 != 0 { return; }
        let Some(regions) = &self.regions else { return; };
        for coord in regions {
            let Some(region) = self.world.cache.get_mut_if_resident(*coord) else { continue; };
            for (i, cell) in region.cells.iter_mut().enumerate() {
                if cell.biome == BiomeKind::Shallows && (25..=360).contains(&cell.water)
                    && cell.lava == 0 && cell.fire == 0 && cell.fertility >= 65
                    && cell.forage < 12 && (i as u64 + tick / 8) % 3 == 0
                {
                    cell.forage += 1;
                    cell.modified = true;
                    region.dirty = true;
                }
            }
        }
    }

    /// Renew inland forage only where the live water forms a small
    /// wetland. The existing marine/coastal rule remains separate.
    pub fn grow_wetland_forage(&mut self) {
        self.grow_wetland_forage_for_season(Season::LegacyCool);
    }

    /// Cool-weather freshwater recovery slows naturally, but never removes
    /// existing food. Wildlife still consumes real stock through `feed`.
    pub fn grow_wetland_forage_for_season(&mut self, season: Season) {
        let Some(interval) = season.wetland_renewal_interval() else { return; };
        let tick = self.world.tick;
        if tick % interval != 0 { return; }
        let Some(regions) = &self.regions else { return; };
        let mut growth = Vec::new();
        for &coord in regions {
            let Some(region) = self.world.cache.get(coord) else { continue };
            let (ox, oy) = coord.origin_tile();
            for (i, cell) in region.cells.iter().enumerate() {
                if cell.forage >= WETLAND_FORAGE_CAP || !wetland_water(*cell)
                    || cell.fertility < 65 || cell.moisture < 80
                    || (i as u64 + tick / interval) % 3 != 0
                {
                    continue;
                }
                let x = ox + (i % REGION_SIDE) as u16;
                let y = oy + (i / REGION_SIDE) as u16;
                let available = |tx, ty| {
                    regions.contains(&RegionCoord::from_tile(tx, ty))
                        .then(|| resident_cell(self.world, tx, ty)).flatten()
                };
                if has_wet_neighbors(x, y, available) { growth.push((coord, i)); }
            }
        }
        for (coord, idx) in growth {
            let Some(region) = self.world.cache.get_mut_if_resident(coord) else { continue };
            let cell = &mut region.cells[idx];
            cell.forage += 1;
            cell.modified = true;
            region.dirty = true;
        }
    }

    pub fn into_forage_debits(self) -> BTreeMap<(u16,u16),u16> {
        self.forage_debits
    }

    /// Permit birth only on a live compatible cell. This does not reserve or
    /// replenish any tile resource; parents must meet the BIOSPHERE energy gate.
    pub fn breeding_ok(&self, species: SpeciesId, position: Point, season_temp_shift: i16) -> bool {
        self.cell(position).is_some_and(|c| terrain_allows(species,c)
            && temperature_discomfort(species,c,season_temp_shift) == 0
            && match species.descriptor().trophic {
                TrophicClass::Pollinator | TrophicClass::Mystic => {
                    food_source(species,c,season_temp_shift).is_some()
                }
                _ => species.descriptor().is_aquatic
                    || (!c.biome.is_water() && c.water <= u16::from(WADE_MAX)),
            })
    }

    /// In this short strike radius, require a continuous suitable route along
    /// the segment. This prevents a terrestrial predator from taking prey
    /// through intervening flooded land or a swimmer striking across dry shore.
    pub fn can_reach_prey(&self, predator: SpeciesId, from: Point, to: Point) -> bool {
        if !self.locally_simulated(from) || !self.locally_simulated(to) { return false; }
        let d = (to.0-from.0,to.1-from.1);
        if d.0.hypot(d.1) > 2.0 { return false; }
        (0..=8).all(|i| {
            let a = i as f32 / 8.0;
            self.cell((from.0+a*d.0,from.1+a*d.1)).is_some_and(|c| terrain_allows(predator,c))
        })
    }
}

pub const WETLAND_FORAGE_CAP: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WetlandReport {
    Unavailable,
    UnsafeOrFrozen,
    NotInlandWater,
    TooShallowOrDeep,
    PoorSubstrate,
    Isolated,
    Forage { stock: u8 },
}

/// A read-only terrain report for visible/resident cells. No procedural
/// initialization or archived rehydration. Active simulation still requires
/// the selected region and its wet neighboring regions to be scheduled.
pub fn inspect_wetland(world: &OmnisphereWorld, x: u16, y: u16) -> WetlandReport {
    use WetlandReport::*;
    let Some(cell) = resident_cell(world, x, y) else { return Unavailable };
    if cell.fire > 0 || cell.lava > 0 || cell.biome == BiomeKind::FrozenLake {
        return UnsafeOrFrozen;
    }
    if cell.biome.is_water() { return NotInlandWater; }
    if !wetland_water(cell) { return TooShallowOrDeep; }
    if cell.fertility < 65 || cell.moisture < 80 { return PoorSubstrate; }
    if !has_wet_neighbors(x, y, |tx, ty| resident_cell(world, tx, ty)) {
        return Isolated;
    }
    Forage { stock: cell.forage }
}

fn resident_cell(world: &OmnisphereWorld, x: u16, y: u16) -> Option<RegionCell> {
    if !world.in_bounds(x, y) { return None; }
    let coord = RegionCoord::from_tile(x, y);
    world.cache.get(coord).map(|region| region.cells[RegionCoord::local_index(x,y)])
}

fn wetland_water(cell: RegionCell) -> bool {
    !cell.biome.is_water() && cell.biome != BiomeKind::FrozenLake
        && cell.lava == 0 && cell.fire == 0 && (25..=180).contains(&cell.water)
}

fn has_wet_neighbors(
    x: u16, y: u16, resident: impl Fn(u16, u16) -> Option<RegionCell>,
) -> bool {
    [x.checked_sub(1).map(|cx| (cx,y)), x.checked_add(1).map(|cx| (cx,y)),
     y.checked_sub(1).map(|cy| (x,cy)), y.checked_add(1).map(|cy| (x,cy))]
        .into_iter().flatten()
        .filter(|&(tx,ty)| resident(tx,ty).is_some_and(wetland_water))
        .take(2).count() == 2
}

fn tile(position: Point, side: u16) -> Option<(u16, u16)> {
    let extent = f32::from(side);
    ((0.0..extent).contains(&position.0) && (0.0..extent).contains(&position.1))
        .then_some((position.0 as u16,position.1 as u16))
}

fn terrain_allows(species: SpeciesId, cell: RegionCell) -> bool {
    if cell.fire > 0 || cell.lava > 0 { return false; }
    let desc = species.descriptor();
    if desc.is_aquatic {
        return cell.water > u16::from(WADE_MAX) && cell.biome != BiomeKind::FrozenLake;
    }
    desc.is_flying || (!cell.biome.is_water() && cell.water <= u16::from(WADE_MAX))
}

fn temperature_discomfort(species: SpeciesId, c: RegionCell, seasonal: i16) -> i16 {
    let desc=species.descriptor();
    let t=i16::from(c.temperature).saturating_add(seasonal).clamp(0,255);
    let lo=i16::from(desc.ideal_temp_min)-TEMPERATURE_GRACE;
    let hi=i16::from(desc.ideal_temp_max)+TEMPERATURE_GRACE;
    (lo-t).max(t-hi).max(0)
}

enum Stock { Forage, Magic }

fn food_source(species: SpeciesId, c: RegionCell, seasonal: i16) -> Option<(Stock,u16)> {
    if !terrain_allows(species,c) || temperature_discomfort(species,c,seasonal) > 0 {
        return None;
    }
    let desc=species.descriptor();
    let dry = c.water <= u16::from(WADE_MAX) && !c.biome.is_water();
    match desc.trophic {
        TrophicClass::Herbivore | TrophicClass::Omnivore
            if (desc.is_aquatic || dry) && (species != SpeciesId::GaleSwift || c.elevation >= BIRD_FEEDING_HEIGHT_MIN)
                => Some((Stock::Forage,5)),
        TrophicClass::Pollinator if dry && matches!(c.biome, BiomeKind::FlowerMeadow
            | BiomeKind::Grassland | BiomeKind::TemperateForest | BiomeKind::DenseJungle
            | BiomeKind::AetherGrove) => Some((Stock::Forage,3)),
        TrophicClass::Mystic if dry && (c.biome.is_magical()
            || species == SpeciesId::EmberDrake && c.biome == BiomeKind::VolcanicWasteland)
                => Some((Stock::Magic,4)),
        _ => None, // Carnivores eat prey. No new carcass resource here.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmogenesis::{WorldGenSettings,WorldSizePreset};
    fn fresh() -> OmnisphereWorld {
        OmnisphereWorld::new(WorldGenSettings {
            seed:4507, size:WorldSizePreset::Tiny, ..WorldGenSettings::default()
        },48)
    }
    fn field() -> RegionCell {
        RegionCell { biome:BiomeKind::Grassland, elevation:140, temperature:140,
            forage:3, magic:8, water:0, ..RegionCell::default() }
    }

    #[test]
    fn flooding_opens_the_route_for_fish_and_closes_it_for_walkers() {
        let mut world=fresh();
        for x in 128..=130 { *world.cell_mut(x,128).unwrap()=field(); }
        let origin=(128.9,128.5);
        let next=(129.2,128.5);
        let mut habitat=RealmHabitat::new(&mut world);
        assert_eq!(habitat.route(SpeciesId::VeldtGrazer,origin,next,0),next);
        assert_eq!(habitat.feed(SpeciesId::VeldtGrazer,next,0),5);
        assert_eq!(habitat.world.sample_or_cached(129,128).unwrap().forage,2);
        habitat.world.cell_mut(129,128).unwrap().water=20;
        assert_eq!(habitat.route(SpeciesId::VeldtGrazer,origin,next,0),origin);
        assert!(!habitat.can_reach_prey(SpeciesId::DuskProwler,origin,(130.0,128.5)));
        assert_eq!(habitat.feed(SpeciesId::VeldtGrazer,next,0),0);
        assert_eq!(habitat.feed(SpeciesId::ShoalGlimmer,next,0),5);
        assert_eq!(habitat.route(SpeciesId::GaleSwift,origin,next,0),next);
        assert_eq!(habitat.feed(SpeciesId::GaleSwift,next,0),0);
        assert!(habitat.route(SpeciesId::ShoalGlimmer,origin,next,0).0 > origin.0);
        assert_eq!(habitat.world.sample_or_cached(129,128).unwrap().forage,1);
        assert_eq!(habitat.feed(SpeciesId::ShoalGlimmer,next,0),5);
        assert_eq!(habitat.feed(SpeciesId::ShoalGlimmer,next,0),0);
        habitat.world.cell_mut(130,128).unwrap().water=20;
        let from_water=(129.8,128.5);
        assert_eq!(habitat.route(SpeciesId::ShoalGlimmer,from_water,(130.1,128.5),0),(130.1,128.5));
    }

    #[test]
    fn fire_rejection_and_paid_magic_survive_world_reopen() {
        let mut world=fresh();
        *world.cell_mut(128,128).unwrap()=field();
        *world.cell_mut(129,128).unwrap()=RegionCell { biome:BiomeKind::AetherGrove, ..field() };
        let a=(128.9,128.5);
        let b=(129.15,128.5);
        let mut habitat=RealmHabitat::new(&mut world);
        assert!(habitat.breeding_ok(SpeciesId::AmberPollinator,b,0));
        assert_eq!(habitat.feed(SpeciesId::AetherWisp,b,0),4);
        assert_eq!(habitat.world.sample_or_cached(129,128).unwrap().magic,7);
        habitat.world.cell_mut(129,128).unwrap().fire=8;
        assert_eq!(habitat.route(SpeciesId::GaleSwift,a,b,0),a);
        assert_eq!(habitat.feed(SpeciesId::AetherWisp,b,0),0);
        assert_eq!(habitat.feed(SpeciesId::AmberPollinator,b,0),0);
        assert!(!habitat.breeding_ok(SpeciesId::AmberPollinator,b,0));
        assert_eq!(habitat.world.sample_or_cached(129,128).unwrap().magic,7);
        let payload=habitat.world.export_dme5(vec![],vec![]).unwrap();
        let mut reopened=OmnisphereWorld::import_dme5(&payload,48).unwrap().0;
        // DME5 loads dirty chunks into archives until the active selector pins
        // the region; unpinned animals are intentionally dormant.
        let active = RegionCoord::from_tile(128,128);
        reopened.cache.ensure_resident(&reopened.settings,active);
        let mut restored=RealmHabitat::restricted(&mut reopened,BTreeSet::from([active]));
        assert!(restored.locally_simulated(b));
        assert_eq!(restored.route(SpeciesId::GaleSwift,a,b,0),a);
        assert_eq!(restored.feed(SpeciesId::AetherWisp,b,0),0);
        assert_eq!(restored.world.sample_or_cached(129,128).unwrap().magic,7);
        assert_eq!(restored.feed(SpeciesId::CanopyStag,(192.0,192.0),0),0);
        assert!(!restored.locally_simulated((192.0,192.0)));
        assert_eq!(restored.feed(SpeciesId::CanopyStag,(f32::NAN,192.0),0),0);
    }

    fn inland_pool(depth: u16) -> OmnisphereWorld {
        let mut world = fresh();
        for y in 124..=132 {
            for x in 124..=132 {
                *world.cell_mut(x,y).unwrap() = RegionCell {
                    water: depth, forage: 0, ..field()
                };
            }
        }
        world
    }

    fn wetland_regions(world: &mut OmnisphereWorld) -> BTreeSet<RegionCoord> {
        let regions: BTreeSet<_> = [(124,124),(128,124),(124,128),(128,128)]
            .into_iter().map(|(x,y)| RegionCoord::from_tile(x,y)).collect();
        for &coord in &regions { world.cache.ensure_resident(&world.settings, coord); }
        regions
    }

    fn wetland_ticks(
        world: &mut OmnisphereWorld, fauna: &mut crate::biosphere::BiosphereEcosystem, n: usize,
    ) -> u16 {
        let regions = wetland_regions(world);
        let mut eaten = 0;
        for _ in 0..n {
            world.tick += 1;
            let mut habitat = RealmHabitat::restricted(world, regions.clone());
            habitat.grow_wetland_forage();
            fauna.step_tick_with_habitat(0, &mut habitat);
            eaten += habitat.into_forage_debits().values().sum::<u16>();
        }
        eaten
    }

    #[test]
    fn wetland_real_forage_feeds_shoal_and_round_trips_without_new_schema() {
        use crate::biosphere::BiosphereEcosystem;
        let mut wet = inland_pool(90);
        let mut runoff = inland_pool(12);
        let mut shoal = BiosphereEcosystem::new(4507, wet.side(), 32);
        let mut control = BiosphereEcosystem::new(4507, wet.side(), 32);
        for fauna in [&mut shoal, &mut control] {
            fauna.spawn(SpeciesId::ShoalGlimmer,128.5,128.5,None).unwrap();
        }
        assert!(wetland_ticks(&mut wet, &mut shoal, 80) > 0);
        assert_eq!(wetland_ticks(&mut runoff, &mut control, 80),0);
        assert!(shoal.creatures.iter().any(|c| c.id == 1 && c.health > 0));
        assert!(!control.creatures.iter().any(|c| c.id == 1 && c.health > 0));

        let save = wet.export_dme5(vec![], vec![]).unwrap();
        let wildlife = shoal.encode_checkpoint();
        let mut cold = OmnisphereWorld::import_dme5(&save,48).unwrap().0;
        let mut cold_shoal = BiosphereEcosystem::decode_checkpoint(&wildlife,4507,wet.side()).unwrap();
        assert_eq!(wetland_ticks(&mut wet, &mut shoal, 48),
            wetland_ticks(&mut cold, &mut cold_shoal, 48));
        assert_eq!(wet.export_dme5(vec![], vec![]).unwrap(), cold.export_dme5(vec![], vec![]).unwrap());
        assert_eq!(shoal.encode_checkpoint(), cold_shoal.encode_checkpoint());
    }

    #[test]
    fn inland_eligibility_respects_scope_safety_drain_and_cap() {
        let mut world = inland_pool(90);
        let regions = wetland_regions(&mut world);
        let only = BTreeSet::from([RegionCoord::from_tile(128,128)]);
        // Only two neighboring wet cells, both in other regions.
        for (x,y) in [(129,128),(128,129)] {
            world.cell_mut(x,y).unwrap().water = 0;
        }
        assert_eq!(inspect_wetland(&world,128,128), WetlandReport::Forage { stock: 0 });
        for tick in (8..=96).step_by(8) {
            world.tick = tick;
            RealmHabitat::restricted(&mut world, only.clone()).grow_wetland_forage();
        }
        assert_eq!(inspect_wetland(&world,128,128), WetlandReport::Forage { stock: 0 });

        for tick in (104..=488).step_by(8) {
            world.tick = tick;
            RealmHabitat::restricted(&mut world, regions.clone()).grow_wetland_forage();
        }
        assert_eq!(inspect_wetland(&world,128,128), WetlandReport::Forage { stock: WETLAND_FORAGE_CAP });
        world.cell_mut(128,128).unwrap().water = u16::from(WADE_MAX);
        assert_eq!(inspect_wetland(&world,128,128), WetlandReport::TooShallowOrDeep);
        assert_eq!(RealmHabitat::restricted(&mut world, regions.clone())
            .feed(SpeciesId::ShoalGlimmer, (128.5,128.5), 0), 0);
        world.cell_mut(128,128).unwrap().fire = 1;
        assert_eq!(inspect_wetland(&world,128,128), WetlandReport::UnsafeOrFrozen);
        assert_eq!(inspect_wetland(&world,200,200), WetlandReport::Unavailable);
    }

    #[test]
    fn freeze_season_stops_real_regrowth_without_erasing_stock() {
        fn trial(season: Season) -> (u32,u8) {
            let mut w=inland_pool(90);
            let regions=wetland_regions(&mut w);
            w.cell_mut(128,128).unwrap().forage=2;
            for tick in 1..=72 {
                w.tick=tick;
                RealmHabitat::restricted(&mut w,regions.clone()).grow_wetland_forage_for_season(season);
            }
            let stock=w.sample_or_cached(128,128).unwrap().forage;
            let total=(124..=132).flat_map(|x|(124..=132).map(move |y|(x,y)))
                .map(|(x,y)|u32::from(w.sample_or_cached(x,y).unwrap().forage)).sum();
            (total,stock)
        }
        let (spring,_) = trial(Season::Spring);
        let (autumn,_) = trial(Season::Autumn);
        let (winter, kept) = trial(Season::Winter);
        assert_eq!((winter,kept),(2,2));
        assert!(spring>autumn && autumn>winter);
        assert_eq!(trial(Season::LegacyCool),trial(Season::Summer));
    }

    #[test]
    fn cold_rim_shoal_feeds_in_summer_not_winter_while_warm_pond_stays_suitable() {
        let trial=|base,season:Season| {
            let mut w=inland_pool(90);
            let regions=wetland_regions(&mut w);
            let cell=w.cell_mut(128,128).unwrap();
            cell.temperature=base;
            cell.forage=3;
            let mut habitat=RealmHabitat::restricted(&mut w,regions);
            let result=habitat.feed(SpeciesId::ShoalGlimmer,(128.5,128.5),season.temperature_shift());
            (result,w.sample_or_cached(128,128).unwrap().forage)
        };
        assert_eq!(trial(54,Season::Summer),(5,2));
        assert_eq!(trial(54,Season::Winter),(0,3));
        assert_eq!(trial(114,Season::Winter),(5,2));
    }
}
