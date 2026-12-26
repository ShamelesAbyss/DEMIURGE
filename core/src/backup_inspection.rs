//! Strict metadata-only inspection of exported world bytes.
use crate::{
    biome_field::MAX_COORD,
    settlement_snapshot::{self, RestoredWorld},
};

/// Validate the complete checkpoint before deriving user-visible facts.
///
/// Output is ASCII only and never includes a source path or filename. Chosen
/// to allow copying through C/JNI without encoding or ownership ambiguities.
pub fn describe(bytes: &[u8]) -> Result<String, &'static str> {
    let format = match bytes.get(..4) {
        Some(b"DME1") => "DME1",
        Some(b"DME2") => "DME2",
        Some(b"DME3") => "DME3",
        _ => return Err("expected a raw DME1, DME2 or DME3 world export"),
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

