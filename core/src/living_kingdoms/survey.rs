//! Read-only site survey for the Apotheosis Life inspector.
use super::{
    Biome, BiomeKind, LAIR_RADIUS, LivingKingdoms, MAX_SETTLEMENTS, OmnisphereWorld,
    RegionCell, RegionCoord, SurfaceTile, WADE_MAX, distance, passable,
};
use crate::{
    civilization::polis::{MIN_SETTLEMENT_SPACING, ResourceKind, TileStock},
    omnisphere::region_cache::ResidentRegion,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const WALK_LIMIT: u8 = 4;

impl LivingKingdoms {
    /// Local naturally walkable stocks, not an estimate of job throughput.
    /// Existing bridges are deliberately outside this small natural-site survey.
    pub fn survey_site(&self, world: &OmnisphereWorld, x: u16, y: u16) -> String {
        let start = (x, y);
        let mut terrain = SurveyTerrain { world, pristine: BTreeMap::new() };
        let Some(center) = terrain.cell(x, y) else {
            return "Site survey: outside realm.".into();
        };
        let foundation = if self.cultures.len() >= MAX_SETTLEMENTS {
            "founder limit reached"
        } else if self.sites().any(|site| distance(site,start) < u32::from(MIN_SETTLEMENT_SPACING)) {
            "too near a settlement"
        } else if !passable(center) {
            "needs dry, safe ground"
        } else if self.lairs.iter().any(|lair| distance((lair.x,lair.y),start) <= u32::from(LAIR_RADIUS)) {
            "too near a lair"
        } else {
            "founders can settle"
        };
        if !passable(center) {
            return format!("Site survey: {foundation}. No dry foot access.");
        }

        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([(start, center, 0)]);
        let mut totals = [0u32; 4];
        let mut count = 0;
        while let Some(((tx,ty),cell,depth)) = queue.pop_front() {
            count += 1;
            let (tile, biome) = project_cell(cell);
            let mut stock = self.civilization.ledger.get(tx,ty).copied()
                .unwrap_or_else(|| TileStock::from_biome_and_tile(biome, &tile));
            // Same reconciliation as ledger.ensure(), on a local copy only.
            stock.observe_live_fire(biome, &tile);
            for (sum, kind) in totals.iter_mut().zip([
                ResourceKind::Food,ResourceKind::Wood,ResourceKind::Stone,ResourceKind::Ore
            ]) {
                *sum += u32::from(stock.remaining(kind));
            }
            if depth >= WALK_LIMIT {
                continue;
            }
            let neighbors = [
                tx.checked_sub(1).map(|nx| (nx,ty)),
                tx.checked_add(1).map(|nx| (nx,ty)),
                ty.checked_sub(1).map(|ny| (tx,ny)),
                ty.checked_add(1).map(|ny| (tx,ny)),
            ];
            for (nx,ny) in neighbors.into_iter().flatten() {
                if seen.insert((nx,ny)) && let Some(next) = terrain.cell(nx,ny)
                    && passable(next) {
                    queue.push_back(((nx,ny),next,depth+1));
                }
            }
        }
        let [food, wood, stone, ore] = totals;
        let access = if count == 1 { " (no exit)" } else { "" };
        format!("Site survey: {foundation}. Dry foot access{access}, 4 steps: food {food}, wood {wood}, stone {stone}, ore {ore}.")
    }
}

/// Exact local region recipe without touching global LRU or dirty archives.
/// At most four pristine regions intersect the nine-by-nine inspection window.
struct SurveyTerrain<'a> {
    world: &'a OmnisphereWorld,
    pristine: BTreeMap<RegionCoord, ResidentRegion>,
}

impl SurveyTerrain<'_> {
    fn cell(&mut self, x: u16, y: u16) -> Option<RegionCell> {
        if !self.world.in_bounds(x,y) { return None; }
        let coord = RegionCoord::from_tile(x,y);
        if self.world.cache.get(coord).is_some() || self.world.cache.archived_dirty.contains_key(&coord) {
            return self.world.sample_or_cached(x,y);
        }
        let data = self.pristine.entry(coord)
            .or_insert_with(|| ResidentRegion::generate(&self.world.settings, coord, 0));
        Some(data.cells[RegionCoord::local_index(x,y)])
    }
}

