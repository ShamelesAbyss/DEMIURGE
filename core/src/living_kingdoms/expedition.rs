//! Paid outpost expeditions use actual residents and the same realm as their sponsor.
use super::*;
use crate::civilization::{
    architekton::{BuildingKind, BuildingRecord},
    hominis::{ActionGoal, CitizenAnimState, Occupation},
    ids::{InhabitantId, procedural_settlement_name},
    memoria::EventKind,
    oikonomia::cardinal_neighbors,
    polis::{EnvironmentalRisk, MIN_SETTLEMENT_SPACING, ResourceInventory, ResourceKind,
        SettlementState, SettlementStatus, SettlementTier},
};
use std::collections::VecDeque;

type Tile = (u16, u16);
const FOOD: u8 = 6;
const WOOD: u8 = 4;
const MAX_WALK: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Phase { Assemble, Outbound, Build, Return }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Expedition {
    source: SettlementId,
    target: Tile,
    pub(super) people: [InhabitantId; 2],
    phase: Phase,
    food: u8,
    wood: u8,
    work: u8,
    blocked: u8,
}

impl Expedition {
    pub(super) fn target(&self) -> Tile { self.target }

    pub(super) fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.source.0.to_le_bytes());
        out.extend_from_slice(&self.target.0.to_le_bytes());
        out.extend_from_slice(&self.target.1.to_le_bytes());
        for p in self.people { out.extend_from_slice(&p.0.to_le_bytes()); }
        out.extend_from_slice(&[self.phase as u8,self.food,self.wood,self.work,self.blocked]);
    }

    pub(super) fn decode(bytes: &[u8], civ: &CivilizationState, side:u16) -> Option<Self> {
        if bytes.len() != 29 { return None; }
        let source = SettlementId(u32::from_le_bytes(bytes[..4].try_into().ok()?));
        let town = civ.polis.get(source)?;
        let target = (u16::from_le_bytes(bytes[4..6].try_into().ok()?),
            u16::from_le_bytes(bytes[6..8].try_into().ok()?));
        let people = [InhabitantId(u64::from_le_bytes(bytes[8..16].try_into().ok()?)),
            InhabitantId(u64::from_le_bytes(bytes[16..24].try_into().ok()?))];
        let phase = match bytes[24] { 0=>Phase::Assemble,1=>Phase::Outbound,2=>Phase::Build,3=>Phase::Return,_=>return None };
        let (food,wood,work,blocked) = (bytes[25],bytes[26],bytes[27],bytes[28]);
        if target.0 == 0 || target.1 == 0 || target.0 >= side-1 || target.1 >= side-1
            || !((u32::from(MIN_SETTLEMENT_SPACING))..=10).contains(&distance(town.site,target))
            || people[0].0 == 0 || people[0] >= people[1] || food > FOOD || work > 2
            || (phase == Phase::Assemble && (food != 0 || wood != 0 || work != 0))
            || (phase != Phase::Assemble && wood != WOOD)
            || civ.polis.iter().any(|t| distance(t.site,target) < u32::from(MIN_SETTLEMENT_SPACING))
        { return None; }
        let mut survivors = 0;
        for id in people {
            if let Some(c) = civ.inhabitants.iter().find(|c| c.id == id) {
                if c.settlement_id != source || c.health == 0 || !c.carry.is_empty()
                    || c.trade_return_kind.is_some() || distance((c.x,c.y),town.site) > 26
                { return None; }
                survivors += 1;
            } else if id.0 >= civ.next_inhabitant_id {
                return None;
            }
        }
        if survivors == 0 || (phase != Phase::Return && survivors != 2) { return None; }
        Some(Self { source,target,people,phase,food,wood,work,blocked })
    }
}

fn route(world:&OmnisphereWorld, from:Tile, to:Tile) -> Option<Tile> {
    route_scoped(world, from, to, None)
}

