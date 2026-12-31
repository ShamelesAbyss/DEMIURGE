//! Render and inspect authoritative Living Kingdoms records on the same DMR3 scene.
use super::*;
use demiurge_core::civilization::architekton::{BuildingKind as B, BuildingStage as S};
use demiurge_core::civilization::hominis::ActionGoal;
use demiurge_core::civilization::polis::ResourceKind;
use demiurge_core::living_kingdoms::{Culture, LairKind};

type Sprite = (f32, [f32; 16], i32);
const QUOTA: usize = 512;

fn label(c: Option<Culture>) -> &'static str {
    c.map(Culture::label).unwrap_or("Settlement")
}

pub(super) fn inspect(s: &ApotheosisSession, x: u16, y: u16) -> String {
    let distance = |at: (u16, u16)| at.0.abs_diff(x).saturating_add(at.1.abs_diff(y));
    if let Some(lair) = s.kingdoms.lairs().iter().find(|l| distance((l.x, l.y)) <= 2) {
        if lair.kind == LairKind::ProwlerDen {
            let id = lair.guardian_id();
            if !lair.guardian_alive(&s.ecosystem) {
                return format!("Abandoned Dusk Prowler Den at {}, {}. Resident #{} is gone; it will not respawn.", lair.x,lair.y,id);
            }
            if !lair.active {
                return format!("Dormant Dusk Prowler Den at {}, {}. The original resident #{} is alive, but the shelter is unsafe.", lair.x,lair.y,id);
            }
            return format!("Dusk Prowler Den at {}, {}. Resident #{} is alive and can hunt existing wildlife nearby.", lair.x,lair.y,id);
        }
        return if lair.active {
            format!("Aether Wisp lair at {}, {}. Active: its aura drains nearby wild forage.", lair.x, lair.y)
        } else {
            format!("Dormant wisp lair at {}, {}. It is not draining forage.", lair.x, lair.y)
        };
    }
    let civ = s.kingdoms.civilization();
    let expedition = s.kingdoms.expedition_status(&s.world, x, y);
    let expedition = if expedition.is_empty() { expedition } else { format!("\n{}", expedition) };
    if let Some(town) = civ.polis.iter().filter(|t| distance(t.site) <= t.influence_radius.max(6))
        .min_by_key(|t| (distance(t.site), t.id))
    {
        let built = civ.buildings.iter().filter(|b| b.settlement_id == town.id && b.stage == S::Complete).count();
        let pending = civ.buildings.iter().filter(|b| b.settlement_id == town.id && matches!(b.stage, S::Foundation | S::Framing)).count();
        let citizen = civ.inhabitants.iter().filter(|c| c.settlement_id == town.id)
            .min_by_key(|c| (distance((c.x,c.y)),c.id));
        let worker = citizen.map_or_else(String::new, |c| format!(
            "\nNearest resident: {} ({:?}), hunger {}, health {}", c.name.as_str(), c.occupation, c.hunger, c.health));
        let caravans = civ.inhabitants.iter().filter(|c| c.settlement_id == town.id && c.health != 0)
            .filter(|c| matches!(c.goal, ActionGoal::TradeOutbound | ActionGoal::TradeReturn));
        let mut caravan_line = String::new();
        for carrier in caravans.take(2) {
            use std::fmt::Write as _;
            let returning = carrier.goal == ActionGoal::TradeReturn;
            let destination = if returning { Some(town) } else { carrier.target_settlement.and_then(|id| civ.polis.get(id)) };
            let cargo = carrier.carry.kind.map_or_else(
                || "empty".to_owned(), |kind| format!("{} {:?}", carrier.carry.amount, kind));
            use demiurge_core::civilization::oikonomia::TradeRouteStatus;
            let route = destination.map_or("destination unknown", |place| {
                match s.kingdoms.trade_route_status(&s.world, (carrier.x,carrier.y), place.site) {
                    TradeRouteStatus::Reachable => "route open",
                    TradeRouteStatus::NoLoadedRoute => "waiting: no route through active terrain",
                    TradeRouteStatus::SearchLimit => "waiting: route unconfirmed",
                }
            });
            let _ = write!(&mut caravan_line, "\n{} caravan: {} to {} ({})",
                if returning { "Returning" } else { "Outbound" }, cargo,
                destination.map_or("unknown destination", |place| place.name.as_str()), route);
        }
        let crops = civ.buildings.iter()
            .filter(|b| b.kind == B::Farm && b.settlement_id == town.id && b.stage.is_operational())
            .min_by_key(|b| (distance((b.x,b.y)), b.id))
            .map_or_else(String::new, |b| {
                let dry = s.world.sample_or_cached(b.x,b.y).is_some_and(|c|
                    !c.biome.is_water() && c.water <= u16::from(demiurge_core::WADE_MAX)
                    && c.fire == 0 && c.lava == 0);
                let state = if !dry { "unsafe ground; harvest blocked" }
                    else if b.crop_growth >= 2 { "ready for a farmer" }
                    else if s.season().season.farm_growth_interval().is_none() { "winter growth paused" }
                    else { "growing" };
                format!("\nFarm {},{}: crop {}/3, {}",b.x,b.y,b.crop_growth,state)
            });
        let retiring = civ.inhabitants.iter().filter(|c| c.settlement_id == town.id
            && c.health > 0 && c.goal == ActionGoal::Relocate).count();
        let receiving = civ.inhabitants.iter().filter(|c| c.settlement_id != town.id
            && c.health > 0 && c.goal == ActionGoal::Relocate && c.target_settlement == Some(town.id)).count();
        let migration = if retiring + receiving > 0 {
            let destination = civ.inhabitants.iter().filter(|c| c.settlement_id == town.id
                && c.health > 0 && c.goal == ActionGoal::Relocate)
                .filter_map(|c| c.target_settlement.and_then(|id| civ.polis.get(id)))
                .next().map_or_else(String::new, |dst| format!(" Next refuge: {}.", dst.name.as_str()));
            format!("\nRelocation plans: {} leaving, {} expected here.{}", retiring, receiving, destination)
        } else { String::new() };
        let mut relations = String::new();
        let mut neighbors: Vec<_> = civ.diplomacy.iter().filter_map(|pair| {
            pair.other(town.id).and_then(|id| civ.polis.get(id)).map(|other| (other, pair))
        }).collect();
        neighbors.sort_by_key(|(other, _)| (distance(other.site), other.id));
        for (other, pair) in neighbors.into_iter().take(3) {
            use demiurge_core::civilization::oikonomia::TradeRouteStatus;
            use std::fmt::Write as _;
            let state = std::str::from_utf8(pair.treaty.label()).unwrap_or("Unknown relation");
            let route = match s.kingdoms.trade_route_status(&s.world, town.site, other.site) {
                TradeRouteStatus::Reachable => "foot route open",
                TradeRouteStatus::NoLoadedRoute => "no route through active terrain",
                TradeRouteStatus::SearchLimit => "route unconfirmed",
            };
            let expiry = pair.treaty.until_tick();
            let _ = write!(&mut relations, "\n{}: {} | trust {:+} | border pressure {} | {}",
                other.name.as_str(), state, pair.trust, pair.border_pressure, route);
            if expiry > s.world.tick { let _ = write!(&mut relations, " | until tick {}", expiry); }
        }
        let mut latest = String::new();
        for event in civ.chronicle.recent_events().iter().rev()
            .filter(|e| e.primary_settlement == Some(town.id) || e.secondary_settlement == Some(town.id))
            .take(3)
        {
            use demiurge_core::civilization::memoria::EventKind as E;
            use std::fmt::Write as _;
            let event_name = match event.kind {
                E::Migration if event.secondary_settlement == Some(town.id) => "Resident arrived seeking refuge",
                E::Migration => "Resident left for refuge",
                E::TradeCompleted => "Shipment delivered",
                E::PeaceTreatySigned if demiurge_core::civilization::concordia::is_negotiated_accord(event) => "Border accord negotiated",
                E::PeaceTreatySigned => "Truce entered",
                E::SupplyShortage => "Supplies ran low",
                E::EconomicRecovery => "Supplies recovered",
                E::BuildingStarted => "Construction began",
                E::BuildingCompleted => "Building completed",
                E::BuildingDamaged => "Building damaged",
                E::Birth => "New resident born",
                E::Famine => "Famine reported",
                E::Disaster => "Disaster reported",
                _ => "Settlement update",
            };
            let _ = write!(&mut latest,"\nTick {}: {}",event.tick,event_name);
        }
        let hazard = if town.risk.site_flooded { "\nFlooded site: work and growth are at risk." }
            else if town.risk.site_burning || town.risk.site_lava || town.risk.adjacent_heat { "\nHeat hazard near the settlement." }
            else if town.risk.flood_cut_routes { "\nFloodwater is cutting local routes." } else { "" };
        return format!("{} | {} {:?}\nPopulation {}/{} | {:?}\nFood {} | Wood {} | Stone {}\nBuildings: {} complete, {} in progress{}{}{}{}{}{}{}{}",
            town.name.as_str(), label(s.kingdoms.culture(town.id)), town.tier,
            town.population_count, town.housing_capacity, town.status,
            town.inventory.get(ResourceKind::Food), town.inventory.get(ResourceKind::Wood),
            town.inventory.get(ResourceKind::Stone), built, pending, worker, hazard, latest, caravan_line, migration, relations, expedition, crops);
    }
    let wetlands = wetland_detail(s, x, y);
    if let Some(mut detail) = inspect_creature(s, (f32::from(x) + 0.5, f32::from(y) + 0.5), 0.7) {
        detail.push_str(&wetlands);
        return detail;
    }
    if let Some(c) = s.world.sample_or_cached(x, y) {
        format!("Tile {}, {} | {:?}\nWater {} | Wild forage {} | Magic {}{}{}\n\n{}", x, y, c.biome, c.water, c.forage, c.magic, wetlands, expedition, s.kingdoms.survey_site(&s.world,x,y))
    } else { "No tile at this point.".to_owned() }
}

