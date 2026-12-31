//! Opt-in Flood Refuge migration for the Apotheosis civilization tick.
//! Uses the existing DMCV Relocate goal and target/home fields; no new schema.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{
    CivilizationState,
    hominis::{ActionGoal, CitizenAnimState, MemoryBank, Occupation},
    ids::{BuildingId, InhabitantId, SettlementId},
    memoria::EventKind,
    oikonomia::{cardinal_neighbors, is_tile_passable},
    surface_access::WorldSurfaceAccess,
};

const MAX_PLANS: usize = 8;
const MAX_ROUTE_NODES: usize = 128;
const REFUGE_MINIMUM_MEALS: u32 = 8;

type Tile = (u16, u16);

/// Shared across one opt-in civilization tick: existing journeys have a
/// separate budget, so dead-end searches cannot starve them of pathfinding.
pub struct RefugeBudget {
    new_routes: usize,
    continuing_routes: usize,
}
impl Default for RefugeBudget {
    fn default() -> Self {
        Self { new_routes: 12, continuing_routes: MAX_PLANS }
    }
}

#[derive(Clone, Copy)]
struct Plan {
    settlement: SettlementId,
    site: Tile,
    home: BuildingId,
}

fn peaceful(civ: &CivilizationState, source: SettlementId, dest: SettlementId) -> bool {
    let (Some(source_site),Some(dest_site))=(civ.polis.get(source),civ.polis.get(dest)) else { return false };
    if source_site.polity_id.is_some() && source_site.polity_id == dest_site.polity_id {
        return true;
    }
    civ.diplomacy.get(source,dest).is_some_and(|pair| pair.treaty.is_peaceful())
}

fn receiving_plan(civ: &CivilizationState, surface: &dyn WorldSurfaceAccess, source: SettlementId,
                  dest: SettlementId, resident: InhabitantId) -> Option<Plan> {
    let place = civ.polis.get(dest)?;
    if source == dest || place.is_abandoned() || place.risk.site_burning || place.risk.site_lava
        || !surface.is_terrain_walkable(place.site.0,place.site.1) || !peaceful(civ,source,dest) {
        return None;
    }
    let reserved = civ.inhabitants.iter().filter(|c| c.id != resident && c.health > 0
        && c.goal == ActionGoal::Relocate && c.target_settlement == Some(dest)).count();
    let expected = usize::from(place.population_count).saturating_add(reserved);
    if expected >= usize::from(place.housing_capacity)
        || place.inventory.food < REFUGE_MINIMUM_MEALS + expected as u32 + 1 {
        return None;
    }
    let home = civ.buildings.iter()
        .filter(|b| b.settlement_id == dest && b.stage.is_operational()
            && b.kind.housing_bonus() > 0 && surface.is_terrain_walkable(b.x,b.y))
        .filter(|b| {
            let residents = civ.inhabitants.iter().filter(|c| c.health > 0
                && ((c.settlement_id == dest && c.home == Some(b.id))
                || (c.id != resident && c.goal == ActionGoal::Relocate
                    && c.target_settlement == Some(dest) && c.target_building == Some(b.id)))).count();
            residents < usize::from(b.kind.housing_bonus())
        })
        .min_by_key(|b| b.id)?;
    Some(Plan {settlement:dest, site:(home.x,home.y), home:home.id})
}

fn distressed(civ: &CivilizationState, surface: &dyn WorldSurfaceAccess, id: SettlementId) -> bool {
    let Some(settlement) = civ.polis.get(id) else { return false };
    let flood = surface.live_tile(settlement.site.0,settlement.site.1)
        .is_some_and(|tile| tile.water > 4);
    let insufficient_food = settlement.inventory.food < u32::from(settlement.population_count);
    settlement.famine_ticks >= 12 || ((flood || settlement.risk.flood_cut_routes) && insufficient_food)
}

fn eligible(civ: &CivilizationState, index: usize) -> bool {
    let Some(person) = civ.inhabitants.get(index) else { return false };
    person.health > 0 && person.occupation != Occupation::Leader
        && person.carry.is_empty() && person.trade_return_kind.is_none()
        && !matches!(person.goal,ActionGoal::TradeOutbound|ActionGoal::TradeReturn|ActionGoal::ReturnCargo)
        && !civ.polities.iter().any(|p| p.leader == Some(person.id))
        && civ.polis.get(person.settlement_id).is_some_and(|site|
            site.leader != Some(person.id) && !site.is_abandoned())
}