fn route_scoped(world: &OmnisphereWorld, from: Tile, to: Tile,
    surveyed: Option<&BTreeSet<RegionCoord>>,
) -> Option<Tile> {
    if surveyed.is_some_and(|regions| [from, to].into_iter().any(|p|
        !regions.contains(&RegionCoord::from_tile(p.0, p.1)))) { return None; }
    if from == to { return Some(from); }
    let mut open = VecDeque::from([(from,from,0)]);
    let mut seen = BTreeSet::from([from]);
    while let Some((tile,first,n)) = open.pop_front() {
        if n >= MAX_WALK || seen.len() >= 256 { continue; }
        for p in cardinal_neighbors(tile.0,tile.1) {
            if !seen.insert(p) { continue; }
            let coord = RegionCoord::from_tile(p.0,p.1);
            if surveyed.is_some_and(|regions| !regions.contains(&coord))
                || world.cache.get(coord).is_none() || !world.sample_or_cached(p.0,p.1).is_some_and(passable) {
                continue;
            }
            // Stay within the bounded sponsor/corridor work area.
            if distance(p,to) as usize + n >= MAX_WALK { continue; }
            let first = if tile == from {p} else {first};
            if p == to { return Some(first); }
            open.push_back((p,first,n+1));
        }
    }
    None
}

impl LivingKingdoms {
    fn eligible_site(&self, world:&OmnisphereWorld, target:Tile) -> bool {
        self.eligible_site_scoped(world, target, None)
    }

    fn eligible_site_scoped(&self, world: &OmnisphereWorld, target: Tile,
        surveyed: Option<&BTreeSet<RegionCoord>>,
    ) -> bool {
        let (x,y)=target;
        let live = |p:Tile| {
            let chunk = RegionCoord::from_tile(p.0, p.1);
            if surveyed.is_some_and(|regions| !regions.contains(&chunk)) { return None; }
            world.cache.get(chunk).and_then(|_| world.sample_or_cached(p.0,p.1))
        };
        x > 0 && y > 0 && x < world.side()-1 && y < world.side()-1
            && live(target).is_some_and(passable)
            && cardinal_neighbors(x,y).any(|p| live(p).is_some_and(|c| passable(c) && c.forage > 0))
            && !self.sites().any(|p| distance(p,target) < u32::from(MIN_SETTLEMENT_SPACING))
            && !self.lairs.iter().any(|l| distance((l.x,l.y),target) <= u32::from(LAIR_RADIUS))
    }

    pub fn launch_expedition(&mut self, world:&OmnisphereWorld, x:u16,y:u16) -> String {
        self.launch_expedition_scoped(world, (x, y), None)
    }

    pub(super) fn launch_expedition_scoped(&mut self, world: &OmnisphereWorld, (x, y): Tile,
        scope: Option<(SettlementId, &BTreeSet<RegionCoord>)>,
    ) -> String {
        let target = (x,y);
        let surveyed = scope.map(|(_, regions)| regions);
        if self.expedition.is_some() { return "An outpost expedition is already underway.".into(); }
        if self.cultures.len() >= MAX_SETTLEMENTS {
            return "All settlement slots are occupied.".into();
        }
        if !self.eligible_site_scoped(world,target,surveyed) {
            return "Outpost needs a surveyed dry tile near forage, away from towns and lairs.".into();
        }
        let Some(parent) = self.nearest_sponsor(target) else { return "No active town can sponsor this outpost.".into(); };
        if scope.is_some_and(|(sponsor, _)| sponsor != parent.id) {
            return "Site belongs to a different sponsor.".into();
        }
        if self.culture(parent.id) == Some(Culture::Demon) {
            return "Demon outposts require an arcane charter.".into();
        }
        if !(u32::from(MIN_SETTLEMENT_SPACING)..=10).contains(&distance(parent.site,target)) {
            return "Choose a site 5 to 10 tiles from the nearest town.".into();
        }
        if parent.population_count < 4 || parent.famine_ticks != 0 || parent.prosperity_ticks == 0
            || parent.polity_id.is_none()
        {
            return "Sponsor needs a prosperous camp with at least four residents.".into();
        }
        if !affordable(parent) { return "Sponsor needs 4 wood and 6 spare food after keeping town rations.".into(); }
        let mut pinned = self.pinned_regions(world.side());
        insert_regions(&mut pinned,target,RADIUS,world.side());
        if pinned.len() > MAX_PINNED_REGIONS { return "Expedition exceeds the active region budget.".into(); }
        if route_scoped(world,parent.site,target,surveyed).is_none() { return "No complete dry outpost route.".into(); }
        let source = parent.id;
        let home = parent.site;
        let mut people: Vec<_> = self.civilization.inhabitants.iter().filter(|c|
            c.settlement_id == source && Some(c.id) != parent.leader && c.occupation != Occupation::Leader
                && c.health >= 70 && c.hunger < 55 && c.age_ticks >= 24 && c.carry.is_empty()
                && c.trade_return_kind.is_none()
                && !matches!(c.goal, ActionGoal::Relocate | ActionGoal::TradeOutbound | ActionGoal::TradeReturn)
                && distance((c.x,c.y),home) <= 6
        ).map(|c|(c.id,(c.x,c.y))).collect();
        people.sort_unstable();
        let mut ids = people.into_iter().take(12).filter(|&(_,p)|route_scoped(world,p,home,surveyed).is_some()).map(|(id,_)| id);
        let (Some(a),Some(b)) = (ids.next(),ids.next()) else {
            return "Two available healthy residents are needed; leaders, caravans and refugees stay put.".into();
        };
        self.expedition = Some(Expedition { source,target, people:[a,b], phase:Phase::Assemble,
            food:0,wood:0,work:0,blocked:0 });
        format!("Expedition to {x},{y}: two residents are assembling at their camp.")
    }

