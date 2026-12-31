//! OIKONOMIA — Bounded pathfinding, physical worker economy, resource extraction,
//! crafting, spoilage, organic settlement construction, trade caravans, and
//! causal economic/diplomatic events.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::{biome_field::Biome, realm_seasons::Season};

use super::architekton::{BuildingKind, BuildingRecord, BuildingStage, choose_building_site};
use super::concordia::TreatyKind;
use super::hominis::{
    ActionGoal, BondKind, HeritableTraits, Inhabitant, MAX_CITIZEN_AGE_TICKS,
    MAX_CITIZEN_HEALTH, MAX_CITIZEN_HUNGER, MemoryBank, Occupation,
};
use super::ids::{InhabitantId, PolityId, SettlementId};
use super::imperium::{PolityRank, PolityRecord};
use super::logos::{LOGOS_OUTPUTS, LOGOS_Q, LogosIntent, LogosSensors};
use super::memoria::EventKind;
use super::polis::{ResourceKind, SETTLEMENT_CORE_RADIUS, SettlementState, SettlementStatus};
use super::surface_access::WorldSurfaceAccess;
use super::{CivilizationState, CivilizationTickReport};

const MAX_BFS_NODES: usize = 64;
const MAX_TRADE_ROUTE_NODES: usize = 128;
const MAX_TRADE_ROUTE_PROBES: usize = 4;
const SPOILAGE_INTERVAL_TICKS: u64 = 20;
const FOOD_FEED_INTERVAL: u64 = 4;
const STORE_MEAL_RADIUS: u16 = 3;
const URGENT_MEAL_HUNGER: u8 = 65;
const CONSTRUCTION_SEARCH_RADIUS: u16 = 6;
const RESOURCE_SEARCH_RADIUS: u16 = 8;

/// Checks physical passability including completed Bridges over shallow water.
pub fn is_tile_passable(
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    x: u16,
    y: u16,
) -> bool {
    if !surface.is_loaded(x, y) { return false; }
    if let Some(tile) = surface.live_tile(x, y) {
        if tile.lava > 0 || tile.burning { return false; }
        if tile.water <= 4 { return true; }
        if bridges.contains(&(x, y)) && tile.water <= 64 { return true; }
    }
    false
}

/// Bounded cardinal BFS returning the immediate next tile toward `goal`.
/// Falls back to a single legal greedy cardinal step only when `goal` lies
/// beyond the BFS horizon; never crosses impassable water, lava, or fire.
pub fn next_step_towards(
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    start: (u16, u16),
    goal: (u16, u16),
    max_nodes: usize,
) -> Option<(u16, u16)> {
    next_step_within(surface, bridges, start, goal, max_nodes, 0, true)
}

// Pantry trips require a real route within the search budget, not just a
// closer-looking tile, or they would indefinitely interrupt stranded work.
fn next_step_within(
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    start: (u16, u16),
    goal: (u16, u16),
    max_nodes: usize,
    radius: u16,
    allow_partial: bool,
) -> Option<(u16, u16)> {
    let dist_total = start.0.abs_diff(goal.0) + start.1.abs_diff(goal.1);
    if dist_total <= radius { return None; }
    if dist_total == 1 {
        return is_tile_passable(surface, bridges, goal.0, goal.1).then_some(goal);
    }

    let mut queue = VecDeque::with_capacity(max_nodes.min(32));
    let mut visited: BTreeMap<(u16, u16), (u16, u16)> = BTreeMap::new();
    visited.insert(start, start);
    queue.push_back(start);

    let mut best_fallback = start;
    let mut best_dist = dist_total;
    let mut expanded = 0usize;

    while let Some(cur) = queue.pop_front() {
        expanded += 1;
        if expanded > max_nodes { break; }
        for (nx, ny) in cardinal_neighbors(cur.0, cur.1) {
            if visited.contains_key(&(nx, ny)) { continue; }
            if !is_tile_passable(surface, bridges, nx, ny) { continue; }
            let first = if cur == start { (nx, ny) } else { visited[&cur] };
            visited.insert((nx, ny), first);
            let d = nx.abs_diff(goal.0) + ny.abs_diff(goal.1);
            if d <= radius { return Some(first); }
            if d < best_dist {
                best_dist = d;
                best_fallback = first;
            }
            queue.push_back((nx, ny));
        }
    }
    (allow_partial && best_fallback != start).then_some(best_fallback)
}

#[inline]
pub fn cardinal_neighbors(x: u16, y: u16) -> impl Iterator<Item = (u16, u16)> {
    [
        x.checked_sub(1).map(|nx| (nx, y)),
        x.checked_add(1).map(|nx| (nx, y)),
        y.checked_sub(1).map(|ny| (x, ny)),
        y.checked_add(1).map(|ny| (x, ny)),
    ]
    .into_iter()
    .flatten()
}

/// Executes one deterministic civilization simulation tick against `surface`.
/// Never touches unloaded regions or modifies terrain tiles.
pub fn step_civilization(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
) -> CivilizationTickReport {
    step_civilization_inner(civ, surface, None, &[], Season::LegacyCool)
}

/// Living Kingdoms extends the same economy with persistent safe relocation.
pub fn step_civilization_with_refuge(
    civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess,
    compatible: &dyn Fn(SettlementId, SettlementId) -> bool,
) -> CivilizationTickReport {
    step_civilization_inner(civ, surface, Some(compatible), &[], Season::LegacyCool)
}

/// Expeditions reserve resident behavior, not ownership or lifespan.
pub fn step_civilization_with_expedition(
    civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess,
    compatible: &dyn Fn(SettlementId, SettlementId) -> bool, residents: &[InhabitantId],
) -> CivilizationTickReport {
    step_civilization_inner(civ,surface,Some(compatible),residents,Season::LegacyCool)
}

pub(crate) fn step_civilization_with_season(
    civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess,
    compatible: &dyn Fn(SettlementId, SettlementId) -> bool,
    residents: &[InhabitantId], season: Season,
) -> CivilizationTickReport {
    step_civilization_inner(civ,surface,Some(compatible),residents,season)
}

/// The same read-only live-ground check for crop growth and safe harvest.
pub fn farm_ground_ready(surface: &dyn WorldSurfaceAccess, x: u16, y: u16) -> bool {
    surface.is_loaded(x,y) && surface.live_tile(x,y).is_some_and(|tile|
        tile.water <= u16::from(crate::WADE_MAX) && !tile.burning && tile.lava == 0)
}

type RefugeCompatibility<'a> = &'a dyn Fn(SettlementId, SettlementId) -> bool;