/// Project exactly the units the Pantheon ledger recognizes; climate labels
/// not backed by that ledger introduce no bonus.
pub(super) fn project_cell(cell: RegionCell) -> (SurfaceTile, Biome) {
    let biome = match cell.biome {
        BiomeKind::DeepOcean => Biome::DeepOcean,
        BiomeKind::Shallows | BiomeKind::FrozenLake => Biome::Shallows,
        BiomeKind::Beach | BiomeKind::Desert => Biome::Sand,
        BiomeKind::TemperateForest | BiomeKind::DenseJungle => Biome::Forest,
        BiomeKind::RockyFoothills | BiomeKind::CrystalSteppe => Biome::Hills,
        BiomeKind::Mountain => Biome::Mountain,
        BiomeKind::SnowPeak => Biome::Snow,
        BiomeKind::VolcanicWasteland => Biome::Lava,
        _ => Biome::Grass,
    };
    let tile = SurfaceTile {
        elevation: i16::from(cell.elevation),
        water: if cell.biome.is_water() {
            cell.water.max(u16::from(WADE_MAX) + 1)
        } else {
            cell.water
        },
        lava: u16::from(cell.lava),
        burning: cell.fire > 0,
        fuel: if biome == Biome::Forest {
            (u16::from(cell.timber) * 3).min(u16::from(cell.forage) * 8)
        } else {
            u16::from(cell.forage) * 3
        },
        stone: u16::from(cell.elevation.saturating_sub(120)) / 3,
    };
    (tile,biome)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmogenesis::{WorldGenSettings,WorldSizePreset};
    fn setup() -> OmnisphereWorld {
        OmnisphereWorld::new(
            WorldGenSettings { seed:4507,size:WorldSizePreset::Tiny,..WorldGenSettings::default() }, 12,
        )
    }

    #[test]
    fn dry_site_can_be_legal_but_cut_off_from_ore_and_wood() {
        let mut world=setup();
        let kin=LivingKingdoms::new(4507);
        for y in 119..=129 {
            for x in 119..=129 {
                *world.cell_mut(x,y).unwrap()=RegionCell {
                    biome:BiomeKind::RockyFoothills,water:0,elevation:180,forage:10,
                    fertility:128,fire:0,lava:0,modified:true,..RegionCell::default()
                };
            }
        }
        let center=(124,124);
        *world.cell_mut(center.0,center.1).unwrap()=RegionCell {
            biome:BiomeKind::Grassland,water:0,fire:0,lava:0,elevation:120,forage:9,
            modified:true,..RegionCell::default()
        };
        let open=kin.survey_site(&world,center.0,center.1);
        assert!(open.contains("founders can settle") && open.contains("ore 240"), "{open}");
        for (x,y) in [(123,124),(125,124),(124,123),(124,125)] {
            world.cell_mut(x,y).unwrap().water=80;
        }
        let cut=kin.survey_site(&world,center.0,center.1);
        assert_eq!(cut,"Site survey: founders can settle. Dry foot access (no exit), 4 steps: food 9, wood 0, stone 0, ore 0.");
    }

    #[test]
    fn survey_uses_conserved_stock_without_warming_cache_or_changing_saves() {
        let mut world=setup();
        let mut kin=LivingKingdoms::new(4507);
        for y in 123..=125 {
            for x in 123..=125 {
                *world.cell_mut(x,y).unwrap()=RegionCell {
                    biome:BiomeKind::Grassland,water:80,..RegionCell::default()
                };
            }
        }
        *world.cell_mut(124,124).unwrap()=RegionCell {
            biome:BiomeKind::Grassland,water:0,forage:38,elevation:120,..RegionCell::default()
        };
        let (tile,biome)=project_cell(world.sample_or_cached(124,124).unwrap());
        let mut stock=TileStock::from_biome_and_tile(biome,&tile);
        assert_eq!(stock.take(ResourceKind::Food,32),32);
        kin.civilization.ledger.insert_exact(124,124,stock);
        let epochs = |world:&OmnisphereWorld| world.cache.iter_resident().map(|(&coord,r)|(coord,r.last_access_seq,r.dirty)).collect::<Vec<_>>();
        let marks=epochs(&world);
        let bytes=kin.encode_checkpoint();
        let world_hash=world.state_hash();
        let archives=world.cache.archived_dirty.clone();
        let stocked=kin.survey_site(&world,124,124);
        assert!(stocked.contains("food 6, wood 0"),"{stocked}");
        let remote=kin.survey_site(&world,192,192);
        assert_eq!(remote,kin.survey_site(&world,192,192));
        assert_eq!(marks,epochs(&world));
        assert_eq!(bytes,kin.encode_checkpoint());
        assert_eq!(world_hash,world.state_hash());
        assert_eq!(archives,world.cache.archived_dirty);
    }
}