    pub fn is_expedition_member(&self,id:InhabitantId)->bool {
        self.expedition.as_ref().is_some_and(|e|e.people.contains(&id))
    }

    fn nearest_sponsor(&self, target:Tile) -> Option<&SettlementState> {
        self.civilization.polis.iter().filter(|s|s.status==SettlementStatus::Active)
            .min_by_key(|s|(distance(s.site,target),s.id))
    }

    pub fn expedition_status(&self, _world:&OmnisphereWorld,x:u16,y:u16) -> String {
        if let Some(e) = &self.expedition {
            let phase = if e.blocked > 0 { "Blocked" } else { match e.phase {
                Phase::Assemble=>"Assembling",Phase::Outbound=>"Travelling",
                Phase::Build=>"Building",Phase::Return=>"Returning",
            }};
            let alive=e.people.iter().filter(|id| self.civilization.inhabitants.iter()
                .any(|c| c.id == **id && c.health > 0)).count();
            return format!("Outpost {},{}: {phase} | {alive}/2 residents | {} food, {} wood",
                e.target.0,e.target.1,e.food,e.wood);
        }
        self.nearest_sponsor((x,y)).filter(|s| distance(s.site,(x,y))<=10).map_or_else(String::new,
            |s|format!("Nearest town: {} ({},{}) | {} residents | {} food, {} wood",s.name.as_str(),s.site.0,s.site.1,
                s.population_count,s.inventory.food,s.inventory.wood))
    }