fn step_civilization_inner(
    civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess, refuge: Option<RefugeCompatibility<'_>>,
    expedition_residents: &[InhabitantId],
    season: Season,
) -> CivilizationTickReport {
    let enable_refuge = refuge.is_some();
    let mut refuge_budget = super::refuge::RefugeBudget::default();
    let mut report = CivilizationTickReport::default();
    let Some(next_tick) = surface.tick_count().checked_add(0) else { return report; };
    if civ.tick >= next_tick && civ.tick > 0 {
        // Guard against double-stepping the same authoritative surface tick.
        return report;
    }
    civ.tick = next_tick;
    let tick = civ.tick;

    // 1. Collect operational bridges and per-settlement summary caches.
    let bridges: BTreeSet<(u16, u16)> = civ
        .buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Bridge && b.stage.is_operational())
        .map(|b| (b.x, b.y))
        .collect();

    // Update building damage from real fire/lava/deep-flood hazards.
    update_building_hazards(civ, surface, tick);

    // Renew an existing standing crop, never generate cargo from the calendar.
    if season.farm_growth_interval().is_some_and(|n| tick.is_multiple_of(n)) {
        for b in &mut civ.buildings {
            if b.kind != BuildingKind::Farm || !b.stage.is_operational() || b.crop_growth >= 3 {
                continue;
            }
            let ready = if season.uses_farm_calendar() {
                farm_ground_ready(surface,b.x,b.y)
            } else {
                // Preserve the historical surface predicate for legacy realms.
                surface.live_tile(b.x,b.y).is_some_and(|tile|
                    tile.water <= 4 && !tile.burning && tile.lava == 0)
            };
            if ready { b.crop_growth += 1; }
        }
    }

    // Recompute settlement capacities, risks, and leader assignments.
    refresh_settlement_metrics(civ, surface, tick, &mut report);

    // 2. Plan organic building expansion for thriving settlements.
    if tick.is_multiple_of(5) {
        plan_organic_construction(civ, surface, tick);
    }

    // 3. Recompute derived territory claims every 4 ticks (and on first tick).
    if tick <= 1 || tick.is_multiple_of(4) {
        civ.territory.recompute(surface, civ.polis.iter(), &civ.buildings);
    }

    // 4. Advance individual inhabitants (bounded work, physical movement & cargo).
    let is_mass_scale = civ.inhabitants.len() > 250;
    let bfs_budget = if is_mass_scale { 16 } else { MAX_BFS_NODES };

    // Build quick lookup tables once per tick (O(S + B)).
    let settlement_sites: BTreeMap<SettlementId, (u16, u16)> =
        civ.polis.iter().map(|s| (s.id, s.site)).collect();
    let settlement_has_workshop: BTreeMap<SettlementId, bool> = civ
        .polis
        .iter()
        .map(|s| {
            let has = civ.buildings.iter().any(|b| {
                b.settlement_id == s.id && b.kind == BuildingKind::Workshop && b.stage.is_operational()
                    && surface.is_terrain_walkable(b.x, b.y)
            });
            (s.id, has)
        })
        .collect();
    let active_sites_by_settlement: BTreeMap<SettlementId, Vec<usize>> = {
        let mut map: BTreeMap<SettlementId, Vec<usize>> = BTreeMap::new();
        for (i, b) in civ.buildings.iter().enumerate() {
            if surface.is_loaded(b.x, b.y) && !surface.is_tile_hot(b.x, b.y)
                && matches!(b.stage, BuildingStage::Foundation | BuildingStage::Framing | BuildingStage::Damaged)
            {
                map.entry(b.settlement_id).or_default().push(i);
            }
        }
        map
    };
    let farms_by_settlement: BTreeMap<SettlementId, Vec<usize>> = {
        let mut map: BTreeMap<SettlementId, Vec<usize>> = BTreeMap::new();
        for (i, b) in civ.buildings.iter().enumerate() {
            if b.kind == BuildingKind::Farm && b.stage.is_operational()
                && surface.is_terrain_walkable(b.x, b.y)
            {
                map.entry(b.settlement_id).or_default().push(i);
            }
        }
        map
    };
    let peace_trade_partners: BTreeMap<SettlementId, Vec<SettlementId>> = civ
        .polis
        .iter()
        .map(|s| {
            let partners = civ
                .diplomacy
                .for_settlement(s.id)
                .into_iter()
                .filter(|p| p.treaty.is_peaceful())
                .filter_map(|p| p.other(s.id))
                .collect();
            (s.id, partners)
        })
        .collect();

    // Advance every living citizen deterministically.
    let mut dead_indices: Vec<usize> = Vec::new();
    let mut combat_damage: Vec<(InhabitantId, u8)> = Vec::new();
    let citizen_count = civ.inhabitants.len();

    for idx in 0..citizen_count {
        let sid = civ.inhabitants[idx].settlement_id;
        let Some(&site) = settlement_sites.get(&sid) else { continue; };
        let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
        if !surface.is_loaded(cx, cy) || !surface.is_loaded(site.0, site.1) {
            continue;
        }

        let prev_x = cx;
        let prev_y = cy;

        // Age & basic metabolism.
        civ.inhabitants[idx].age_ticks = civ.inhabitants[idx].age_ticks.saturating_add(1);
        if tick.is_multiple_of(FOOD_FEED_INTERVAL) {
            civ.inhabitants[idx].hunger = civ.inhabitants[idx].hunger.saturating_add(4).min(MAX_CITIZEN_HUNGER);
        }
        let on_hazard = surface.is_tile_hot(cx, cy);
        if on_hazard {
            civ.inhabitants[idx].health = civ.inhabitants[idx].health.saturating_sub(14);
            civ.inhabitants[idx].memories.remember(MemoryBank::HazardTile, cx, cy, -80, tick);
        }
        if civ.inhabitants[idx].hunger >= 90 {
            civ.inhabitants[idx].health = civ.inhabitants[idx].health.saturating_sub(6);
        }
        if civ.inhabitants[idx].age_ticks >= MAX_CITIZEN_AGE_TICKS {
            civ.inhabitants[idx].health = 0;
        }

        let expedition_reserved = expedition_residents.contains(&civ.inhabitants[idx].id);
        // Eat real food from settlement store when hungry and near home or camp.
        if !expedition_reserved && civ.inhabitants[idx].health > 0 && civ.inhabitants[idx].hunger >= 35 {
            let near_store = cx.abs_diff(site.0) + cy.abs_diff(site.1) <= STORE_MEAL_RADIUS;
            if near_store {
                if let Some(s) = civ.polis.get_mut(sid) {
                    if s.inventory.take(ResourceKind::Food, 1) == 1 {
                        s.stats.food_consumed = s.stats.food_consumed.saturating_add(1);
                        civ.inhabitants[idx].hunger = civ.inhabitants[idx].hunger.saturating_sub(42);
                        civ.inhabitants[idx].energy = civ.inhabitants[idx].energy.saturating_add(12).min(100);
                        civ.inhabitants[idx].health = civ.inhabitants[idx].health.saturating_add(4).min(MAX_CITIZEN_HEALTH);
                    }
                }
            }
        }

        if civ.inhabitants[idx].health == 0 {
            // Return carried cargo to settlement if reachable, never duplicate.
            if !civ.inhabitants[idx].carry.is_empty() {
                if let (Some(kind), amt) = (civ.inhabitants[idx].carry.kind, civ.inhabitants[idx].carry.amount) {
                    if !on_hazard {
                        if let Some(s) = civ.polis.get_mut(sid) {
                            s.deposit_exact_unchecked_cap(kind, u32::from(amt));
                        }
                    }
                }
                civ.inhabitants[idx].carry.clear();
            }
            dead_indices.push(idx);
            continue;
        }

        if expedition_reserved { continue; }

        // Gather compact sensors and invoke LOGOS (or mandatory conventional fallback).
        let (scarcity_i16, food_avail_i16, mat_avail_i16, opportunity_i16) = {
            let s = civ.polis.get(sid).unwrap();
            let scarcity = (i16::from(s.risk.scarcity_score) * 2).clamp(0, LOGOS_Q);
            let food_cue = if s.inventory.food < u32::from(s.population_count) * 3 { 180 } else { 40 };
            let mat_cue = if active_sites_by_settlement.contains_key(&sid) { 180 } else { 70 };
            let opp = if !peace_trade_partners.get(&sid).is_none_or(Vec::is_empty) { 140 } else { 20 };
            (scarcity, food_cue, mat_cue, opp)
        };
        let hazard_i16 = if on_hazard {
            LOGOS_Q
        } else if surface.has_adjacent_heat(cx, cy) {
            160
        } else {
            0
        };
        let hunger_i16 = (i16::from(civ.inhabitants[idx].hunger) * 256 / 100).clamp(0, LOGOS_Q);
        let fatigue_i16 = ((100 - i16::from(civ.inhabitants[idx].energy)) * 256 / 100).clamp(0, LOGOS_Q);
        let shelter_cue = if hazard_i16 > 0 || civ.inhabitants[idx].energy < 30 { 160 } else { 20 };
        let sensors: LogosSensors = [
            hunger_i16, fatigue_i16, food_avail_i16, mat_avail_i16,
            hazard_i16, shelter_cue, scarcity_i16, opportunity_i16,
        ];
        let has_sites = active_sites_by_settlement.contains_key(&sid);
        let has_trade = !peace_trade_partners.get(&sid).is_none_or(Vec::is_empty);
        let legal: [bool; LOGOS_OUTPUTS] = [
            true,                                         // Work
            true,                                         // GatherFood
            true,                                         // GatherBuildMat
            has_sites,                                    // Build
            true,                                         // Rest
            true,                                         // SeekShelter
            hazard_i16 > 0,                               // Flee
            has_trade || scarcity_i16 > 180,              // TradeOrRelocate
        ];
        let (intent, used_neural) = civ.inhabitants[idx].logos.decide(sensors, legal);
        civ.inhabitants[idx].last_intent = intent;
        civ.inhabitants[idx].used_neural_last_tick = used_neural;
        let pre_energy = i16::from(civ.inhabitants[idx].energy);
        let pre_hunger = i16::from(civ.inhabitants[idx].hunger);

        // Authoritative execution of chosen goal — never bypasses physical rules.
        if hazard_i16 >= LOGOS_Q {
            if !enable_refuge || civ.inhabitants[idx].goal != ActionGoal::Relocate {
                civ.inhabitants[idx].goal = ActionGoal::FleeHazard;
            }
            if let Some((nx, ny)) = cardinal_neighbors(cx, cy)
                .find(|&(nx, ny)| is_tile_passable(surface, &bridges, nx, ny) && !surface.is_tile_hot(nx, ny))
            {
                move_citizen(&mut civ.inhabitants[idx], nx, ny);
                civ.ledger.record_traffic(surface, nx, ny);
            }
        } else if refuge.is_some_and(|compatible| super::refuge::step_resident(
            civ, surface, &bridges, idx, tick, &mut refuge_budget, compatible)) {
            // A resident is following or safely waiting on a persisted relocation.
        } else if !civ.inhabitants[idx].carry.is_empty() && civ.inhabitants[idx].goal == ActionGoal::ReturnCargo {
            // Walk back to owning settlement and physically deposit carried cargo.
            if cx.abs_diff(site.0) + cy.abs_diff(site.1) <= 1 {
                if let (Some(kind), amt) = (civ.inhabitants[idx].carry.kind, civ.inhabitants[idx].carry.amount) {
                    if let Some(s) = civ.polis.get_mut(sid) {
                        let stored = s.deposit(kind, u32::from(amt));
                        if stored > 0 {
                            match kind {
                                ResourceKind::Food => {
                                    s.stats.food_produced = s.stats.food_produced.saturating_add(stored);
                                    report.food_delivered += stored;
                                }
                                ResourceKind::Wood => {
                                    s.stats.wood_produced = s.stats.wood_produced.saturating_add(stored);
                                    report.wood_delivered += stored;
                                }
                                ResourceKind::Stone => {
                                    s.stats.stone_produced = s.stats.stone_produced.saturating_add(stored);
                                    report.stone_delivered += stored;
                                }
                                ResourceKind::Ore => {
                                    s.stats.ore_produced = s.stats.ore_produced.saturating_add(stored);
                                    report.ore_delivered += stored;
                                }
                                _ => {}
                            }
                            if stored == u32::from(amt) {
                                civ.inhabitants[idx].carry.clear();
                                civ.inhabitants[idx].goal = ActionGoal::Idle;
                            } else {
                                civ.inhabitants[idx].carry.amount -= stored as u16;
                            }
                        } else {
                            // Full warehouse: drop goal safely without destroying stock.
                            civ.inhabitants[idx].goal = ActionGoal::Idle;
                        }
                    }
                }
            } else if let Some((nx, ny)) = next_step_towards(surface, &bridges, (cx, cy), site, bfs_budget) {
                move_citizen(&mut civ.inhabitants[idx], nx, ny);
                civ.ledger.record_traffic(surface, nx, ny);
            }
        } else if civ.inhabitants[idx].hunger >= URGENT_MEAL_HUNGER
            && civ.inhabitants[idx].carry.is_empty()
            && !matches!(civ.inhabitants[idx].goal, ActionGoal::TradeOutbound | ActionGoal::TradeReturn | ActionGoal::Relocate)
            && civ.polis.get(sid).is_some_and(|settlement| settlement.inventory.food > 0)
            && let Some((nx, ny)) = next_step_within(
                surface, &bridges, (cx, cy), site, bfs_budget, STORE_MEAL_RADIUS, false)
        {
            civ.inhabitants[idx].goal = ActionGoal::Eat;
            move_citizen(&mut civ.inhabitants[idx], nx, ny);
            civ.ledger.record_traffic(surface, nx, ny);
        } else if intent == LogosIntent::Rest || civ.inhabitants[idx].energy < 18 {
            civ.inhabitants[idx].goal = ActionGoal::Rest;
            if cx.abs_diff(site.0) + cy.abs_diff(site.1) > 2 {
                if let Some((nx, ny)) = next_step_towards(surface, &bridges, (cx, cy), site, bfs_budget) {
                    move_citizen(&mut civ.inhabitants[idx], nx, ny);
                }
            } else {
                civ.inhabitants[idx].energy = civ.inhabitants[idx].energy.saturating_add(16).min(100);
                civ.inhabitants[idx].health = civ.inhabitants[idx].health.saturating_add(2).min(MAX_CITIZEN_HEALTH);
            }
        } else if !enable_refuge && intent == LogosIntent::TradeOrRelocate && civ.polis.get(sid).is_some_and(|s| s.famine_ticks >= 12) {
            // Voluntary migration away from prolonged famine to a peaceful settlement with beds.
            if let Some(target_sid) = peace_trade_partners.get(&sid).and_then(|list| {
                list.iter().copied().find(|&other| {
                    civ.polis.get(other).is_some_and(|o| {
                        surface.is_terrain_walkable(o.site.0, o.site.1) && !o.is_abandoned()
                            && o.population_count < o.housing_capacity && o.inventory.food > 8
                    })
                })
            }) {
                let target_site = settlement_sites[&target_sid];
                civ.inhabitants[idx].goal = ActionGoal::Relocate;
                civ.inhabitants[idx].target_settlement = Some(target_sid);
                if cx.abs_diff(target_site.0) + cy.abs_diff(target_site.1) <= 2 {
                    let old_id = civ.inhabitants[idx].id;
                    civ.inhabitants[idx].settlement_id = target_sid;
                    civ.inhabitants[idx].goal = ActionGoal::Idle;
                    civ.inhabitants[idx].target_settlement = None;
                    civ.inhabitants[idx].memories.remember(MemoryBank::SignificantEvent, target_site.0, target_site.1, 40, tick);
                    civ.chronicle.record(tick, EventKind::Migration, Some(sid), Some(target_sid), Some(old_id), 1);
                } else if let Some((nx, ny)) = next_step_towards(surface, &bridges, (cx, cy), target_site, bfs_budget) {
                    move_citizen(&mut civ.inhabitants[idx], nx, ny);
                }
            }
        } else {
            // Occupation-driven physical behavior (with LOGOS priority guidance).
            let occ = civ.inhabitants[idx].occupation;
            let has_tools = settlement_has_workshop.get(&sid).copied().unwrap_or(false)
                && civ.polis.get(sid).is_some_and(|s| s.inventory.tools > 0);
            let carry_cap = occ.carry_capacity(has_tools);

            // Handle active building delivery & construction for Builders (and non-extractors when Build intent chosen).
            let should_build = active_sites_by_settlement.contains_key(&sid)
                && (occ == Occupation::Builder
                    || (intent == LogosIntent::Build
                        && !matches!(occ, Occupation::Woodcutter | Occupation::Miner | Occupation::Forager | Occupation::Farmer)));

            // Handle active trade caravan for Traders.
            if matches!(civ.inhabitants[idx].goal, ActionGoal::TradeOutbound | ActionGoal::TradeReturn)
                || (occ == Occupation::Trader && !peace_trade_partners.get(&sid).is_none_or(Vec::is_empty))
            {
                step_trader(civ, surface, &bridges, idx, sid, site, &peace_trade_partners, bfs_budget, tick, &mut report);
            } else if occ == Occupation::Guard && step_guard_patrol(civ, surface, &bridges, idx, sid, site, bfs_budget, &mut combat_damage) {
                // Handled guard patrol / skirmish.
            } else if occ == Occupation::Healer && step_healer(civ, surface, &bridges, idx, sid, bfs_budget) {
                // Handled healing.
            } else if should_build {
                if let Some(indices) = active_sites_by_settlement.get(&sid) {
                    let b_idx = indices[0];
                    step_builder(civ, surface, &bridges, idx, sid, site, b_idx, bfs_budget, tick, &mut report);
                }
            } else if occ == Occupation::Farmer && farms_by_settlement.contains_key(&sid) {
                let f_idx = farms_by_settlement[&sid][idx % farms_by_settlement[&sid].len()];
                step_farmer(civ, surface, &bridges, idx, sid, site, f_idx, has_tools, bfs_budget,
                    season.uses_farm_calendar(), &mut report);
            } else if occ == Occupation::Explorer && !is_mass_scale {
                step_explorer(civ, surface, &bridges, idx, sid, site, bfs_budget, tick);
            } else {
                // Resource extraction: Forager/Hunter -> Food, Woodcutter -> Wood, Miner -> Stone/Ore.
                let desired_kind = if civ.inhabitants[idx].hunger >= 65
                    || (intent == LogosIntent::GatherFood && occ != Occupation::Miner && occ != Occupation::Woodcutter)
                    || (civ.polis.get(sid).is_some_and(|s| s.inventory.food < u32::from(s.population_count))
                        && occ != Occupation::Miner)
                {
                    ResourceKind::Food
                } else {
                    match occ {
                        Occupation::Woodcutter => ResourceKind::Wood,
                        Occupation::Miner => {
                            if tick.is_multiple_of(3) { ResourceKind::Ore } else { ResourceKind::Stone }
                        }
                        Occupation::Builder => ResourceKind::Wood,
                        _ => ResourceKind::Food,
                    }
                };
                step_gatherer(
                    civ, surface, &bridges, idx, sid, site, desired_kind,
                    carry_cap, bfs_budget, is_mass_scale, tick,
                );
            }
        }

        // Workshop crafting when settlement has raw wood/ore and idle capacity.
        if settlement_has_workshop.get(&sid).copied().unwrap_or(false)
            && tick.is_multiple_of(10)
            && civ.inhabitants[idx].occupation == Occupation::Builder
            && civ.inhabitants[idx].x.abs_diff(site.0) + civ.inhabitants[idx].y.abs_diff(site.1) <= 3
        {
            if let Some(s) = civ.polis.get_mut(sid) {
                if s.inventory.wood >= 2 && s.inventory.ore >= 1 && s.inventory.tools < u32::from(s.population_count) {
                    s.inventory.take(ResourceKind::Wood, 2);
                    s.inventory.take(ResourceKind::Ore, 1);
                    s.deposit(ResourceKind::Tools, 1);
                    s.stats.tools_crafted = s.stats.tools_crafted.saturating_add(1);
                } else if s.inventory.wood >= 2 && s.inventory.stone >= 1 && s.inventory.goods < 40 {
                    s.inventory.take(ResourceKind::Wood, 2);
                    s.inventory.take(ResourceKind::Stone, 1);
                    s.deposit(ResourceKind::Goods, 2);
                    s.stats.goods_crafted = s.stats.goods_crafted.saturating_add(2);
                }
            }
        }

        // Update animation state strictly from physical movement & action.
        let moved = civ.inhabitants[idx].x != prev_x || civ.inhabitants[idx].y != prev_y;
        civ.inhabitants[idx].update_anim_from_goal(moved);

        // Settle LOGOS reward against real deterministic energy/hunger outcome.
        if used_neural {
            let energy_delta = i16::from(civ.inhabitants[idx].energy) - pre_energy;
            let hunger_delta = pre_hunger - i16::from(civ.inhabitants[idx].hunger);
            let reward = (energy_delta + hunger_delta).clamp(-32, 32);
            civ.inhabitants[idx].logos.settle(intent, reward);
        }
    }

    // Apply bounded non-gore combat damage from guard skirmishes.
    for (target_id, dmg) in combat_damage {
        if let Some(pos) = civ.inhabitants.iter().position(|c| c.id == target_id) {
            civ.inhabitants[pos].health = civ.inhabitants[pos].health.saturating_sub(dmg);
            if civ.inhabitants[pos].health == 0 && !dead_indices.contains(&pos) {
                dead_indices.push(pos);
            }
        }
    }

    // Remove dead citizens stably (descending index order).
    dead_indices.sort_unstable();
    dead_indices.dedup();
    for idx in dead_indices.into_iter().rev() {
        let dead = civ.inhabitants.remove(idx);
        report.deaths += 1;
        if let Some(s) = civ.polis.get_mut(dead.settlement_id) {
            s.stats.deaths = s.stats.deaths.saturating_add(1);
        }
        civ.chronicle.record(tick, EventKind::Death, Some(dead.settlement_id), None, Some(dead.id), 0);
    }

    // 5. Food spoilage on surplus beyond granary protection.
    if tick.is_multiple_of(SPOILAGE_INTERVAL_TICKS) {
        for s in civ.polis.iter_mut() {
            if !surface.is_loaded(s.site.0, s.site.1) { continue; }
            let protected = s.granary_capacity.max(u32::from(s.population_count) * 6);
            if s.inventory.food > protected {
                let excess = s.inventory.food - protected;
                let spoil = (excess / 8).max(1).min(excess);
                s.inventory.take(ResourceKind::Food, spoil);
                s.stats.food_spoiled = s.stats.food_spoiled.saturating_add(spoil);
                report.food_spoiled += spoil;
            }
        }
    }

    // 6. Growth, births (with trait inheritance + social bonds), abandonment, and recovery.
    process_demographics(civ, surface, tick, &mut report);

    // 7. Evaluate diplomacy, trade agreements, polities, and causal conflicts.
    if tick.is_multiple_of(8) {
        step_diplomacy_and_polities(civ, surface, tick, enable_refuge, &bridges);
    }

    // 8. Re-sync population counters & tiers.
    sync_population_counts(civ);
    report
}

