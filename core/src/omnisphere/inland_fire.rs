//! Fictional tile-fire propagation for Living Kingdoms. Interior and seams
//! share one resident-only snapshot; the historical seam path stays separate.
use std::collections::BTreeMap;

use super::region_cache::{REGION_CELLS, REGION_SIDE, RegionCache, RegionCell, RegionCoord};

type Tile = (u16,u16);
const MAX_SCAN_CELLS: usize = REGION_CELLS * 48;
const MAX_SOURCES: usize = 192;
const MAX_IGNITIONS: usize = 96;
const DIRECTIONS: [(i16,i16);4] = [(0,-1),(1,0),(0,1),(-1,0)];

#[derive(Default)]
pub(super) struct FireSpread {
    pub interior: u64,
    pub seams: u64,
}

// Use the existing abstract moisture/water and timber fields, not a new fuel
// inventory. A water boundary or cleared tile cannot transfer the fire.
fn dry_fuel(cell: &RegionCell) -> bool {
    cell.timber > 0 && cell.water < 10 && cell.moisture < 160 && cell.lava == 0
}

pub(super) fn step(cache: &mut RegionCache, tick: u64) -> FireSpread {
    let mut spread = FireSpread::default();
    let coords: Vec<_> = cache.resident_coords().copied().collect();
    let count = coords.len()*REGION_CELLS;
    if count == 0 { return spread; }
    let mut destination = BTreeMap::<Tile,(u8,bool)>::new();
    let start = (tick.wrapping_mul(1543) % count as u64) as usize;
    let mut examined = 0;
    {
        let at = |(x,y)| cache.get(RegionCoord::from_tile(x,y))
            .map(|r| &r.cells[RegionCoord::local_index(x,y)]);
        for n in 0..count.min(MAX_SCAN_CELLS) {
            let scan = (start+n) % count;
            let coord = coords[scan / REGION_CELLS];
            let i = scan % REGION_CELLS;
            let Some(region) = cache.get(coord) else { continue; };
            let source = &region.cells[i];
            if source.fire < 20 || !dry_fuel(source) { continue; }
            if examined == MAX_SOURCES || destination.len() == MAX_IGNITIONS { break; }
            examined += 1;
            let (ox,oy) = coord.origin_tile();
            let from = (ox+(i%REGION_SIDE) as u16, oy+(i/REGION_SIDE) as u16);
            let rotation = ((u64::from(from.0)^u64::from(from.1)^tick)&3) as usize;
            for &(sx,sy) in DIRECTIONS.iter().cycle().skip(rotation).take(4) {
                let (Some(x),Some(y))=(from.0.checked_add_signed(sx),from.1.checked_add_signed(sy))
                else { continue; };
                let to=(x,y);
                if destination.contains_key(&to) { continue; }
                if at(to).is_some_and(|t| t.fire == 0 && dry_fuel(t)) {
                    // A young flame is deliberately strong enough to spread
                    // on a later tick, but the current plan never sees it.
                    destination.insert(to,((source.fire/2).clamp(26,48),coord!=RegionCoord::from_tile(x,y)));
                    break;
                }
            }
        }
    }
    // Stable commit into already-loaded regions with no access/LRU touches.
    let mut by_region = BTreeMap::<RegionCoord,Vec<(usize,u8,bool)>>::new();
    for ((x,y),(ignite,seam)) in destination {
        by_region.entry(RegionCoord::from_tile(x,y)).or_default()
            .push((RegionCoord::local_index(x,y),ignite,seam));
    }
    for (coord,region) in cache.iter_resident_mut() {
        let Some(changes)=by_region.remove(coord) else { continue; };
        for (i,ignite,seam) in changes {
            let cell=&mut region.cells[i];
            cell.fire=ignite;
            cell.modified=true;
            if seam { spread.seams+=1; } else { spread.interior+=1; }
        }
        region.dirty=true;
    }
    spread
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cosmogenesis::{BiomeKind,WorldGenSettings},omnisphere::OmnisphereWorld};

    fn lane(x: u16, water: u16) -> OmnisphereWorld {
        let mut w=OmnisphereWorld::new(WorldGenSettings::default(),8);
        for y in 39..=41 {
            for px in x-1..=x+4 {
                *w.cell_mut(px,y).unwrap()=RegionCell {
                    biome:BiomeKind::TemperateForest, elevation:100,
                    timber:if y==40 && (x..=x+3).contains(&px) { 12 } else { 0 },
                    moisture:40, modified:true, ..RegionCell::default()
                };
            }
        }
        let source=w.cell_mut(x,40).unwrap();
        source.fire=38;
        w.cell_mut(x+1,40).unwrap().water=water;
        w
    }

    fn fire(w: &OmnisphereWorld,x:u16) -> u8 { w.sample_or_cached(x,40).unwrap().fire }

    #[test]
    fn actual_forest_fire_creeps_one_tile_and_reopens_exactly() {
        let mut w=lane(29,0);
        let mut legacy=lane(29,0);
        legacy.step_tick(None);
        assert_eq!(fire(&legacy,30),0,"legacy intra-region remains untouched");
        w.step_tick_with_inland_flow(None);
        assert_eq!(fire(&w,29),36);
        assert!(fire(&w,30)>0);
        assert_eq!(fire(&w,31),0);
        assert_eq!(w.sample_or_cached(30,40).unwrap().timber,12,"no same-tick burning of an ignition");
        let bytes=w.export_dme5(vec![],vec![]).unwrap();
        let (mut reopened,_,_)=OmnisphereWorld::import_dme5(&bytes,8).unwrap();
        for c in w.cache.resident_coords() {
            reopened.cache.ensure_resident(&reopened.settings,*c);
        }
        for _ in 0..6 {
            w.step_tick_with_inland_flow(None);
            reopened.step_tick_with_inland_flow(None);
            assert_eq!(w.export_dme5(vec![],vec![]).unwrap(),reopened.export_dme5(vec![],vec![]).unwrap());
        }
        assert!(fire(&w,32)>0);
        assert_eq!(fire(&w,33),0,"no fuel outside lane");
        assert!(w.sample_or_cached(31,40).unwrap().timber<12);
    }

    #[test]
    fn player_rain_and_quench_affect_the_actual_fire_plan() {
        use crate::{biosphere::BiosphereEcosystem,divinity::{BrushSize,PowerId,PowerIntensity,cast_power}};
        let mut r=lane(31,0);
        let mut ecosystem=BiosphereEcosystem::new(r.settings.seed,r.side(),8);
        let barrier=r.cell_mut(32,40).unwrap();
        // Single rain adds 25 moisture, crossing the dry-fuel threshold.
        barrier.moisture=150;
        let _=cast_power(PowerId::Rain,&mut r,&mut ecosystem,32,40,BrushSize::Single,PowerIntensity::Gentle);
        r.step_tick_with_inland_flow(None);
        assert_eq!(fire(&r,32),0);
        assert_eq!(fire(&r,33),0);

        let mut q=lane(31,0);
        let out=cast_power(PowerId::Quench,&mut q,&mut ecosystem,31,40,BrushSize::Single,PowerIntensity::Gentle);
        assert_eq!(out.tiles_changed,1);
        q.step_tick_with_inland_flow(None);
        assert_eq!(fire(&q,31),0);
        assert_eq!(fire(&q,32),0);
    }

    #[test]
    fn resident_seam_has_one_path_and_wet_preexisting_fire_quenches() {
        let mut dry=lane(31,0);
        dry.step_tick_with_inland_flow(None);
        assert_eq!(dry.seam_transfers,1);
        assert!(fire(&dry,32)>0);
        assert_eq!(fire(&dry,33),0);

        let mut wet=lane(31,12);
        // Dampness from rain persists even if the water pass lowers depth in
        // this tick. A wet neighbor cannot receive or bypass this flame.
        let barrier=wet.cell_mut(32,40).unwrap();
        barrier.moisture=255;
        barrier.fire=30;
        barrier.water=40;
        let resident=wet.cache.resident_len();
        wet.step_tick_with_inland_flow(None);
        assert_eq!(wet.cache.resident_len(),resident);
        assert_eq!(fire(&wet,32),0);
        assert_eq!(fire(&wet,33),0);
    }
}