    pub(super) fn progress_expedition(&mut self, world:&OmnisphereWorld, surface:Option<&RealmSurface>) {
        let Some(mut e)=self.expedition.take() else { return };
        let Some(parent)=self.civilization.polis.get(e.source) else { return };
        let home=parent.site;
        let live:Vec<usize>=e.people.iter().filter_map(|id|self.civilization.inhabitants.iter().position(|c|
            c.id == *id && c.health>0)).collect();
        if live.is_empty() { return; } // Loss in the field, never a remote refund.
        if e.phase == Phase::Assemble && live.len()!=2 { return; }
        if e.phase != Phase::Assemble && live.len()!=2 { e.phase=Phase::Return; }
        for &i in &live {
            let c=&mut self.civilization.inhabitants[i];
            if e.wood > 0 && c.hunger >= 35 && e.food > 0 {
                e.food-=1;
                c.hunger=c.hunger.saturating_sub(42);
                c.energy=c.energy.saturating_add(12).min(100);
                if let Some(s)=self.civilization.polis.get_mut(e.source) {
                    s.stats.food_consumed=s.stats.food_consumed.saturating_add(1);
                }
            }
        }
        if matches!(e.phase,Phase::Outbound|Phase::Build) && !self.eligible_site(world,e.target) {
            e.phase=Phase::Return;
        }
        if e.phase==Phase::Outbound && e.food==0 {e.phase=Phase::Return;}
        let goal=if matches!(e.phase,Phase::Assemble|Phase::Return) {home} else {e.target};
        let all_at_goal=live.iter().all(|&i| {
            let c=&self.civilization.inhabitants[i];
            (c.x,c.y)==goal
        });
        if all_at_goal {
            e.blocked=0;
            match e.phase {
                Phase::Assemble => {
                    let s=self.civilization.polis.get_mut(e.source).expect("existing sponsor");
                    if !affordable(s) || route(world,home,e.target).is_none() { return; }
                    s.inventory.take(ResourceKind::Food,u32::from(FOOD));
                    s.inventory.take(ResourceKind::Wood,u32::from(WOOD));
                    e.food=FOOD; e.wood=WOOD; e.phase=Phase::Outbound;
                }
                Phase::Outbound => e.phase=Phase::Build,
                Phase::Build => {
                    e.work+=1;
                    if e.work >= BuildingKind::Tent.cost().2 as u8 {
                        if self.settle_expedition(world,&e,&live) { return; }
                        e.phase=Phase::Return;
                    }
                }
                Phase::Return => {
                    if let Some(s)=self.civilization.polis.get_mut(e.source) {
                        s.deposit_exact_unchecked_cap(ResourceKind::Food,u32::from(e.food));
                        s.deposit_exact_unchecked_cap(ResourceKind::Wood,u32::from(e.wood));
                    }
                    return;
                }
            }
        } else {
            let mut blocked=false;
            for &i in &live {
                let c=&mut self.civilization.inhabitants[i];
                if (c.x,c.y)==goal { c.anim=CitizenAnimState::Idle; continue; }
                if let Some(next)=route(world,(c.x,c.y),goal) {
                    c.facing_west=next.0<c.x;
                    (c.x,c.y)=next;
                    c.anim=CitizenAnimState::Walk;
                    c.step_phase=c.step_phase.wrapping_add(1);
                    if let Some(surface) = surface {
                        self.civilization.ledger.record_traffic(surface, next.0, next.1);
                    }
                } else { blocked=true; c.anim=CitizenAnimState::Idle; }
            }
            e.blocked=if blocked { e.blocked.saturating_add(1) } else {0};
            if e.blocked>=3 && e.phase==Phase::Outbound { e.phase=Phase::Return; }
            if e.blocked>=3 && e.phase==Phase::Assemble { return; }
        }
        self.expedition=Some(e);
    }

    fn settle_expedition(&mut self, world:&OmnisphereWorld,e:&Expedition,live:&[usize]) -> bool {
        if live.len()!=2 || !self.eligible_site(world,e.target) || self.cultures.len()>=MAX_SETTLEMENTS { return false; }
        let Some(culture)=self.culture(e.source) else {return false};
        let Some(s)=self.civilization.polis.get(e.source) else {return false};
        let Some(pid)=s.polity_id else {return false};
        let Some(polity_index)=self.civilization.polities.iter().position(|p|p.id==pid) else {return false};
        let (x,y)=e.target;
        let Some(cell)=world.sample_or_cached(x,y) else {return false};
        let (_,biome)=super::survey::project_cell(cell);
        let priorities=s.priorities;
        let heraldry=s.heraldry;
        let Some(id)=self.civilization.polis.allocate_id() else {return false};
        let camp=self.civilization.allocate_building_id();
        let mut inventory=ResourceInventory::default();
        inventory.set(ResourceKind::Food,u32::from(e.food));
        let mut outpost=SettlementState {
            id,name:procedural_settlement_name(self.civilization.seed,id,x,y,biome),
            founded_tick:world.tick,site:e.target,polity_id:Some(pid),leader:Some(e.people[0]),
            status:SettlementStatus::Active,tier:SettlementTier::Camp,heraldry,inventory,
            housing_capacity:BuildingKind::Tent.housing_bonus(),storage_capacity:120,
            granary_capacity:0,population_count:2,influence_radius:3,risk:EnvironmentalRisk::default(),
            stats:Default::default(),priorities,famine_ticks:0,prosperity_ticks:0,growth_cooldown:0,
            road_center:Some(camp),legacy_source:false,legacy_houses:0,
        };
        outpost.refresh_tier(1);
        self.civilization.buildings.push(BuildingRecord::new_complete(camp,id,BuildingKind::Tent,x,y));
        let source = self.civilization.polis.get_mut(e.source).expect("existing sponsor");
        source.population_count=source.population_count.saturating_sub(2);
        self.civilization.polis.insert_exact(outpost);
        self.civilization.polities[polity_index].members.push(id);
        self.cultures.insert(id,culture);
        for &i in live {
            let c=&mut self.civilization.inhabitants[i];
            c.settlement_id=id; c.home=Some(camp); c.workplace=None;
            c.target_tile=e.target; c.target_building=None; c.target_settlement=None;
            c.goal=ActionGoal::Idle; c.anim=CitizenAnimState::Idle; c.work_ticks=0;
            if c.id==e.people[0] { c.occupation=Occupation::Leader; }
        }
        self.civilization.chronicle.record(world.tick,EventKind::SettlementFounded,Some(id),Some(e.source),None,2);
        self.civilization.chronicle.record(world.tick,EventKind::BuildingCompleted,Some(id),None,None,u32::from(e.wood));
        true
    }
}