fn move_citizen(c: &mut Inhabitant, nx: u16, ny: u16) {
    if nx < c.x { c.facing_west = true; }
    else if nx > c.x { c.facing_west = false; }
    c.x = nx;
    c.y = ny;
    c.energy = c.energy.saturating_sub(1);
}

fn step_gatherer(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    sid: SettlementId,
    site: (u16, u16),
    kind: ResourceKind,
    carry_cap: u16,
    bfs_budget: usize,
    is_mass_scale: bool,
    tick: u64,
) {
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
    // Pick goal enum matching resource type.
    let goal = match kind {
        ResourceKind::Food => ActionGoal::HarvestFood,
        ResourceKind::Wood => ActionGoal::HarvestWood,
        ResourceKind::Stone => ActionGoal::HarvestStone,
        ResourceKind::Ore => ActionGoal::HarvestOre,
        _ => ActionGoal::HarvestFood,
    };

    // Check current tile first.
    if let Some(stock) = civ.ledger.ensure(surface, cx, cy) {
        if stock.remaining(kind) > 0 {
            let taken = stock.take(kind, carry_cap.min(4));
            if taken > 0 {
                civ.inhabitants[idx].carry.kind = Some(kind);
                civ.inhabitants[idx].carry.amount = taken;
                civ.inhabitants[idx].goal = ActionGoal::ReturnCargo;
                civ.inhabitants[idx].energy = civ.inhabitants[idx].energy.saturating_sub(2);
                let bank = if kind == ResourceKind::Food { MemoryBank::FoodSource } else { MemoryBank::ResourceSite };
                civ.inhabitants[idx].memories.remember(bank, cx, cy, 45, tick);
                return;
            }
        }
    }

    // Use remembered tile if still valid, otherwise search within bounded radius.
    let bank = if kind == ResourceKind::Food { MemoryBank::FoodSource } else { MemoryBank::ResourceSite };
    let mem_target = civ.inhabitants[idx]
        .memories
        .get(bank)
        .map(|m| (m.x, m.y))
        .filter(|&(mx, my)| {
            surface.is_loaded(mx, my)
                && civ.ledger.get(mx, my).is_some_and(|st| st.remaining(kind) > 0)
        });

    let radius = if is_mass_scale { 4 } else { RESOURCE_SEARCH_RADIUS };
    let target = mem_target.or_else(|| find_resource_tile(civ, surface, bridges, site, kind, radius));

    if let Some((tx, ty)) = target {
        civ.inhabitants[idx].target_tile = (tx, ty);
        civ.inhabitants[idx].goal = goal;
        if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), (tx, ty), bfs_budget) {
            move_citizen(&mut civ.inhabitants[idx], nx, ny);
            civ.ledger.record_traffic(surface, nx, ny);
        }
    } else {
        // Record resource depletion if none remains near the settlement.
        if kind != ResourceKind::Food {
            if let Some(s) = civ.polis.get_mut(sid) {
                s.risk.scarcity_score = s.risk.scarcity_score.saturating_add(4).min(100);
            }
        }
        civ.inhabitants[idx].goal = ActionGoal::Idle;
    }
}

