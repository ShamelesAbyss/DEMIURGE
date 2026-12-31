//! Authored Flood Refuge practice realm. Only geography, working positions,
//! food stocks, housing, and a friendly treaty are preset. Real world ticks
//! own every departure and arrival; migrants are never recreated at the receiver.
use super::{Culture, LivingKingdoms, OmnisphereWorld};
use crate::{
    civilization::{architekton::{BuildingKind, BuildingRecord}, concordia::TreatyKind, hominis::Occupation, polis::ResourceKind},
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::region_cache::RegionCell,
};

pub const SEED: u64 = 4507;
pub const SOURCE: (u16, u16) = (112, 112);
pub const PRESSURE: (u16, u16) = SOURCE;
pub const RECEIVER: (u16, u16) = (120, 112);
pub const SHELTER: (u16, u16) = (121, 112);
pub const OUTSIDE_HOME: (u16, u16) = (113, 112);

/// Return a fresh, owned scenario. No active world or save is accepted.
pub fn build() -> Result<(OmnisphereWorld, LivingKingdoms), &'static str> {
    let mut world = OmnisphereWorld::new(WorldGenSettings {
        name: "Flood Refuge".to_owned(), seed: SEED, size: WorldSizePreset::Tiny,
        starting_wildlife: 0, starting_civ_density: 0, ..WorldGenSettings::default()
    }, 48);
    // Keep the authored path in a single resident area, with no extra water
    // hazards in its walkable cells when the player floods only the low camp.
    for y in 100u16..=124 {
        for x in 100u16..=132 {
            let dry = y == SOURCE.1 && (SOURCE.0 - 1..=SHELTER.0 + 2).contains(&x);
            *world.cell_mut(x, y).ok_or("Refuge terrain outside realm")? = RegionCell {
                biome: if dry { BiomeKind::Beach } else { BiomeKind::Shallows },
                elevation: if (x, y) == PRESSURE { 106 } else if dry { 148 } else { 91 },
                water: if dry { 0 } else { 250 },
                timber: 0, forage: 0, modified: true,
                ..RegionCell::default()
            };
        }
    }
    let mut kingdoms = LivingKingdoms::new(SEED);
    let source = kingdoms.found(&mut world, Culture::Human, SOURCE.0, SOURCE.1)
        .map_err(|_| "Low camp could not be founded")?;
    let receiver = kingdoms.found(&mut world, Culture::Human, RECEIVER.0, RECEIVER.1)
        .map_err(|_| "High camp could not be founded")?;
    let civ = &mut kingdoms.civilization;
    civ.diplomacy.ensure(source, receiver).treaty = TreatyKind::MutualAssistance;
    let low = civ.polis.get_mut(source).ok_or("Low camp not registered")?;
    low.inventory.set(ResourceKind::Food, 0);
    let high = civ.polis.get_mut(receiver).ok_or("High camp not registered")?;
    high.inventory.set(ResourceKind::Food, 32);
    // Use the authored dry shelter tile, not the default neighboring campfire.
    for b in civ.buildings.iter_mut().filter(|b| b.settlement_id == receiver && b.kind == BuildingKind::Campfire) {
        (b.x, b.y) = (RECEIVER.0 - 1, RECEIVER.1);
    }
    let house = civ.allocate_building_id();
    civ.buildings.push(BuildingRecord::new_complete(
        house, receiver, BuildingKind::StoneHouse, SHELTER.0, SHELTER.1,
    ));
    civ.polis.get_mut(receiver).ok_or("High camp not registered")?.housing_capacity += BuildingKind::StoneHouse.housing_bonus();

    // A forager is already outside their home when the lesson begins. The
    // simulation requires a real dry route from the individual's feet.
    let worker = civ.inhabitants.iter_mut().find(|person| {
        person.settlement_id == source && person.occupation == Occupation::Forager
    }).ok_or("Refuge forager missing")?;
    (worker.x, worker.y) = OUTSIDE_HOME;
    kingdoms.refresh_territory(&world);
    Ok((world, kingdoms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biosphere::BiosphereEcosystem,
        civilization::{hominis::ActionGoal, memoria::EventKind},
        divinity::{BrushSize, PowerId, PowerIntensity, cast_power},
    };

    #[test]
    fn flood_then_step_preserves_the_refugee_through_midwalk_reopen() {
        let (mut world, mut kingdoms) = build().unwrap();
        let mut wildlife = BiosphereEcosystem::new(SEED, world.side(), 32);
        let source = kingdoms.civilization().polis.iter().find(|s| s.site == SOURCE).unwrap().id;
        let receiver = kingdoms.civilization().polis.iter().find(|s| s.site == RECEIVER).unwrap().id;
        let worker = kingdoms.civilization().inhabitants.iter()
            .find(|p| p.settlement_id == source && p.occupation == Occupation::Forager).unwrap();
        let id = worker.id;
        let initial_ids: Vec<_> = kingdoms.civilization().inhabitants.iter().map(|p| p.id).collect();
        let person = |k: &LivingKingdoms| {
            let p = k.civilization().inhabitants.iter().find(|p| p.id == id).unwrap();
            (p.settlement_id, (p.x, p.y), p.goal, p.home)
        };
        let step = |w: &mut OmnisphereWorld, k: &mut LivingKingdoms, e: &BiosphereEcosystem| {
            k.refresh_residency(w);
            w.step_tick(None);
            k.step(w, e);
        };

        let (mut control_world, mut control) = build().unwrap();
        step(&mut control_world, &mut control, &wildlife);
        assert_ne!(person(&control).2, ActionGoal::Relocate, "empty stocks alone have not been prolonged");

        assert_eq!(cast_power(
            PowerId::Flood, &mut world, &mut wildlife, PRESSURE.0, PRESSURE.1,
            BrushSize::Single, PowerIntensity::Standard,
        ).tiles_changed, 1);
        step(&mut world, &mut kingdoms, &wildlife);
        assert_eq!(person(&kingdoms).0, source, "departure is not arrival");
        assert_eq!(person(&kingdoms).1, (OUTSIDE_HOME.0 + 1, OUTSIDE_HOME.1));
        assert_eq!(person(&kingdoms).2, ActionGoal::Relocate);

        let dme5 = world.export_dme5(kingdoms.encode_checkpoint(), Vec::new()).unwrap();
        let (mut reopened_world, record, _) = OmnisphereWorld::import_dme5(&dme5, 48).unwrap();
        let mut reopened = LivingKingdoms::decode_checkpoint(&record, SEED, reopened_world.side()).unwrap();
        assert_eq!(person(&kingdoms), person(&reopened));
        for _ in 0..12 {
            step(&mut world, &mut kingdoms, &wildlife);
            step(&mut reopened_world, &mut reopened, &wildlife);
            assert_eq!(kingdoms.encode_checkpoint(), reopened.encode_checkpoint());
            if person(&kingdoms).0 == receiver { break; }
        }
        let arrived = person(&kingdoms);
        assert_eq!(arrived.0, receiver);
        assert_eq!(arrived.1, SHELTER);
        assert!(kingdoms.civilization().buildings.iter().any(|b| Some(b.id) == arrived.3
            && b.kind == BuildingKind::StoneHouse));
        let civ = kingdoms.civilization();
        assert!(initial_ids.iter().all(|id| civ.inhabitants.iter().any(|p| p.id == *id)));
        // Native births can coexist with the move. Every additional resident
        // must have its own Birth event, rather than being a migration copy.
        for born in civ.inhabitants.iter().filter(|p| !initial_ids.contains(&p.id)) {
            assert!(civ.chronicle.recent_events().iter().any(|event|
                event.kind == EventKind::Birth && event.inhabitant == Some(born.id)));
        }
        let migrations = kingdoms.civilization().chronicle.recent_events().iter()
            .filter(|event| event.kind == EventKind::Migration && event.inhabitant == Some(id)).count();
        assert_eq!(migrations, 1);
    }
}