fn wetland_detail(s: &ApotheosisSession, x: u16, y: u16) -> String {
    let world = &s.world;
    use demiurge_core::realm_habitat::{WetlandReport as R, inspect_wetland};
    match inspect_wetland(world, x, y) {
        R::Forage { stock } => {
            let season = s.season();
            let effective = world.sample_or_cached(x,y).map(|c|
                (i16::from(c.temperature) + season.season.temperature_shift()).clamp(0,255));
            let pace = match season.season.wetland_renewal_interval() {
                Some(8) => "renewing", Some(_) => "slower renewal", None => "winter renewal paused",
            };
            format!("\nWetland forage: {} available | {}{}",
                stock, pace, effective.map_or_else(String::new, |t| format!(" | habitat warmth index {t}")))
        },
        R::Isolated => "\nWetland: needs adjacent standing water.".to_owned(),
        R::PoorSubstrate => "\nWetland: needs moist, fertile ground.".to_owned(),
        R::TooShallowOrDeep if world.sample_or_cached(x,y).is_some_and(|cell|
            cell.water > 0 || cell.biome == BiomeKind::Marshland) => "\nWetland: water depth unsuitable.".to_owned(),
        _ => String::new(),
    }
}

pub(super) fn inspect_creature(s: &ApotheosisSession, point: (f32,f32), reach: f32) -> Option<String> {
    let dist = |c: &demiurge_core::biosphere::Creature| {
        (c.x - point.0).powi(2) + (c.y - point.1).powi(2)
    };
    let creature = s.ecosystem.creatures.iter().filter(|c| c.health > 0 && dist(c) <= reach * reach)
        .min_by(|a,b| dist(a).total_cmp(&dist(b)).then_with(|| a.id.cmp(&b.id)))?;
    let species = creature.species.descriptor();
    Some(format!("{} #{} | {:?}\n{}\nHealth {} | Energy {} | Age {} ticks\nCondition: {}",
        species.name, creature.id, species.trophic, species.summary,
        creature.health, creature.energy, creature.age,
        if creature.diseased { "ill" } else { "no disease observed" }))
}

