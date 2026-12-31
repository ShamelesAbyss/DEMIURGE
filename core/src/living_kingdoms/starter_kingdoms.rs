//! Opt-in founder placement for newly configured Living Kingdoms only.
use super::*;
use crate::{
    civilization::{oikonomia::cardinal_neighbors, polis::TileStock},
    cosmogenesis::sample_tile,
    engine_bridge::DeterministicRng,
    omnisphere::region_cache::ResidentRegion,
};
use std::collections::VecDeque;

type Tile=(u16,u16);
const MAX_TEMP_REGIONS: usize=24;
const MIN_CAMP_DISTANCE: u32=14;
const SITE_RADIUS: u8=4;
const NEAR_GRID_RADIUS:i32=8;
const GLOBAL_GRID:u16=7;

#[derive(Clone,Copy,Debug)]
struct Site {
    point:Tile,
    culture:Culture,
    score:u32,
    near_center:bool,
}

/// Explicit tick-zero setup only. Builds up to ceil(density * 6 / 100)
/// settlements; never forces a camp into unsuitable terrain just to hit count.
pub fn seed_early_kingdoms(
    world:&mut OmnisphereWorld, kingdoms:&mut LivingKingdoms, density:u8,
) -> usize {
    if density == 0 || world.tick != 0 || !kingdoms.is_pristine()
        || kingdoms.civilization.seed != world.settings.seed
        || !world.cache.archived_dirty.is_empty()
        || world.cache.resident_coords().any(|coord| world.cache.get(*coord).is_some_and(|r|r.dirty))
    {
        return 0;
    }
    let target=(usize::from(density.min(100))*MAX_SETTLEMENTS).div_ceil(100);
    let mut sites=rank_sites(world);
    let mut selected:Vec<Site> = Vec::with_capacity(target);
    // Preserve resources/liveness: admission stays on the one authoritative
    // founder path; generation only ranks available positions ahead of it.
    while selected.len()<target {
        let existing=|site:&Site| selected.iter().any(|prev|prev.culture==site.culture);
        let Some((i,_))=sites.iter().enumerate().filter(|(_,site)|
            !selected.iter().any(|prev|distance(prev.point,site.point)<MIN_CAMP_DISTANCE)
        ).max_by_key(|(_,site)|(
            u32::from(selected.is_empty()&&site.near_center),
            u32::from(!existing(site)),
            site.score,
            std::cmp::Reverse(site.point),
        ))
        else {break};
        let site=sites.swap_remove(i);
        if kingdoms.found(world,site.culture,site.point.0,site.point.1).is_ok() {
            selected.push(site);
        }
    }
    selected.len()
}