fn cancel_plan(civ: &mut CivilizationState, index: usize) {
    let person=&mut civ.inhabitants[index];
    person.goal=ActionGoal::Idle;
    person.target_settlement=None;
    person.target_building=None;
    person.target_tile=(person.x,person.y);
    person.work_ticks=0;
}

/// Handle an existing or newly eligible refuge resident. Call only from the
/// opt-in Living Kingdoms tick, after immediate hazard/death handling but
/// before normal work/needs selection. Returns true when the action is owned
/// by this subsystem this tick. Neither origins nor receivers gain free food.
pub fn step_resident(civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess,
                     bridges: &BTreeSet<Tile>, index: usize, tick: u64, budget: &mut RefugeBudget,
                     compatible: &dyn Fn(SettlementId,SettlementId) -> bool) -> bool {
    let Some(person)=civ.inhabitants.get(index) else { return false };
    let (source,pos,resident)=(person.settlement_id,(person.x,person.y),person.id);
    let old_plan = person.goal == ActionGoal::Relocate;
    if !eligible(civ,index) {
        if old_plan { cancel_plan(civ,index); }
        return false;
    }
    if old_plan {
        let Some(target)=civ.inhabitants[index].target_settlement else {
            cancel_plan(civ,index); return false;
        };
        let target_exists=civ.polis.get(target).is_some_and(|p| !p.is_abandoned());
        if !target_exists || !compatible(source,target) || !peaceful(civ,source,target) {
            cancel_plan(civ,index); return false;
        }
        if budget.continuing_routes == 0 { return true; }
        budget.continuing_routes -= 1;
        if let Some(plan)=receiving_plan(civ,surface,source,target,resident)
            && let Some(movement)=route(surface,bridges,pos,plan.site) {
            execute(civ,surface,index,tick,plan,movement);
        }
        // Route temporarily flooded, house damaged, or stocks consumed:
        // wait where we are, keep the plan and never fake arrival.
        return true;
    }
    if budget.new_routes == 0 || !distressed(civ,surface,source) { return false; }
    let pending=civ.inhabitants.iter().filter(|c| c.health > 0 && c.goal==ActionGoal::Relocate).count();
    if pending >= MAX_PLANS { return false; }

    let mut options=civ.polis.iter()
        .filter(|site| compatible(source,site.id))
        .filter_map(|site| receiving_plan(civ,surface,source,site.id,resident))
        .collect::<Vec<_>>();
    options.sort_by_key(|plan|(distance(pos,plan.site),plan.settlement));
    for plan in options {
        if budget.new_routes==0 { break; }
        budget.new_routes -= 1;
        let Some(movement)=route(surface,bridges,pos,plan.site) else { continue };
        execute(civ,surface,index,tick,plan,movement);
        return true;
    }
    false
}

fn execute(civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess, index: usize,
           tick:u64, plan:Plan, movement: Option<Tile>) {
    let person=&mut civ.inhabitants[index];
    person.goal=ActionGoal::Relocate;
    person.target_settlement=Some(plan.settlement);
    person.target_building=Some(plan.home);
    person.target_tile=plan.site;
    person.work_ticks=0;
    if let Some((x,y))=movement {
        if x!=person.x { person.facing_west=x<person.x; }
        (person.x,person.y)=(x,y);
        person.energy=person.energy.saturating_sub(1);
        person.anim=CitizenAnimState::Walk;
        civ.ledger.record_traffic(surface,x,y);
        return;
    }
    let source=person.settlement_id;
    let resident=person.id;
    person.settlement_id=plan.settlement;
    person.home=Some(plan.home);
    person.workplace=None;
    person.memories.remember(MemoryBank::SignificantEvent,plan.site.0,plan.site.1,40,tick);
    cancel_plan(civ,index);
    if let Some(from)=civ.polis.get_mut(source) {
        from.population_count=from.population_count.saturating_sub(1);
    }
    if let Some(to)=civ.polis.get_mut(plan.settlement) {
        to.population_count=to.population_count.saturating_add(1);
    }
    civ.chronicle.record(tick,EventKind::Migration,Some(source),Some(plan.settlement),Some(resident),1);
}

fn distance(a:Tile,b:Tile)->u32 { u32::from(a.0.abs_diff(b.0))+u32::from(a.1.abs_diff(b.1)) }