fn atlas_actor(sprites: &mut Vec<Sprite>, x: f32, y: f32, size: f32, slot_x: u16, slot_y: u16, flip: bool, light: f32) {
    let left = f32::from(slot_x + 2) / 2048.0;
    let right = f32::from(slot_x + 62) / 2048.0;
    let (u0,u1) = if flip { (right,left) } else { (left,right) };
    let top = y - size * (52.0 / 60.0);
    sprites.push((y, [x - size * 0.5, top, x + size * 0.5, top + size,
        u0, f32::from(slot_y + 2) / 2048.0, u1, f32::from(slot_y + 62) / 2048.0,
        light, light, light, 1.0, light, light, light, 1.0], PAINTERLY_ATLAS_SELECTOR));
}

fn culture_house(culture: Option<Culture>) -> PainterlySprite {
    match culture {
        Some(Culture::Dwarf) => PainterlySprite::CobaltCottage,
        Some(Culture::Elf) => PainterlySprite::Farmstead,
        Some(Culture::Orc) => PainterlySprite::Gatehouse,
        Some(Culture::Goblin) => PainterlySprite::MarketSquare,
        Some(Culture::Demon) => PainterlySprite::AetherSanctum,
        _ => PainterlySprite::TerracottaCottage,
    }
}

pub(super) fn queue_kingdoms(
    s: &ApotheosisSession, view: [f32; 2], origin: [f32; 2], pitch: f32,
    light: f32, alpha: f32, sprites: &mut Vec<Sprite>,
) {
    if !s.painterly { return; }
    let base = sprites.len();
    let point = |tx: u16, ty: u16| -> Option<(f32, f32)> {
        let (x,y) = (origin[0] + (f32::from(tx) + 0.5) * pitch,
            origin[1] + (f32::from(ty) + 0.68) * pitch);
        let margin = (pitch * 3.0).max(22.0);
        (x >= -margin && y >= -margin && x < view[0] + margin && y < view[1] + margin).then_some((x,y))
    };
    let civ = s.kingdoms.civilization();
    for lair in s.kingdoms.lairs() {
        if sprites.len() - base >= QUOTA { return; }
        if let Some((x,y)) = point(lair.x,lair.y) {
            match lair.kind {
                LairKind::Wisp => atlas_actor(sprites,x,y,(pitch*2.1).clamp(13.0,320.0),1664,1920,false,
                    if lair.active {light.max(0.72)} else {light*0.6}),
                LairKind::ProwlerDen => queue_painterly(sprites, PainterlySprite::DuskProwlerDen,
                    x,y,(pitch*1.65).clamp(12.0,320.0),false,
                    if lair.active {light} else {light*0.65}),
            }
        }
    }
    if pitch < 7.0 {
        for t in civ.polis.iter() {
            if sprites.len() - base >= QUOTA { return; }
            if let Some((x,y)) = point(t.site.0,t.site.1) {
                let icon = culture_house(s.kingdoms.culture(t.id));
                queue_painterly(sprites,icon,x,y,11.0 + f32::from(t.population_count.min(20))*0.36,false,light.max(0.82));
            }
        }
        return;
    }
    // Draw inhabitants before construction décor enters the capped batch. A
    // second depth sort at the caller restores correct front-to-back order.
    for c in civ.inhabitants.iter().filter(|c| c.health != 0).take(256) {
        if sprites.len() - base >= QUOTA { return; }
        if let Some((x,y)) = point(c.x,c.y) {
            let culture = s.kingdoms.culture(c.settlement_id);
            let track = c.id.0 | CITIZEN_TRACK;
            let pose = s.morphos.sample(track, alpha, pitch);
            let changed = s.morphos.sample(track, 0.0, pitch)
                .is_some_and(|p| p.x != f32::from(c.x) || p.y != f32::from(c.y));
            let (x,y,frame) = if let Some(p) = pose {
                (x + (p.x - f32::from(c.x)) * pitch, y + (p.y - f32::from(c.y)) * pitch + p.bob_px,
                 if changed { 1 + u16::from(p.frame & 3) } else { 0 })
            } else { (x,y,0) };
            let (slot_x, slot_y) = match culture {
                Some(Culture::Dwarf) => (1344,1920),
                Some(Culture::Elf) => (1024,1984),
                Some(Culture::Orc) => (1344,1984),
                Some(Culture::Goblin) => (1728,1920),
                Some(Culture::Demon) => (1728,1984),
                _ => (1024,1920),
            };
            atlas_actor(sprites,x,y,(pitch*1.18).clamp(10.0,208.0),slot_x+64*frame,slot_y,c.facing_west,light);
            if c.goal == ActionGoal::Relocate && sprites.len() - base < QUOTA {
                // Small warm travel sash marks a real displaced inhabitant.
                // It is a label, not a synthetic cargo or a forecast path.
                let d = (pitch * 0.13).clamp(2.0,10.0);
                sprites.push((y + 0.01, [
                    x-d, y-pitch*0.57, x+d, y-pitch*0.57+d, 0.0,0.0,0.0,0.0,
                    0.91,0.76,0.42,0.88, 0.91,0.76,0.42,0.88,
                ],0));
            }
            if s.kingdoms.is_expedition_member(c.id) && sprites.len() - base < QUOTA {
                let d = (pitch * 0.13).clamp(2.0,10.0);
                sprites.push((y + 0.01, [
                    x - d, y - pitch * 0.57, x + d, y - pitch * 0.57 + d, 0.0,0.0,0.0,0.0,
                    0.49,0.84,0.77,0.92, 0.49,0.84,0.77,0.92,
                ],0));
            }
            // The traveling parcel appears only when the real carrier has
            // cargo, and follows the same interpolated position.
            if pitch >= 11.0 && !c.carry.is_empty()
                && matches!(c.goal, ActionGoal::TradeOutbound | ActionGoal::TradeReturn)
                && sprites.len() - base < QUOTA
            {
                let color = match c.carry.kind {
                    Some(ResourceKind::Food) => [0.88,0.67,0.25,1.0],
                    Some(ResourceKind::Stone | ResourceKind::Ore) => [0.63,0.76,0.82,1.0],
                    _ => [0.61,0.42,0.26,1.0],
                };
                let d = (pitch * 0.18).clamp(2.5,14.0);
                let bx = x + (if c.facing_west { 0.27 } else { -0.27 }) * pitch;
                let by = y - 0.26 * pitch;
                sprites.push((y + 0.01, [
                    bx-d, by-d, bx+d, by+d, 0.0,0.0,0.0,0.0,
                    color[0]*light,color[1]*light,color[2]*light,1.0,
                    color[0]*light,color[1]*light,color[2]*light,1.0,
                ],0));
            }
        }
    }
    for b in civ.buildings.iter() {
        if sprites.len() - base >= QUOTA { return; }
        if let Some((x,y)) = point(b.x,b.y) {
            let house = culture_house(s.kingdoms.culture(b.settlement_id));
            let sprite = if b.stage == S::Abandoned { PainterlySprite::MarbleRuins } else { match b.kind {
                B::Campfire => PainterlySprite::MarbleObelisk,
                B::Farm => PainterlySprite::Farmstead,
                B::Bridge => PainterlySprite::StoneBridge,
                B::Dock => PainterlySprite::HarborPier,
                B::Workshop => PainterlySprite::Blacksmith,
                B::Market => PainterlySprite::MarketSquare,
                B::GuardTower => PainterlySprite::Watchtower,
                B::Fortress | B::CivicHall => PainterlySprite::WalledCitadel,
                B::Road | B::DefensiveWall => continue,
                _ => house,
            }};
            let scale = match b.stage { S::Foundation => 0.48, S::Framing => 0.72, _ => 1.0 };
            let kind_scale = match b.kind {
                B::Campfire => 0.45, B::Tent => 0.95, B::Farm => 1.35,
                B::Fortress | B::CivicHall => 2.25, _ => 1.7,
            };
            queue_painterly(sprites,sprite,x,y,pitch*scale*kind_scale,false,light);
        }
    }
}