fn find_resource_tile(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    center: (u16, u16),
    kind: ResourceKind,
    radius: u16,
) -> Option<(u16, u16)> {
    for r in 0..=radius {
        for dy in -(r as i32)..=(r as i32) {
            for dx in -(r as i32)..=(r as i32) {
                if dx.unsigned_abs() + dy.unsigned_abs() != u32::from(r) {
                    continue;
                }
                let Some(tx) = center.0.checked_add_signed(dx as i16) else { continue; };
                let Some(ty) = center.1.checked_add_signed(dy as i16) else { continue; };
                if !is_tile_passable(surface, bridges, tx, ty) { continue; }
                if let Some(stock) = civ.ledger.ensure(surface, tx, ty) {
                    if stock.remaining(kind) > 0 {
                        return Some((tx, ty));
                    }
                }
            }
        }
    }
    None
}

fn step_farmer(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    _sid: SettlementId,
    _site: (u16, u16),
    farm_idx: usize,
    has_tools: bool,
    bfs_budget: usize,
    climate_enabled: bool,
    _report: &mut CivilizationTickReport,
) {
    let (fx, fy, growth) = {
        let b = &civ.buildings[farm_idx];
        (b.x, b.y, b.crop_growth)
    };
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
    civ.inhabitants[idx].goal = ActionGoal::FarmWork;
    if climate_enabled {
        // If a previous delivery was refused by full storage, return the
        // existing cargo instead of overwriting it with a new harvest.
        if !civ.inhabitants[idx].carry.is_empty() {
            civ.inhabitants[idx].goal = ActionGoal::ReturnCargo;
            return;
        }
        if !farm_ground_ready(surface,fx,fy) { return; }
    }
    if cx.abs_diff(fx) + cy.abs_diff(fy) <= 1 {
        if growth >= 2 {
            let yield_food = if has_tools { 6 } else { 4 };
            civ.buildings[farm_idx].crop_growth = 0;
            civ.inhabitants[idx].carry.kind = Some(ResourceKind::Food);
            civ.inhabitants[idx].carry.amount = yield_food;
            civ.inhabitants[idx].goal = ActionGoal::ReturnCargo;
        }
    } else if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), (fx, fy), bfs_budget) {
        move_citizen(&mut civ.inhabitants[idx], nx, ny);
    }
}