/// A checked full route with an optional first step (None means at site).
/// Disconnected and bounded-out searches both return None, never a greedy step.
fn route(surface: &dyn WorldSurfaceAccess, bridges: &BTreeSet<Tile>, start:Tile, goal:Tile)
    -> Option<Option<Tile>> {
    if !is_tile_passable(surface,bridges,start.0,start.1)
        || !is_tile_passable(surface,bridges,goal.0,goal.1) { return None; }
    if start==goal { return Some(None); }
    let mut seen=BTreeMap::from([(start,start)]);
    let mut queue=VecDeque::from([start]);
    for _ in 0..MAX_ROUTE_NODES {
        let cur=queue.pop_front()?;
        for next in cardinal_neighbors(cur.0,cur.1) {
            if seen.contains_key(&next) || !is_tile_passable(surface,bridges,next.0,next.1) {
                continue;
            }
            let first=if cur==start {next} else {seen[&cur]};
            if next==goal { return Some(Some(first)); }
            seen.insert(next,first);
            queue.push_back(next);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biome_field::Biome,
        civilization::{architekton::{BuildingKind, BuildingRecord}, concordia::TreatyKind,
            surface_access::RegionCoord},
        surface_dynamics::SurfaceTile,
    };

    struct Corridor { tiles:BTreeMap<Tile,SurfaceTile>, tick:u64 }
    impl WorldSurfaceAccess for Corridor {
        fn world_seed(&self)->u64 {4507}
        fn tick_count(&self)->u64 {self.tick}
        fn is_loaded(&self,x:u16,y:u16)->bool {self.tiles.contains_key(&(x,y))}
        fn live_tile(&self,x:u16,y:u16)->Option<&SurfaceTile> { self.tiles.get(&(x,y)) }
        fn baseline_tile(&self,x:u16,y:u16)->Option<&SurfaceTile> {self.live_tile(x,y)}
        fn baseline_biome(&self,x:u16,y:u16)->Option<Biome> {self.is_loaded(x,y).then_some(Biome::Grass)}
        fn loaded_regions(&self)->Vec<RegionCoord> {vec![RegionCoord::containing(8,8)]}
    }
    fn fixture() -> (Corridor,CivilizationState,SettlementId,SettlementId,InhabitantId) {
        let mut surface=Corridor { tiles:(8..=23).map(|x| ((x,8),SurfaceTile {
            elevation:120,water:0,lava:0,fuel:24,stone:0,burning:false
        })).collect(), tick:12 };
        let mut civ=CivilizationState::new(4507);
        let source=civ.found_settlement(&surface,8,8,3).unwrap();
        let dest=civ.found_settlement(&surface,22,8,1).unwrap();
        civ.diplomacy.ensure(source,dest).treaty=TreatyKind::MutualAssistance;
        civ.polis.get_mut(source).unwrap().inventory.food=0;
        civ.polis.get_mut(dest).unwrap().inventory.food=30;
        let house=civ.allocate_building_id();
        civ.buildings.push(BuildingRecord::new_complete(house,dest,BuildingKind::PrimitiveHut,23,8));
        let person=civ.inhabitants.iter_mut().find(|c| c.settlement_id==source && c.occupation==Occupation::Forager).unwrap();
        (person.x,person.y)=(9,8);
        let resident=person.id;
        surface.tiles.get_mut(&(8,8)).unwrap().water=32;
        (surface,civ,source,dest,resident)
    }
    fn run(surface:&Corridor,civ:&mut CivilizationState,resident:InhabitantId,tick:u64)->bool {
        let idx=civ.inhabitants.iter().position(|c| c.id==resident).unwrap();
        step_resident(civ,surface,&BTreeSet::new(),idx,tick,&mut RefugeBudget::default(),&|_,_| true)
    }

    #[test]
    fn route_cut_prevents_enrollment_and_keeps_existing_plan_without_teleport() {
        let (mut surface,mut civ,source,dest,resident)=fixture();
        surface.tiles.get_mut(&(14,8)).unwrap().water=100;
        let before=civ.to_bytes().unwrap();
        assert!(!run(&surface,&mut civ,resident,13));
        assert_eq!(before,civ.to_bytes().unwrap());
        surface.tiles.get_mut(&(14,8)).unwrap().water=0;
        assert!(run(&surface,&mut civ,resident,14));
        let planned=civ.inhabitants.iter().find(|c|c.id==resident).unwrap();
        assert_eq!(planned.target_settlement,Some(dest));
        assert_eq!(planned.settlement_id,source);
        assert_eq!(planned.x,10);
        surface.tiles.get_mut(&(14,8)).unwrap().water=100;
        assert!(run(&surface,&mut civ,resident,15));
        assert_eq!(civ.inhabitants.iter().find(|c|c.id==resident).unwrap().x,10);
    }

    #[test]
    fn refuge_reopens_midroute_preserving_people_and_inventory() {
        let (surface,mut civ,source,dest,resident)=fixture();
        let before=civ.inhabitants.iter().find(|c|c.id==resident).unwrap().clone();
        let initial_next=civ.next_inhabitant_id;
        let initial_count=civ.inhabitants.len();
        let initial_inventory=civ.polis.iter().map(|p|(p.id,p.inventory)).collect::<Vec<_>>();
        assert!(run(&surface,&mut civ,resident,13));
        let mut reopened=CivilizationState::from_bytes(&civ.to_bytes().unwrap()).unwrap();
        for t in 14..=26 {
            assert_eq!(run(&surface,&mut civ,resident,t),run(&surface,&mut reopened,resident,t));
        }
        assert_eq!(civ.to_bytes().unwrap(),reopened.to_bytes().unwrap());
        let arrived=civ.inhabitants.iter().find(|c|c.id==resident).unwrap();
        assert_eq!(arrived.settlement_id,dest);
        assert_eq!(arrived.traits,before.traits);
        assert_eq!(arrived.name,before.name);
        assert_eq!(arrived.health,before.health);
        assert_eq!(arrived.bonds,before.bonds);
        assert_eq!(arrived.id,before.id);
        assert!(civ.buildings.iter().any(|b| Some(b.id)==arrived.home && b.settlement_id==dest));
        assert_eq!(civ.polis.get(source).unwrap().population_count,2);
        assert_eq!(civ.polis.get(dest).unwrap().population_count,2);
        assert_eq!(civ.next_inhabitant_id,initial_next);
        assert_eq!(civ.inhabitants.len(),initial_count);
        assert_eq!(civ.polis.iter().map(|p|(p.id,p.inventory)).collect::<Vec<_>>(),initial_inventory);
        assert_eq!(civ.chronicle.recent_events().iter().filter(|e| e.kind==EventKind::Migration && e.inhabitant==Some(resident)).count(),1);
    }

    #[test]
    fn leader_and_loaded_cargo_stay_with_origin_and_last_bed_is_reserved_once() {
        let (surface,mut civ,source,dest,resident)=fixture();
        let leader=civ.polis.get(source).unwrap().leader.unwrap();
        let logger=civ.inhabitants.iter().find(|c|c.settlement_id==source && c.occupation==Occupation::Woodcutter).unwrap().id;
        let logger_idx=civ.inhabitants.iter().position(|c|c.id==logger).unwrap();
        let dest_state=civ.polis.get_mut(dest).unwrap();
        dest_state.housing_capacity=2;
        assert!(!run(&surface,&mut civ,leader,13));
        civ.inhabitants[logger_idx].carry.kind=Some(super::super::polis::ResourceKind::Wood);
        civ.inhabitants[logger_idx].carry.amount=2;
        (civ.inhabitants[logger_idx].x,civ.inhabitants[logger_idx].y)=(9,8);
        assert!(!run(&surface,&mut civ,logger,13));
        assert_eq!(civ.inhabitants[logger_idx].carry.amount,2);
        civ.inhabitants[logger_idx].carry.clear();
        assert!(run(&surface,&mut civ,resident,13));
        assert!(!run(&surface,&mut civ,logger,13));
    }

    #[test]
    fn incompatible_culture_never_enrolls_or_resumes_an_existing_plan() {
        let (surface,mut civ,source,_,resident)=fixture();
        let idx=civ.inhabitants.iter().position(|c|c.id==resident).unwrap();
        let before=civ.to_bytes().unwrap();
        let deny=|_,_| false;
        assert!(!step_resident(&mut civ,&surface,&BTreeSet::new(),idx,13,&mut RefugeBudget::default(),&deny));
        assert_eq!(before,civ.to_bytes().unwrap());
        assert!(run(&surface,&mut civ,resident,13));
        assert!(!step_resident(&mut civ,&surface,&BTreeSet::new(),idx,14,&mut RefugeBudget::default(),&deny));
        assert_eq!(civ.inhabitants[idx].settlement_id,source);
        assert_eq!(civ.inhabitants[idx].target_settlement,None);
        assert_eq!(civ.inhabitants[idx].goal,ActionGoal::Idle);
    }
}