pub(super) fn affordable(s:&SettlementState)->bool {
    s.inventory.food>=u32::from(FOOD)+u32::from(s.population_count)*2
        && s.inventory.wood>=u32::from(WOOD)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cosmogenesis::{WorldGenSettings, WorldSizePreset};
    use crate::civilization::architekton::{BuildingKind, BuildingStage};

    fn fixture() -> (OmnisphereWorld, LivingKingdoms, SettlementId) {
        let mut w = OmnisphereWorld::new(WorldGenSettings {
            seed:4507, size:WorldSizePreset::Tiny, ..WorldGenSettings::default()
        },48);
        for y in 110..=150 {
            for x in 112..=152 {
                *w.cell_mut(x,y).unwrap()=RegionCell {
                    biome:BiomeKind::Grassland, elevation:120, temperature:120, forage:20,
                    water:0, ..RegionCell::default()
                };
            }
        }
        let mut k=LivingKingdoms::new(4507);
        let parent=k.found(&mut w,Culture::Dwarf,128,128).unwrap();
        for c in &mut k.civilization.inhabitants {c.age_ticks=30;}
        let town=k.civilization.polis.get_mut(parent).unwrap();
        town.inventory.set(ResourceKind::Food,16);
        town.inventory.set(ResourceKind::Wood,4);
        town.prosperity_ticks=4;
        (w,k,parent)
    }

    #[test]
    fn rejects_short_supply_or_flood_admission_without_state_change() {
        let (mut w,mut k,p)=fixture();
        k.civilization.polis.get_mut(p).unwrap().inventory.set(ResourceKind::Food,15);
        let before=k.encode_checkpoint();
        assert!(k.launch_expedition(&w,134,128).contains("6 spare food"));
        assert_eq!(k.encode_checkpoint(),before);
        k.civilization.polis.get_mut(p).unwrap().inventory.set(ResourceKind::Food,16);
        for y in 110..=150 { w.cell_mut(131,y).unwrap().water=80; }
        let before=k.encode_checkpoint();
        assert!(k.launch_expedition(&w,134,128).contains("No complete dry"));
        assert_eq!(k.encode_checkpoint(),before);
    }

    #[test]
    fn transit_cold_replay_and_paid_tent_preserve_ids_and_polity() {
        let (mut w,mut k,p)=fixture();
        let before_people=k.civilization.inhabitants.clone();
        let next_id=k.civilization.next_inhabitant_id;
        let polities=k.civilization.polities.len();
        let pid=k.civilization.polis.get(p).unwrap().polity_id;
        assert!(k.launch_expedition(&w,134,128).contains("assembling"));
        for _ in 0..4 {w.tick+=1;k.progress_expedition(&w,None);}
        let e=k.expedition.as_ref().unwrap();
        assert_eq!(e.phase,Phase::Outbound);
        let participants=e.people;
        assert_eq!(e.food,6);
        assert_eq!(k.civilization.polis.get(p).unwrap().inventory.food,10);
        assert_eq!(k.civilization.polis.get(p).unwrap().inventory.wood,0);
        let bytes=k.encode_checkpoint();
        assert_eq!(&bytes[..4],b"LKG2");
        let payload=w.export_dme5(vec![],vec![]).unwrap();
        let mut cold_world=OmnisphereWorld::import_dme5(&payload,48).unwrap().0;
        let mut cold=LivingKingdoms::decode_checkpoint(&bytes,4507,w.side()).unwrap();
        cold.refresh_residency(&mut cold_world);
        for _ in 0..14 {
            w.tick+=1; k.progress_expedition(&w,None);
            cold_world.tick+=1; cold.progress_expedition(&cold_world,None);
            assert_eq!(cold.encode_checkpoint(),k.encode_checkpoint());
        }
        assert!(k.expedition.is_none());
        assert_eq!(&k.encode_checkpoint()[..4],b"LKG1");
        let outpost=k.civilization.polis.iter().find(|s|s.site==(134,128)).unwrap();
        assert_eq!(outpost.population_count,2);
        assert_eq!(outpost.polity_id,pid);
        assert_eq!(k.culture(outpost.id),Some(Culture::Dwarf));
        assert_eq!(outpost.inventory.food,6);
        assert_eq!(k.civilization.polities.len(),polities);
        assert_eq!(k.civilization.next_inhabitant_id,next_id);
        let tent=k.civilization.buildings.iter().find(|b|b.settlement_id==outpost.id).unwrap();
        assert_eq!(tent.kind,BuildingKind::Tent);
        assert_eq!(tent.stage,BuildingStage::Complete);
        assert_eq!(tent.wood_delivered,4);
        assert_eq!(k.civilization.inhabitants.len(),before_people.len());
        for (old,new) in before_people.iter().zip(k.civilization.inhabitants.iter()) {
            assert_eq!((old.id,old.traits,&old.bonds),(new.id,new.traits,&new.bonds));
            if participants.contains(&new.id) {assert_eq!(new.settlement_id,outpost.id);}
        }
    }

    #[test]
    fn flood_severs_outbound_route_and_unspent_supplies_return_with_party() {
        let (mut w,mut k,p)=fixture();
        assert!(k.launch_expedition(&w,134,128).contains("assembling"));
        k.progress_expedition(&w,None);
        k.progress_expedition(&w,None);
        let members=k.expedition.as_ref().unwrap().people;
        for y in 110..=150 { w.cell_mut(131,y).unwrap().water=80; }
        for _ in 0..10 {w.tick+=1;k.progress_expedition(&w,None);}
        let home=k.civilization.polis.get(p).unwrap();
        assert_eq!((home.inventory.food,home.inventory.wood),(16,4));
        assert!(k.expedition.is_none());
        assert_eq!(k.civilization.polis.len(),1);
        for id in members {
            let c=k.civilization.inhabitants.iter().find(|c|c.id==id).unwrap();
            assert_eq!((c.x,c.y),home.site);
        }
    }

    #[test]
    fn authoritative_tick_runs_expedition_once_and_protects_reserved_site() {
        use crate::biosphere::BiosphereEcosystem;
        let (mut w,mut k,p)=fixture();
        let fauna=BiosphereEcosystem::new(4507,w.side(),32);
        // Stock the sponsor enough that ordinary household economy continues
        // while the trip is in progress.
        let sponsor=k.civilization.polis.get_mut(p).unwrap();
        sponsor.inventory.set(ResourceKind::Food,27);
        assert!(k.launch_expedition(&w,134,128).contains("assembling"));
        assert_eq!(k.found(&mut w,Culture::Human,134,128),Err(FoundError::TooCloseToExisting));
        w.tick+=1;
        k.step(&mut w,&fauna);
        let once=k.encode_checkpoint();
        k.step(&mut w,&fauna);
        assert_eq!(k.encode_checkpoint(),once);
        for _ in 0..14 {
            w.tick+=1;
            k.step(&mut w,&fauna);
        }
        assert!(k.civilization.polis.iter().any(|s|s.site==(134,128)));
    }
}