fn rank_sites(world:&OmnisphereWorld)->Vec<Site> {
    let side=world.side();
    let middle=i32::from(side/2);
    let point=|x:i32,y:i32|(
        x.clamp(5,i32::from(side)-6) as u16,y.clamp(5,i32::from(side)-6) as u16,
    );
    let mut rng=DeterministicRng::new(world.settings.seed ^ 0x244e_2551_c951_0c1a);
    let mut candidates=BTreeSet::new();
    for dy in -NEAR_GRID_RADIUS..=NEAR_GRID_RADIUS {
        for dx in -NEAR_GRID_RADIUS..=NEAR_GRID_RADIUS {
            let jitter_x=rng.next_bounded(5) as i32-2;
            let jitter_y=rng.next_bounded(5) as i32-2;
            candidates.insert(point(middle+dx*5+jitter_x,middle+dy*5+jitter_y));
        }
    }
    let width=side/GLOBAL_GRID;
    for gy in 0..GLOBAL_GRID {
        for gx in 0..GLOBAL_GRID {
            for _ in 0..2 {
                let x=gx*width+rng.next_bounded(u64::from(width)) as u16;
                let y=gy*width+rng.next_bounded(u64::from(width)) as u16;
                candidates.insert(point(i32::from(x),i32::from(y)));
            }
        }
    }
    // Cheap climate/biome pass. Exact assessment below samples the actual
    // canonical region data; the preview fallback cannot invent inventory.
    let middle=(side/2,side/2);
    let mut ranked:Vec<_>=candidates.into_iter().filter_map(|p| {
        let c=sample_tile(&world.settings,p.0,p.1);
        let culture=match c.biome {
            BiomeKind::Grassland | BiomeKind::FlowerMeadow => Culture::Human,
            BiomeKind::TemperateForest | BiomeKind::AetherGrove => Culture::Elf,
            BiomeKind::DenseJungle => Culture::Orc,
            BiomeKind::RockyFoothills | BiomeKind::CrystalSteppe => Culture::Dwarf,
            BiomeKind::Marshland => Culture::Goblin,
            _ => return None,
        };
        if c.river_flow>=120 || !(45..=220).contains(&c.temperature) {return None;}
        let center=distance(middle,p);
        let rank=u32::from(center<=45)*30
            +(24-center.min(240)/10)
            +if matches!(c.biome,BiomeKind::TemperateForest | BiomeKind::DenseJungle) {8} else {0};
        Some((rank,p,culture,center<=45))
    }).collect();
    ranked.sort_unstable_by_key(|(rank,p,_,_)|(std::cmp::Reverse(*rank),*p));
    let mut sampler=StarterTerrain {world,pristine:BTreeMap::new()};
    let mut sites=Vec::new();
    for (rank,point,culture,near_center) in ranked {
        if let Some(score)=assess(&mut sampler,point) {
            sites.push(Site{point,culture,score:rank+score,near_center});
        }
    }
    sites
}

struct StarterTerrain<'a> {
    world:&'a OmnisphereWorld,
    pristine:BTreeMap<RegionCoord, ResidentRegion>,
}

impl StarterTerrain<'_> {
    fn cell(&mut self,x:u16,y:u16)->Option<RegionCell> {
        if !self.world.in_bounds(x,y) {return None;}
        let coord=RegionCoord::from_tile(x,y);
        if let Some(r)=self.world.cache.get(coord) {
            return Some(r.cells[RegionCoord::local_index(x,y)]);
        }
        if !self.pristine.contains_key(&coord) && self.pristine.len()>=MAX_TEMP_REGIONS {return None;}
        let region=self.pristine.entry(coord).or_insert_with(||ResidentRegion::generate(&self.world.settings,coord,0));
        Some(region.cells[RegionCoord::local_index(x,y)])
    }
}

