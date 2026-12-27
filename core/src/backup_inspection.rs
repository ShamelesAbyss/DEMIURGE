//! Strict metadata-only inspection of exported world bytes.
use crate::{
    biome_field::MAX_COORD,
    civilization_snapshot,
    settlement_snapshot::{self, RestoredWorld},
};

/// Validate the complete checkpoint before deriving user-visible facts.
///
/// Output is ASCII only and never includes a source path or filename. Chosen
/// to allow copying through C/JNI without encoding or ownership ambiguities.
pub fn describe(bytes: &[u8]) -> Result<String, &'static str> {
    if bytes.starts_with(b"DME4") {
        let world = civilization_snapshot::restore_any(bytes)
            .map_err(|_| "world export failed the engine's save validation")?;
        let side = u32::from(MAX_COORD) + 1;
        let mut summary = format!(
            "Format: DME4\nSeed: {}\nWorld: {side} x {side} tiles\n",
            world.terrain.seed()
        );
        match &world.experiment {
            Some((region, _)) => summary.push_str(&format!("Lab tick: {}\n", region.tick_count())),
            None => summary.push_str("Lab: absent\n"),
        }
        if let Some(civ) = &world.civilization {
            let pop: usize = civ.inhabitants.len();
            let settlements = civ.polis.len();
            let buildings = civ.buildings.len();
            let events = civ.chronicle.total_len();
            let food: u32 = civ.polis.iter().map(|s| s.inventory.food).sum();
            let wood: u32 = civ.polis.iter().map(|s| s.inventory.wood).sum();
            let stone: u32 = civ.polis.iter().map(|s| s.inventory.stone).sum();
            summary.push_str(&format!(
                "Civilizations: {settlements} settlements, {pop} people, {buildings} buildings\n"
            ));
            summary.push_str(&format!(
                "Stores: {food} food, {wood} wood, {stone} stone | History: {events} events\n"
            ));
        } else {
            summary.push_str("Civilizations: absent\n");
        }
        return Ok(summary);
    }

    let format = match bytes.get(..4) {
        Some(b"DME1") => "DME1",
        Some(b"DME2") => "DME2",
        Some(b"DME3") => "DME3",
        _ => return Err("expected a raw DME1, DME2, DME3 or DME4 world export"),
    };
    let RestoredWorld { lab, camp } = settlement_snapshot::restore(bytes)
        .map_err(|_| "world export failed the engine's save validation")?;
    let side = u32::from(MAX_COORD) + 1;
    let mut summary = format!("Format: {format}\nSeed: {}\nWorld: {side} x {side} tiles\n",
        lab.terrain.seed());
    match lab.experiment {
        Some((region, _)) => summary.push_str(&format!("Lab tick: {}\n", region.tick_count())),
        None => summary.push_str("Lab: absent\n"),
    }
    match camp {
        Some(camp) => {
            let ledger = camp.ledger();
            summary.push_str(&format!("Camp: {} people, {} shelters, {} food, {} wood\n",
                camp.population(), camp.houses(), ledger.food.stored, ledger.wood.stored));
        }
        None => summary.push_str("Camp: absent\n"),
    }
    Ok(summary)
}