fn step_builder(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    sid: SettlementId,
    site: (u16, u16),
    b_idx: usize,
    bfs_budget: usize,
    tick: u64,
    report: &mut CivilizationTickReport,
) {
    let (bx, by, miss_w, miss_s, kind) = {
        let b = &civ.buildings[b_idx];
        (b.x, b.y, b.missing_wood(), b.missing_stone(), b.kind)
    };
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);

    // If holding a non-construction cargo (e.g. leftover Food from foraging), drop it off first.
    if let Some(ck) = civ.inhabitants[idx].carry.kind {
        if !matches!(ck, ResourceKind::Wood | ResourceKind::Stone) && civ.inhabitants[idx].carry.amount > 0 {
            if cx.abs_diff(site.0) + cy.abs_diff(site.1) <= 1 {
                let amt = u32::from(civ.inhabitants[idx].carry.amount);
                if let Some(s) = civ.polis.get_mut(sid) {
                    let stored = s.deposit(ck, amt);
                    if stored < amt && ck == ResourceKind::Food {
                        s.stats.food_spoiled = s.stats.food_spoiled.saturating_add(amt - stored);
                    }
                    civ.inhabitants[idx].carry.clear();
                    if stored < amt && ck != ResourceKind::Food {
                        return;
                    }
                }
            } else {
                civ.inhabitants[idx].goal = ActionGoal::ReturnCargo;
                if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), site, bfs_budget) {
                    move_citizen(&mut civ.inhabitants[idx], nx, ny);
                }
                return;
            }
        }
    }

    // If building needs materials and worker is empty-handed, withdraw from settlement stockpile.
    if civ.inhabitants[idx].carry.is_empty() && (miss_w > 0 || miss_s > 0) {
        if cx.abs_diff(site.0) + cy.abs_diff(site.1) <= 1 {
            if let Some(s) = civ.polis.get_mut(sid) {
                if miss_w > 0 && s.inventory.wood > 0 {
                    let take = s.inventory.take(ResourceKind::Wood, u32::from(miss_w).min(6));
                    if take > 0 {
                        civ.inhabitants[idx].carry.kind = Some(ResourceKind::Wood);
                        civ.inhabitants[idx].carry.amount = take as u16;
                        s.stats.wood_spent = s.stats.wood_spent.saturating_add(take);
                    }
                } else if miss_s > 0 && s.inventory.stone > 0 {
                    let take = s.inventory.take(ResourceKind::Stone, u32::from(miss_s).min(6));
                    if take > 0 {
                        civ.inhabitants[idx].carry.kind = Some(ResourceKind::Stone);
                        civ.inhabitants[idx].carry.amount = take as u16;
                        s.stats.stone_spent = s.stats.stone_spent.saturating_add(take);
                    }
                }
            }
        } else {
            civ.inhabitants[idx].goal = ActionGoal::Construct;
            if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), site, bfs_budget) {
                move_citizen(&mut civ.inhabitants[idx], nx, ny);
            }
            return;
        }
    }

    // Walk to the building site (adjacent is sufficient, essential for Bridges/Docks!).
    civ.inhabitants[idx].goal = ActionGoal::Construct;
    if cx.abs_diff(bx) + cy.abs_diff(by) <= 1 {
        if let (Some(ck), amt) = (civ.inhabitants[idx].carry.kind, civ.inhabitants[idx].carry.amount) {
            if ck == ResourceKind::Wood {
                let deliver = amt.min(miss_w);
                civ.buildings[b_idx].wood_delivered += deliver;
                if deliver == amt { civ.inhabitants[idx].carry.clear(); }
                else { civ.inhabitants[idx].carry.amount -= deliver; }
            } else if ck == ResourceKind::Stone {
                let deliver = amt.min(miss_s);
                civ.buildings[b_idx].stone_delivered += deliver;
                if deliver == amt { civ.inhabitants[idx].carry.clear(); }
                else { civ.inhabitants[idx].carry.amount -= deliver; }
            }
        }
        if civ.buildings[b_idx].materials_ready() {
            let completed = civ.buildings[b_idx].advance_work(1);
            if completed {
                report.buildings_completed += 1;
                let bid = civ.buildings[b_idx].id;
                civ.chronicle.record(tick, EventKind::BuildingCompleted, Some(sid), None, Some(civ.inhabitants[idx].id), bid.0);
                // If building is a road/bridge mark tile.
                if kind == BuildingKind::Road {
                    civ.inhabitants[idx].memories.remember(MemoryBank::ShelterSite, bx, by, 30, tick);
                }
            }
        }
    } else if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), (bx, by), bfs_budget) {
        move_citizen(&mut civ.inhabitants[idx], nx, ny);
        civ.ledger.record_traffic(surface, nx, ny);
    }
}

/// Read-only assessment of the current loaded surface; never persisted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TradeRouteStatus {
    Reachable,
    NoLoadedRoute,
    SearchLimit,
}

/// A bounded reachability check for cardinal-adjacent warehouse access.
/// NoLoadedRoute describes only loaded terrain; beyond the streaming boundary
/// it cannot establish that a route is physically impossible.
pub fn trade_route_status(
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    start: (u16, u16),
    destination: (u16, u16),
    max_nodes: usize,
) -> TradeRouteStatus {
    trade_route(surface, bridges, start, destination, max_nodes).0
}

#[inline]
fn distance(a: (u16, u16), b: (u16, u16)) -> u32 {
    u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1))
}

fn trade_route(
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    start: (u16, u16),
    destination: (u16, u16),
    max_nodes: usize,
) -> (TradeRouteStatus, Option<(u16, u16)>) {
    use TradeRouteStatus::*;
    if !is_tile_passable(surface, bridges, start.0, start.1)
        || !is_tile_passable(surface, bridges, destination.0, destination.1)
    {
        return (NoLoadedRoute, None);
    }
    let h = |tile| distance(tile, destination).saturating_sub(1);
    if h(start) == 0 {
        return (Reachable, None);
    }

    // A* with a consistent heuristic and stable coordinate ties. Prefer
    // greater progress at equal estimates to avoid flooding a broad open grid.
    let mut open = BTreeSet::from([(h(start), Reverse(0u32), start)]);
    let mut known = BTreeMap::from([(start, (0u32, start))]);
    for _ in 0..max_nodes.min(MAX_TRADE_ROUTE_NODES) {
        let Some((_, Reverse(cost), here)) = open.pop_first() else {
            return (NoLoadedRoute, None);
        };
        let first = known[&here].1;
        if h(here) == 0 {
            return (Reachable, Some(first));
        }
        for next in cardinal_neighbors(here.0, here.1) {
            if !is_tile_passable(surface, bridges, next.0, next.1) {
                continue;
            }
            let next_cost = cost + 1;
            if let Some(&(old, _)) = known.get(&next) {
                if old <= next_cost {
                    continue;
                }
                open.remove(&(old + h(next), Reverse(old), next));
            }
            known.insert(next, (next_cost, if here == start { next } else { first }));
            open.insert((next_cost + h(next), Reverse(next_cost), next));
        }
    }
    (if open.is_empty() { NoLoadedRoute } else { SearchLimit }, None)
}