/// Color the actual settlement boundary, not a radius approximation or a
/// separate map. A marker remains readable at whole-world zoom instead.
pub(super) fn emit_borders(
    s: &ApotheosisSession, view: [f32; 2], origin: [f32; 2], pitch: f32,
    floats: &mut Vec<f32>, flags: &mut Vec<i32>,
) {
    if pitch < 4.0 || pitch > 95.0 { return; }
    let civ = s.kingdoms.civilization();
    let start = flags.len();
    let thickness = (pitch * 0.08).clamp(1.5, 3.0);
    for (&(tx,ty), claim) in civ.territory.iter() {
        let (x,y)=(origin[0]+f32::from(tx)*pitch,origin[1]+f32::from(ty)*pitch);
        if x + pitch < 0.0 || y + pitch < 0.0 || x > view[0] || y > view[1] { continue; }
        let color = match s.kingdoms.culture(claim.owner) {
            Some(Culture::Dwarf) => [0.40,0.70,0.97,0.59],
            Some(Culture::Elf) => [0.43,0.90,0.52,0.59],
            Some(Culture::Orc) => [0.91,0.39,0.33,0.59],
            Some(Culture::Goblin) => [0.82,0.90,0.35,0.59],
            Some(Culture::Demon) => [0.93,0.46,0.92,0.59],
            _ => [0.98,0.73,0.36,0.59],
        };
        for (dx,dy,rect) in [
            (-1,0,[x,y,x+thickness,y+pitch]),(1,0,[x+pitch-thickness,y,x+pitch,y+pitch]),
            (0,-1,[x,y,x+pitch,y+thickness]),(0,1,[x,y+pitch-thickness,x+pitch,y+pitch]),
        ] {
            if flags.len() - start >= 256 { return; }
            if tx.checked_add_signed(dx).zip(ty.checked_add_signed(dy))
                .and_then(|(nx,ny)| civ.territory.owner_at(nx,ny)) == Some(claim.owner) { continue; }
            floats.extend_from_slice(&rect);
            floats.extend_from_slice(&[0.0,0.0,0.0,0.0]);
            floats.extend_from_slice(&color);
            floats.extend_from_slice(&color);
            flags.push(0);
        }
    }
}