fn assess(samples:&mut StarterTerrain<'_>,site:Tile)->Option<u32> {
    let anchor=samples.cell(site.0,site.1)?;
    if !passable(anchor) || anchor.fertility<70 || anchor.forage<4 {return None;}
    let mut queue=VecDeque::from([(site,0)]);
    let mut seen=BTreeSet::from([site]);
    let (mut food,mut wood,mut dry)=(0,0,0);
    while let Some((p,n))=queue.pop_front() {
        let Some(cell)=samples.cell(p.0,p.1).filter(|c|passable(*c)) else {continue;};
        let (tile,biome)=survey::project_cell(cell);
        let stock=TileStock::from_biome_and_tile(biome,&tile);
        food+=u32::from(stock.food_remaining());
        wood+=u32::from(stock.wood_remaining());
        dry+=1;
        if n<SITE_RADIUS {
            for next in cardinal_neighbors(p.0,p.1) {
                if seen.insert(next) {queue.push_back((next,n+1));}
            }
        }
    }
    if dry<12 || food<18 || wood<8 {return None;}
    Some(food.min(60)/3+wood.min(32)/3+dry.min(30)/3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{civilization::memoria::EventKind,cosmogenesis::{WorldArchetype,WorldGenSettings,WorldSizePreset}};

    fn fresh(seed:u64,size:WorldSizePreset)->(OmnisphereWorld,LivingKingdoms) {
        (OmnisphereWorld::new(WorldGenSettings {
            seed,size,archetype:WorldArchetype::Continents,..WorldGenSettings::default()
        },12),LivingKingdoms::new(seed))
    }

    #[test]
    fn zero_density_has_no_residency_or_simulation_effect() {
        let (mut world,mut realms)=fresh(4507,WorldSizePreset::Tiny);
        let prior=realms.encode_checkpoint();
        let world_prior=world.export_dme5(prior.clone(),vec![]).unwrap();
        assert_eq!(world.cache.resident_len(),0);
        assert_eq!(seed_early_kingdoms(&mut world,&mut realms,0),0);
        assert_eq!(world.cache.resident_len(),0);
        assert_eq!(realms.encode_checkpoint(),prior);
        assert_eq!(world.export_dme5(prior,vec![]).unwrap(),world_prior);
    }

    #[test]
    fn exact_seeded_camps_replay_and_citizens_work() {
        let (mut world,mut realms)=fresh(4507,WorldSizePreset::Tiny);
        let (mut twin,mut copy)=fresh(4507,WorldSizePreset::Tiny);
        let count=seed_early_kingdoms(&mut world,&mut realms,65);
        assert_eq!(count,4);
        assert_eq!(seed_early_kingdoms(&mut twin,&mut copy,65),count);
        assert_eq!(realms.encode_checkpoint(),copy.encode_checkpoint());
        assert_eq!(world.export_dme5(vec![],vec![]).unwrap(),twin.export_dme5(vec![],vec![]).unwrap());
        let towns: Vec<_>=realms.civilization.polis.iter().collect();
        assert!(towns.iter().all(|town| {
            town.founded_tick==0 && town.inventory.food>0
                && world.sample_or_cached(town.site.0,town.site.1).is_some_and(passable)
        }));
        for (i,town) in towns.iter().enumerate() {
            assert!(towns[..i].iter().all(|other|distance(town.site,other.site)>=MIN_CAMP_DISTANCE));
        }
        assert!(realms.cultures.values().any(|c| Some(c)!=realms.cultures.values().next()));
        assert_eq!(realms.civilization.chronicle.recent_events().iter()
            .filter(|e|e.kind==EventKind::SettlementFounded).count(),count);
        assert_eq!(seed_early_kingdoms(&mut world,&mut realms,100),0);
        let fauna=BiosphereEcosystem::new(4507,world.side(),32);
        let mut gathered=0;
        for _ in 0..24 {
            world.tick+=1;
            let progress=realms.step(&mut world,&fauna);
            gathered+=progress.food_delivered+progress.wood_delivered;
        }
        assert!(gathered>0);
        assert!(realms.civilization().validate());
    }

    #[test]
    fn titanic_world_keeps_finite_site_and_constellation_budgets() {
        let (mut world,mut realms)=fresh(4507,WorldSizePreset::Titanic);
        let count=seed_early_kingdoms(&mut world,&mut realms,100);
        assert!((2..=6).contains(&count));
        assert!(world.cache.resident_len()<=MAX_PINNED_REGIONS);
        assert!(realms.pinned_regions(world.side()).len()<=MAX_PINNED_REGIONS);
        assert_eq!(realms.civilization.polis.len(),count);

        let (mut world,mut realms)=fresh(4507,WorldSizePreset::Tiny);
        world.tick=1;
        assert_eq!(seed_early_kingdoms(&mut world,&mut realms,100),0);
        assert_eq!(world.cache.resident_len(),0);
    }

    #[test]
    fn configured_fjordland_profile_has_living_starter_camps() {
        let mut world=OmnisphereWorld::new(WorldGenSettings {
            seed:4507,size:WorldSizePreset::Tiny,archetype:WorldArchetype::Fjordlands,
            land_water_ratio:74,starting_civ_density:100,..WorldGenSettings::default()
        },48);
        world.stream_around_camera(128,128,2);
        let mut realms=LivingKingdoms::new(4507);
        let count=seed_early_kingdoms(&mut world,&mut realms,100);
        eprintln!("Fjordlands seed4507 land74: {count} camps");
        assert!(count>0);
        assert_eq!(realms.civilization.polis.len(),count);
    }
}