fn trade_offer(s: &SettlementState) -> Option<(ResourceKind, u32)> {
    if s.inventory.wood > 14 {
        Some((ResourceKind::Wood, 4))
    } else if s.inventory.stone > 10 {
        Some((ResourceKind::Stone, 4))
    } else if s.inventory.food > u32::from(s.population_count) * 5 + 6 {
        Some((ResourceKind::Food, 4))
    } else if s.inventory.goods > 2 {
        Some((ResourceKind::Goods, 2))
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn step_trader(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    sid: SettlementId,
    site: (u16, u16),
    partners: &BTreeMap<SettlementId, Vec<SettlementId>>,
    bfs_budget: usize,
    tick: u64,
    report: &mut CivilizationTickReport,
) {
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
    let route_budget = bfs_budget.saturating_mul(2);
    if civ.inhabitants[idx].goal == ActionGoal::TradeReturn {
        if cx.abs_diff(site.0) + cy.abs_diff(site.1) <= 1 {
            if let (Some(kind), amt) = (civ.inhabitants[idx].carry.kind, civ.inhabitants[idx].carry.amount) {
                let Some(s) = civ.polis.get_mut(sid) else { return; };
                let amount = u32::from(amt);
                if s.storage_room(kind) < amount { return; }
                let stored = s.deposit(kind, amount);
                s.stats.trade_in = s.stats.trade_in.saturating_add(stored);
            }
            civ.inhabitants[idx].carry.clear();
            civ.inhabitants[idx].goal = ActionGoal::Idle;
            civ.inhabitants[idx].target_settlement = None;
            civ.inhabitants[idx].trade_return_kind = None;
            report.trades_completed += 1;
        } else if let Some((nx, ny)) = trade_route(surface, bridges, (cx, cy), site, route_budget).1 {
            move_citizen(&mut civ.inhabitants[idx], nx, ny);
            civ.ledger.record_traffic(surface, nx, ny);
        }
        return;
    }

    if civ.inhabitants[idx].carry.is_empty() && distance((cx, cy), site) <= 1 {
        let Some((kind, amount)) = civ.polis.get(sid).and_then(trade_offer) else { return; };
        let Some(candidates) = partners.get(&sid) else { return; };
        let mut probes = 0;
        let target = candidates.iter().find_map(|&candidate| {
            let dst = civ.polis.get(candidate)?;
            if candidate == sid
                || matches!(dst.status, SettlementStatus::Abandoned { .. })
                || dst.storage_room(kind) < amount
                || !is_tile_passable(surface, bridges, dst.site.0, dst.site.1)
                || probes == MAX_TRADE_ROUTE_PROBES
            {
                return None;
            }
            probes += 1;
            (trade_route_status(surface, bridges, (cx, cy), dst.site, route_budget)
                == TradeRouteStatus::Reachable).then_some(candidate)
        });
        let Some(target_sid) = target else { return; };
        let Some(src) = civ.polis.get_mut(sid) else { return; };
        let loaded = src.inventory.take(kind, amount);
        src.stats.trade_out = src.stats.trade_out.saturating_add(loaded);
        let trader = &mut civ.inhabitants[idx];
        trader.carry.kind = Some(kind);
        trader.carry.amount = loaded as u16;
        trader.target_settlement = Some(target_sid);
        trader.goal = ActionGoal::TradeOutbound;
        return;
    }

    // Loaded caravans never retarget in response to a blockage. This keeps
    // ownership, historic cargo, and save continuation unchanged.
    let Some(target_sid) = civ.inhabitants[idx].target_settlement else { return; };
    let Some(target_site) = civ.polis.get(target_sid).map(|s| s.site) else { return; };
    if !is_tile_passable(surface, bridges, target_site.0, target_site.1) { return; }

    if civ.inhabitants[idx].goal == ActionGoal::TradeOutbound {
        if cx.abs_diff(target_site.0) + cy.abs_diff(target_site.1) <= 1 {
            // Wait for room for the whole delivery. A caravan has only one
            // cargo slot, so never replace a rejected remainder with return goods.
            let delivered_amt = u32::from(civ.inhabitants[idx].carry.amount);
            let Some(k) = civ.inhabitants[idx].carry.kind else { return; };
            let Some(dst) = civ.polis.get_mut(target_sid) else { return; };
            if delivered_amt == 0 || dst.storage_room(k) < delivered_amt { return; }
            let stored = dst.deposit(k, delivered_amt);
            dst.stats.trade_in = dst.stats.trade_in.saturating_add(stored);
            // Fair exchange starts only after a committed delivery.
            let (returned_kind, returned_amt) =
                if k != ResourceKind::Food && dst.inventory.food > u32::from(dst.population_count) * 4 + 4 {
                    (Some(ResourceKind::Food), dst.inventory.take(ResourceKind::Food, 3))
                } else if k != ResourceKind::Stone && dst.inventory.stone >= 4 {
                    (Some(ResourceKind::Stone), dst.inventory.take(ResourceKind::Stone, 3))
                } else if k != ResourceKind::Wood && dst.inventory.wood >= 6 {
                    (Some(ResourceKind::Wood), dst.inventory.take(ResourceKind::Wood, 3))
                } else {
                    (None, 0)
                };
            dst.stats.trade_out = dst.stats.trade_out.saturating_add(returned_amt);
            civ.inhabitants[idx].carry.kind = returned_kind;
            civ.inhabitants[idx].carry.amount = returned_amt as u16;
            civ.inhabitants[idx].goal = ActionGoal::TradeReturn;
            civ.inhabitants[idx].memories.remember(MemoryBank::TradeRoute, target_site.0, target_site.1, 60, tick);

            let pair = civ.diplomacy.ensure(sid, target_sid);
            pair.trade_volume = pair.trade_volume.saturating_add(stored + returned_amt);
            pair.adjust_trust(4);
            civ.chronicle.record(tick, EventKind::TradeCompleted, Some(sid), Some(target_sid), Some(civ.inhabitants[idx].id), stored);
        } else if let Some((nx, ny)) = trade_route(surface, bridges, (cx, cy), target_site, route_budget).1 {
            move_citizen(&mut civ.inhabitants[idx], nx, ny);
            civ.ledger.record_traffic(surface, nx, ny);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn step_guard_patrol(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    sid: SettlementId,
    site: (u16, u16),
    bfs_budget: usize,
    damage_out: &mut Vec<(InhabitantId, u8)>,
) -> bool {
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
    // Check for hostile citizen in adjacent tiles.
    let hostile_target = civ.inhabitants.iter().find(|other| {
        other.settlement_id != sid
            && surface.is_loaded(other.x, other.y)
            && civ.polis.get(other.settlement_id)
                .is_some_and(|s| surface.is_loaded(s.site.0, s.site.1))
            && civ.diplomacy.are_hostile(sid, other.settlement_id)
            && other.x.abs_diff(cx) + other.y.abs_diff(cy) <= 1
    }).map(|o| o.id);

    if let Some(tid) = hostile_target {
        civ.inhabitants[idx].goal = ActionGoal::GuardPatrol;
        damage_out.push((tid, 12));
        return true;
    }

    // Patrol perimeter or border tower.
    let tower_pos = civ.buildings.iter().find(|b| {
        b.settlement_id == sid && matches!(b.kind, BuildingKind::GuardTower | BuildingKind::Fortress) && b.stage.is_operational()
    }).map(|b| (b.x, b.y));
    let post = tower_pos.unwrap_or(site);
    civ.inhabitants[idx].goal = ActionGoal::GuardPatrol;
    if cx.abs_diff(post.0) + cy.abs_diff(post.1) > 1 {
        if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), post, bfs_budget) {
            move_citizen(&mut civ.inhabitants[idx], nx, ny);
        }
    }
    true
}

fn step_healer(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    sid: SettlementId,
    bfs_budget: usize,
) -> bool {
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
    let patient = civ.inhabitants.iter().enumerate().find(|(j, other)| {
        *j != idx && other.settlement_id == sid && other.health < 85
            && surface.is_loaded(other.x, other.y)
    }).map(|(j, o)| (j, o.x, o.y));
    let Some((p_idx, px, py)) = patient else { return false; };
    civ.inhabitants[idx].goal = ActionGoal::Heal;
    if cx.abs_diff(px) + cy.abs_diff(py) <= 1 {
        civ.inhabitants[p_idx].health = civ.inhabitants[p_idx].health.saturating_add(14).min(MAX_CITIZEN_HEALTH);
    } else if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), (px, py), bfs_budget) {
        move_citizen(&mut civ.inhabitants[idx], nx, ny);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn step_explorer(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    bridges: &BTreeSet<(u16, u16)>,
    idx: usize,
    _sid: SettlementId,
    site: (u16, u16),
    bfs_budget: usize,
    tick: u64,
) {
    let (cx, cy) = (civ.inhabitants[idx].x, civ.inhabitants[idx].y);
    let id = civ.inhabitants[idx].id.0;
    let dx = match ((tick / 8).wrapping_add(id)) % 4 { 0 => 5, 1 => -5, _ => 0 };
    let dy = match ((tick / 8).wrapping_add(id)) % 4 { 2 => 5, 3 => -5, _ => 0 };
    let tx = site.0.saturating_add_signed(dx);
    let ty = site.1.saturating_add_signed(dy);
    civ.inhabitants[idx].goal = ActionGoal::Explore;
    if surface.is_loaded(tx, ty) {
        if let Some((nx, ny)) = next_step_towards(surface, bridges, (cx, cy), (tx, ty), bfs_budget) {
            move_citizen(&mut civ.inhabitants[idx], nx, ny);
        }
    }
}

fn update_building_hazards(civ: &mut CivilizationState, surface: &dyn WorldSurfaceAccess, tick: u64) {
    for b in &mut civ.buildings {
        if !surface.is_loaded(b.x, b.y) { continue; }
        let Some(tile) = surface.live_tile(b.x, b.y) else { continue; };
        if tile.lava > 0 || tile.burning {
            b.hp = b.hp.saturating_sub(15);
            if b.hp == 0 {
                if b.stage != BuildingStage::Abandoned {
                    b.stage = BuildingStage::Abandoned;
                    civ.chronicle.record(tick, EventKind::BuildingAbandoned, Some(b.settlement_id), None, None, b.id.0);
                }
            } else if b.stage == BuildingStage::Complete {
                b.stage = BuildingStage::Damaged;
                civ.chronicle.record(tick, EventKind::BuildingDamaged, Some(b.settlement_id), None, None, b.id.0);
            }
        }
    }
}

fn refresh_settlement_metrics(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    tick: u64,
    _report: &mut CivilizationTickReport,
) {
    let sids = civ.polis.ids();
    for sid in sids {
        let Some(s) = civ.polis.get(sid) else { continue; };
        if !surface.is_loaded(s.site.0, s.site.1) { continue; }
        let mut housing = 2u16;
        let mut storage = 120u32;
        let mut granary = 0u32;
        let mut completed = 0usize;
        for b in civ.buildings.iter().filter(|b| b.settlement_id == sid && b.stage.is_operational()) {
            housing = housing.saturating_add(b.kind.housing_bonus());
            storage = storage.saturating_add(b.kind.storage_bonus());
            granary = granary.saturating_add(b.kind.granary_bonus());
            if !b.kind.is_infrastructure() { completed += 1; }
        }
        let pop = civ.inhabitants.iter().filter(|c| c.settlement_id == sid).count() as u16;
        let leader = civ.inhabitants.iter().find(|c| c.settlement_id == sid && c.occupation == Occupation::Leader)
            .or_else(|| civ.inhabitants.iter().find(|c| c.settlement_id == sid))
            .map(|c| c.id);

        if let Some(s) = civ.polis.get_mut(sid) {
            let prev_status = s.status;
            s.housing_capacity = housing;
            s.storage_capacity = storage;
            s.granary_capacity = granary;
            s.population_count = pop;
            s.leader = leader;
            s.refresh_tier(completed);
            s.influence_radius = s.base_influence();

            if surface.is_loaded(s.site.0, s.site.1) {
                let tile = surface.live_tile(s.site.0, s.site.1).unwrap();
                s.risk.site_flooded = tile.water > 4;
                s.risk.site_burning = tile.burning;
                s.risk.site_lava = tile.lava > 0;
                s.risk.adjacent_heat = surface.has_adjacent_heat(s.site.0, s.site.1);
                s.risk.flood_cut_routes = cardinal_neighbors(s.site.0, s.site.1)
                    .all(|(nx, ny)| surface.live_tile(nx, ny).is_some_and(|t| t.water > 4));
            }

            if pop == 0 {
                if !s.is_abandoned() {
                    s.status = SettlementStatus::Abandoned { tick };
                    civ.chronicle.record(tick, EventKind::SettlementAbandoned, Some(sid), None, None, 0);
                }
                for b in civ.buildings.iter_mut().filter(|b| b.settlement_id == sid) {
                    b.stage = BuildingStage::Abandoned;
                }
            } else if s.risk.site_burning || s.risk.site_lava || s.risk.site_flooded {
                s.status = SettlementStatus::Disastered;
                if prev_status != SettlementStatus::Disastered {
                    civ.chronicle.record(tick, EventKind::Disaster, Some(sid), None, None, 0);
                }
            } else if s.inventory.food == 0 {
                s.famine_ticks = s.famine_ticks.saturating_add(1);
                s.prosperity_ticks = 0;
                s.status = SettlementStatus::Famine;
                s.risk.scarcity_score = s.risk.scarcity_score.saturating_add(5).min(100);
                if prev_status != SettlementStatus::Famine {
                    civ.chronicle.record(tick, EventKind::Famine, Some(sid), None, None, 0);
                }
            } else if s.inventory.food < u32::from(pop) * 2 {
                s.famine_ticks = 0;
                s.status = SettlementStatus::Shortage;
                if prev_status != SettlementStatus::Shortage {
                    civ.chronicle.record(tick, EventKind::SupplyShortage, Some(sid), None, None, s.inventory.food);
                }
            } else {
                s.famine_ticks = 0;
                s.prosperity_ticks = s.prosperity_ticks.saturating_add(1);
                s.risk.scarcity_score = s.risk.scarcity_score.saturating_sub(2);
                s.status = SettlementStatus::Active;
                if matches!(prev_status, SettlementStatus::Famine | SettlementStatus::Disastered | SettlementStatus::Shortage) {
                    civ.chronicle.record(tick, EventKind::EconomicRecovery, Some(sid), None, None, s.inventory.food);
                } else if s.prosperity_ticks == 24 {
                    civ.chronicle.record(tick, EventKind::Prosperity, Some(sid), None, None, s.inventory.food);
                }
            }
        }
    }
}

fn plan_organic_construction(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    tick: u64,
) {
    let sids = civ.polis.ids();
    for sid in sids {
        let Some(s) = civ.polis.get(sid) else { continue; };
        if !surface.is_terrain_walkable(s.site.0, s.site.1)
            || s.is_abandoned() || s.risk.adjacent_heat
        {
            continue;
        }
        // Only queue at most one active construction site per settlement to avoid deadlocks.
        let has_active = civ.buildings.iter().any(|b| {
            b.settlement_id == sid && matches!(b.stage, BuildingStage::Foundation | BuildingStage::Framing)
        });
        if has_active { continue; }
        if civ.buildings.len() >= super::architekton::MAX_BUILDINGS_PER_WORLD { break; }

        let count_of = |k: BuildingKind| {
            civ.buildings.iter().filter(|b| b.settlement_id == sid && b.kind == k).count()
        };
        let desired = if count_of(BuildingKind::Campfire) == 0 {
            Some(BuildingKind::Campfire)
        } else if s.population_count >= s.housing_capacity && count_of(BuildingKind::PrimitiveHut) < 2 {
            Some(BuildingKind::PrimitiveHut)
        } else if count_of(BuildingKind::Farm) == 0 && s.inventory.wood >= 6 {
            Some(BuildingKind::Farm)
        } else if count_of(BuildingKind::TimberHouse) < 2 && s.inventory.wood >= 12 && s.inventory.stone >= 2 {
            Some(BuildingKind::TimberHouse)
        } else if count_of(BuildingKind::Granary) == 0 && s.inventory.wood >= 10 && s.inventory.stone >= 4 {
            Some(BuildingKind::Granary)
        } else if count_of(BuildingKind::Bridge) == 0 && s.inventory.wood >= 8 && s.inventory.stone >= 4
            && choose_building_site(surface, &civ.buildings, s.site, BuildingKind::Bridge, CONSTRUCTION_SEARCH_RADIUS).is_some()
        {
            Some(BuildingKind::Bridge)
        } else if count_of(BuildingKind::Dock) == 0 && s.inventory.wood >= 12 && s.inventory.stone >= 2
            && choose_building_site(surface, &civ.buildings, s.site, BuildingKind::Dock, CONSTRUCTION_SEARCH_RADIUS).is_some()
        {
            Some(BuildingKind::Dock)
        } else if count_of(BuildingKind::Warehouse) == 0 && s.inventory.wood >= 14 && s.inventory.stone >= 6 {
            Some(BuildingKind::Warehouse)
        } else if count_of(BuildingKind::Workshop) == 0 && s.inventory.wood >= 12 && s.inventory.stone >= 6 {
            Some(BuildingKind::Workshop)
        } else if count_of(BuildingKind::Market) == 0 && s.inventory.wood >= 14 && s.inventory.stone >= 4 {
            Some(BuildingKind::Market)
        } else if count_of(BuildingKind::StoneHouse) < 2 && s.inventory.wood >= 8 && s.inventory.stone >= 12 {
            Some(BuildingKind::StoneHouse)
        } else if count_of(BuildingKind::GuardTower) == 0 && s.inventory.wood >= 8 && s.inventory.stone >= 10 {
            Some(BuildingKind::GuardTower)
        } else if count_of(BuildingKind::CivicHall) == 0 && s.population_count >= 8 && s.inventory.wood >= 18 && s.inventory.stone >= 18 {
            Some(BuildingKind::CivicHall)
        } else if count_of(BuildingKind::Fortress) == 0 && s.population_count >= 16 && s.inventory.wood >= 24 && s.inventory.stone >= 30 {
            Some(BuildingKind::Fortress)
        } else if count_of(BuildingKind::Road) < 4 {
            // Upgrade worn dirt tiles organically into Roads.
            civ.ledger
                .iter()
                .find(|&(&(tx, ty), st)| {
                    st.traffic_wear >= 8
                        && tx.abs_diff(s.site.0) + ty.abs_diff(s.site.1) <= SETTLEMENT_CORE_RADIUS
                        && !civ.buildings.iter().any(|b| (b.x, b.y) == (tx, ty))
                })
                .map(|_| BuildingKind::Road)
        } else {
            None
        };

        let Some(kind) = desired else { continue; };
        let (wood_cost, stone_cost, _) = kind.cost();
        if s.inventory.wood < u32::from(wood_cost) || s.inventory.stone < u32::from(stone_cost) {
            continue;
        }
        let site_pos = if kind == BuildingKind::Road {
            civ.ledger
                .iter()
                .find(|&(&(tx, ty), st)| {
                    st.traffic_wear >= 8
                        && tx.abs_diff(s.site.0) + ty.abs_diff(s.site.1) <= SETTLEMENT_CORE_RADIUS
                        && !civ.buildings.iter().any(|b| (b.x, b.y) == (tx, ty))
                })
                .map(|(&pos, _)| pos)
        } else {
            choose_building_site(surface, &civ.buildings, s.site, kind, CONSTRUCTION_SEARCH_RADIUS)
        };

        if let Some((bx, by)) = site_pos {
            let bid = civ.allocate_building_id();
            civ.buildings.push(BuildingRecord::new_site(bid, sid, kind, bx, by));
            civ.chronicle.record(tick, EventKind::BuildingStarted, Some(sid), None, None, bid.0);
        }
    }
}

fn process_demographics(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    tick: u64,
    report: &mut CivilizationTickReport,
) {
    let sids = civ.polis.ids();
    for sid in sids {
        let (can_grow, site, pop_now, parents) = {
            let Some(s) = civ.polis.get(sid) else { continue; };
            let enough_food = s.inventory.food >= (u32::from(s.population_count) + 1) * 3;
            let has_beds = s.population_count < s.housing_capacity;
            let safe = surface.is_terrain_walkable(s.site.0, s.site.1)
                && !s.is_abandoned() && !s.risk.adjacent_heat;
            let grow = tick.is_multiple_of(8) && safe && has_beds && enough_food && civ.inhabitants.len() < 12_000;
            let parents: Vec<(InhabitantId, HeritableTraits)> = civ
                .inhabitants
                .iter()
                .filter(|c| c.settlement_id == sid)
                .take(2)
                .map(|c| (c.id, c.traits))
                .collect();
            (grow, s.site, s.population_count, parents)
        };
        if !can_grow || parents.is_empty() { continue; }
        let cid = civ.allocate_inhabitant_id();
        let traits = if parents.len() >= 2 {
            HeritableTraits::recombine(parents[0].1, parents[1].1, civ.seed, cid)
        } else {
            HeritableTraits::seeded(civ.seed, cid)
        };
        let occ = choose_needed_occupation(civ, sid, traits);
        let mut child = Inhabitant::new(civ.seed, cid, sid, occ, site.0, site.1, traits, civ.neural_enabled);
        for &(pid, _) in &parents {
            child.add_bond(pid, BondKind::Kin, 60);
        }
        civ.inhabitants.push(child);
        if let Some(s) = civ.polis.get_mut(sid) {
            s.stats.births = s.stats.births.saturating_add(1);
            // Charge modest birth food reserve to reflect real growth consumption.
            let _ = s.inventory.take(ResourceKind::Food, 2);
        }
        report.births += 1;
        civ.chronicle.record(tick, EventKind::Birth, Some(sid), None, Some(cid), u32::from(pop_now + 1));
        if matches!(pop_now + 1, 5 | 10 | 20 | 50 | 100) {
            civ.chronicle.record(tick, EventKind::PopulationMilestone, Some(sid), None, None, u32::from(pop_now + 1));
        }
    }
}

pub fn choose_needed_occupation(civ: &CivilizationState, sid: SettlementId, traits: HeritableTraits) -> Occupation {
    let mut counts = [0u16; 11];
    for c in civ.inhabitants.iter().filter(|c| c.settlement_id == sid) {
        counts[c.occupation as usize] += 1;
    }
    if counts[Occupation::Leader as usize] == 0 { return Occupation::Leader; }
    if counts[Occupation::Forager as usize] == 0 { return Occupation::Forager; }
    if counts[Occupation::Woodcutter as usize] == 0 { return Occupation::Woodcutter; }
    if counts[Occupation::Builder as usize] == 0 { return Occupation::Builder; }
    if counts[Occupation::Miner as usize] == 0 { return Occupation::Miner; }
    if counts[Occupation::Farmer as usize] == 0 { return Occupation::Farmer; }
    if counts[Occupation::Trader as usize] == 0 { return Occupation::Trader; }
    if counts[Occupation::Guard as usize] == 0 { return Occupation::Guard; }
    if counts[Occupation::Healer as usize] == 0 { return Occupation::Healer; }
    if counts[Occupation::Hunter as usize] == 0 { return Occupation::Hunter; }
    if counts[Occupation::Explorer as usize] == 0 { return Occupation::Explorer; }
    traits.best_occupation()
}

fn step_diplomacy_and_polities(
    civ: &mut CivilizationState,
    surface: &dyn WorldSurfaceAccess,
    tick: u64,
    living_kingdoms: bool,
    bridges: &BTreeSet<(u16, u16)>,
) {
    let sids = civ.polis.ids();
    let borders = civ.territory.contested_borders();
    let mut border_map: BTreeMap<(SettlementId, SettlementId), u16> = BTreeMap::new();
    for (a, b, count) in borders {
        border_map.insert((a, b), count);
    }

    for i in 0..sids.len() {
        for j in (i + 1)..sids.len() {
            let (a, b) = (sids[i], sids[j]);
            let (Some(sa), Some(sb)) = (civ.polis.get(a).cloned(), civ.polis.get(b).cloned()) else { continue; };
            if sa.is_abandoned() || sb.is_abandoned() { continue; }
            let pressure = border_map.get(&(a, b)).copied().unwrap_or(0);
            let complementary = (sa.inventory.wood > 12 && sb.inventory.stone > 6)
                || (sb.inventory.wood > 12 && sa.inventory.stone > 6)
                || (sa.inventory.food > 16 && sb.inventory.food < 12)
                || (sb.inventory.food > 16 && sa.inventory.food < 12);
            let both_scarce = sa.risk.scarcity_score >= 45 && sb.risk.scarcity_score >= 45;

            let shared_shortage = both_scarce
                && [&sa, &sb].iter().all(|s| s.inventory.food < u32::from(s.population_count) * 2);
            let has_meals = |s: &SettlementState| {
                s.population_count > 1
                    && s.inventory.food >= u32::from(s.population_count) * 2
                    && !s.risk.site_flooded && !s.risk.site_burning && !s.risk.site_lava
                    && surface.is_terrain_walkable(s.site.0, s.site.1)
            };
            let can_negotiate = living_kingdoms
                && civ.diplomacy.get(a, b).is_some_and(|pair|
                    pair.treaty == TreatyKind::Conflict && pair.conflict_ticks >= 1)
                && has_meals(&sa) && has_meals(&sb)
                && trade_route_status(surface, bridges, sa.site, sb.site, 128)
                    == TradeRouteStatus::Reachable;
            let mut events: Vec<EventKind> = Vec::new();
            let mut negotiated = false;
            {
                let pair = civ.diplomacy.ensure(a, b);
                let contested_last_poll = pair.border_pressure >= 3;
                pair.border_pressure = pressure;

                if living_kingdoms && matches!(pair.treaty, TreatyKind::Neutral |
                    TreatyKind::TradeAgreement | TreatyKind::Rivalry | TreatyKind::TerritorialDispute)
                {
                    // A score of 45 already reflects sustained shortages.
                    // Require actual continued contention across two polls too.
                    if pressure >= 3 && contested_last_poll && shared_shortage {
                        pair.adjust_trust(-8);
                    } else if !shared_shortage && pair.trust < 0 {
                        pair.adjust_trust(4i16.min(-pair.trust));
                    }
                }

                match pair.treaty {
                    TreatyKind::Neutral => {
                        if complementary && pair.trust >= 0 {
                            pair.treaty = TreatyKind::TradeAgreement;
                            pair.adjust_trust(8);
                            events.push(EventKind::TradeAgreementSigned);
                        } else if pressure >= 3 && both_scarce && pair.trust < 0 {
                            pair.treaty = TreatyKind::TerritorialDispute;
                            pair.adjust_trust(-12);
                            events.push(EventKind::TerritorialDispute);
                        }
                    }
                    TreatyKind::TradeAgreement => {
                        if pair.trade_volume >= 20 && pair.trust >= 25 {
                            pair.treaty = TreatyKind::MutualAssistance;
                            events.push(EventKind::AllianceFormed);
                        } else if pressure >= 4 && both_scarce && pair.trust < -10 {
                            pair.treaty = TreatyKind::Rivalry;
                            events.push(EventKind::RivalryStarted);
                        }
                    }
                    TreatyKind::MutualAssistance => {
                        if pair.trust >= 45 && pair.trade_volume >= 40 {
                            pair.treaty = TreatyKind::Alliance;
                            events.push(EventKind::AllianceFormed);
                        }
                    }
                    TreatyKind::Rivalry => {
                        if pressure >= 3 && both_scarce {
                            pair.treaty = TreatyKind::TerritorialDispute;
                            events.push(EventKind::TerritorialDispute);
                        } else if pair.trust >= 10 {
                            pair.treaty = TreatyKind::Neutral;
                        }
                    }
                    TreatyKind::TerritorialDispute => {
                        if pair.trust <= -20 && pressure >= 2 && (!living_kingdoms || shared_shortage) {
                            pair.treaty = TreatyKind::Conflict;
                            pair.conflict_ticks = 0;
                            events.push(EventKind::ConflictStarted);
                        } else if !both_scarce && pair.trust >= 0 {
                            pair.treaty = TreatyKind::Neutral;
                        }
                    }
                    TreatyKind::Conflict => {
                        pair.conflict_ticks = pair.conflict_ticks.saturating_add(1);
                        if can_negotiate || pair.conflict_ticks >= 12
                            || sa.population_count <= 1 || sb.population_count <= 1
                        {
                            negotiated = can_negotiate;
                            pair.treaty = TreatyKind::PeaceTreaty { until_tick: tick.saturating_add(40) };
                            pair.conflict_ticks = 0;
                            pair.adjust_trust(10);
                            events.push(EventKind::PeaceTreatySigned);
                        }
                    }
                    TreatyKind::PeaceTreaty { until_tick } => {
                        if tick >= until_tick {
                            pair.treaty = if pair.trust >= 10 {
                                TreatyKind::TradeAgreement
                            } else {
                                TreatyKind::Neutral
                            };
                        }
                    }
                    TreatyKind::Alliance => {}
                }
            }
            for ev in events {
                let value = u32::from(pressure) | if negotiated && ev == EventKind::PeaceTreatySigned {
                    super::concordia::NEGOTIATED_ACCORD_FLAG
                } else { 0 };
                civ.chronicle.record(tick, ev, Some(a), Some(b), None, value);
            }
        }
    }

    // Ensure every active settlement belongs to a Polity and update polity ranks.
    for sid in sids {
        if civ.polis.get(sid).is_some_and(|s| s.polity_id.is_none() && !s.is_abandoned()) {
            let pid = PolityId(civ.next_polity_id);
            civ.next_polity_id = civ.next_polity_id.saturating_add(1);
            let s = civ.polis.get(sid).unwrap().clone();
            civ.polities.push(PolityRecord::found(civ.seed, pid, &s, tick));
            if let Some(sm) = civ.polis.get_mut(sid) {
                sm.polity_id = Some(pid);
            }
            civ.chronicle.record(tick, EventKind::PolityFormed, Some(sid), None, None, pid.0);
        }
    }

    for p in &mut civ.polities {
        let mut total_pop = 0u32;
        let mut max_tier = super::polis::SettlementTier::Ruins;
        let mut allied = 0usize;
        for &mid in &p.members {
            if let Some(s) = civ.polis.get(mid) {
                total_pop += u32::from(s.population_count);
                max_tier = max_tier.max(s.tier);
                allied = allied.max(civ.diplomacy.allied_count(mid));
            }
        }
        let next_rank = PolityRank::compute(p.members.len(), total_pop, max_tier, allied);
        if next_rank != p.rank {
            p.rank = next_rank;
            civ.chronicle.record(tick, EventKind::PolityRankChanged, Some(p.capital), None, None, next_rank as u32);
        }
    }
}

pub fn sync_population_counts(civ: &mut CivilizationState) {
    let mut counts: BTreeMap<SettlementId, u16> = BTreeMap::new();
    for c in &civ.inhabitants {
        let entry = counts.entry(c.settlement_id).or_insert(0);
        *entry = entry.saturating_add(1);
    }
    for s in civ.polis.iter_mut() {
        s.population_count = counts.get(&s.id).copied().unwrap_or(0);
    }
}

/// Checks if a settlement biome produces natural food or wood.
pub fn biome_label(b: Biome) -> &'static [u8] {
    match b {
        Biome::DeepOcean => b"DEEP",
        Biome::Shallows => b"SHALLOW",
        Biome::Sand => b"SAND",
        Biome::Grass => b"GRASS",
        Biome::Forest => b"FOREST",
        Biome::Hills => b"HILLS",
        Biome::Mountain => b"MOUNTAIN",
        Biome::Snow => b"SNOW",
        Biome::Lava => b"LAVA",
    }
}

#[allow(dead_code)]
fn _keep_settlement_state_used(_: &SettlementState) {}
