//! Read-only compact timeline for Android. Rows describe existing MEMORIA
//! receipts; they never derive new history from today's population or position.
use super::ApotheosisSession;
use demiurge_core::civilization::{
    concordia::is_negotiated_accord,
    ids::SettlementId,
    imperium::PolityRank,
    memoria::{EventKind as E, HistoricalEvent, MemoriaChronicle},
};
use std::{collections::BTreeMap, fmt::Write};

const MAX_RECEIPTS: usize = 24;
const MAX_BYTES: usize = 6_144;
const FOCUS_PITCH: f32 = 44.0;

fn receipts(history: &MemoriaChronicle, tick: u64) -> Vec<HistoricalEvent> {
    let mut ids = BTreeMap::new();
    // Epoch receipts are also in the rolling history while recent. Consume
    // each real ID once, with the current rolling receipt taking priority.
    for event in history.epoch_events().iter().chain(history.recent_events()) {
        if event.id.0 != 0 && event.tick <= tick {
            ids.insert(event.id.0, *event);
        }
    }
    ids.into_values().rev().take(MAX_RECEIPTS).collect()
}

fn title(event: &HistoricalEvent) -> &'static str {
    match event.kind {
        E::SettlementFounded => "Settlement founded",
        E::SettlementReoccupied => "Settlement reoccupied",
        E::SettlementAbandoned => "Settlement abandoned",
        E::LegacyMigrated => "Legacy settlement imported",
        E::PopulationMilestone => "Population milestone",
        E::Birth => "Resident born",
        E::Death => "Resident died",
        E::BuildingStarted => "Construction began",
        E::BuildingCompleted => "Building completed",
        E::BuildingDamaged => "Building damaged",
        E::BuildingAbandoned => "Building abandoned",
        E::Famine => "Famine reported",
        E::Prosperity => "Prosperity reported",
        E::SupplyShortage => "Supplies ran low",
        E::ResourceDepletion => "Resource depleted",
        E::Disaster => "Disaster reported",
        E::EconomicRecovery => "Supplies recovered",
        E::TradeAgreementSigned => "Trade pact signed",
        E::TradeCompleted => "Shipment delivered",
        E::MutualAidDelivered => "Relief delivered",
        E::AllianceFormed => "Alliance or aid pact recorded",
        E::RivalryStarted => "Rivalry began",
        E::TerritorialDispute => "Border dispute",
        E::ConflictStarted => "Conflict began",
        E::ConflictEnded => "Conflict ended",
        E::PeaceTreatySigned if is_negotiated_accord(event) => "Border accord negotiated",
        E::PeaceTreatySigned => "Peace treaty signed",
        E::Migration => "Resident found refuge",
        E::PolityRankChanged => "Political rank changed",
        E::PolityFormed => "New polity formed",
        E::LeadershipChanged => "Leadership changed",
    }
}

fn settlement_label(s: &ApotheosisSession, town: SettlementId) -> String {
    if let Some(record) = s.kingdoms.civilization().polis.get(town) {
        // Names are FixedName ASCII; also sanitize within this explicit wire
        // boundary so a future naming format cannot forge tabs, lines, or IDs.
        let mut name: String = record.name.as_str().chars().take(48)
            .map(|ch| if ch.is_ascii_graphic() || ch == ' ' { ch } else { '?' })
            .collect();
        if record.is_abandoned() { name.push_str(" (ruins)"); }
        name
    } else {
        format!("Unknown settlement {}", town.0)
    }
}

fn anchor(s: &ApotheosisSession, event: &HistoricalEvent) -> Option<(u16,u16)> {
    let ordered = if matches!(event.kind, E::Migration | E::TradeCompleted | E::MutualAidDelivered) {
        [event.secondary_settlement, event.primary_settlement]
    } else {
        [event.primary_settlement, event.secondary_settlement]
    };
    ordered.into_iter().flatten()
        .filter_map(|id| s.kingdoms.civilization().polis.get(id).map(|place| place.site))
        .find(|&(x,y)| s.world.in_bounds(x,y))
}

fn row(s: &ApotheosisSession, event: &HistoricalEvent) -> String {
    let mut label = format!("{}\t{}\tTick {}: {}", event.id.0, u8::from(anchor(s,event).is_some()), event.tick, title(event));
    if let Some(primary) = event.primary_settlement {
        let _ = write!(&mut label, " - {}", settlement_label(s,primary));
    }
    if let Some(secondary) = event.secondary_settlement.filter(|&id| Some(id) != event.primary_settlement) {
        let _ = write!(&mut label, "{}{}", if event.primary_settlement.is_some() { " / " } else { " - " }, settlement_label(s,secondary));
    }
    match event.kind {
        E::TradeCompleted | E::MutualAidDelivered => { let _ = write!(label," ({} units)",event.value); }
        E::PopulationMilestone => { let _ = write!(label," ({} residents)",event.value); }
        E::PolityRankChanged => {
            if let Some(rank) = u8::try_from(event.value).ok().and_then(PolityRank::from_u8) {
                let _ = write!(label," ({} polity rank)", std::str::from_utf8(rank.label()).unwrap_or("new"));
            }
        }
        _ => {}
    }
    label
}

/// ASCII rows: unsigned decimal ID TAB 0|1 TAB label, with no trailing newline.
pub(super) fn snapshot(s: &ApotheosisSession) -> String {
    let mut out = String::new();
    for event in receipts(&s.kingdoms.civilization().chronicle,s.world.tick) {
        let line = row(s,&event);
        if out.len() + usize::from(!out.is_empty()) + line.len() > MAX_BYTES { break; }
        if !out.is_empty() { out.push('\n'); }
        out.push_str(&line);
    }
    out
}

/// Re-resolve the selected receipt among current rows. A stale or unlocatable
/// receipt has no side effects, and an accepted jump modifies only the camera.
pub(super) fn focus(s: &mut ApotheosisSession, id: u64) -> bool {
    let Some(event) = receipts(&s.kingdoms.civilization().chronicle,s.world.tick).into_iter()
        .find(|receipt| receipt.id.0 == id)
    else { return false; };
    let Some((x,y)) = anchor(s,&event) else { return false; };
    // Do not call set_camera: it streams mutable LRU/simulation residency.
    s.camera_x = f32::from(x) + 0.5;
    s.camera_y = f32::from(y) + 0.5;
    s.tile_pitch = FOCUS_PITCH;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::{
        civilization::ids::ChronicleEventId,
        living_kingdoms::river_scenario,
        omnisphere::persistence::{decode_dme5_bundle, encode_dme5_bundle},
    };

    #[test]
    fn receipts_are_bounded_unique_newest_first_even_when_epochs_overlap() {
        let mut history = MemoriaChronicle::new();
        for tick in 0..520 {
            history.record(tick, if tick % 3 == 0 { E::SettlementFounded } else { E::Birth }, None,None,None,0);
        }
        let visible = receipts(&history,519);
        assert_eq!(visible.len(),MAX_RECEIPTS);
        assert_eq!(visible[0].id.0,520);
        assert_eq!(visible[23].id.0,497);
        assert!(visible.windows(2).all(|e| e[0].id.0 > e[1].id.0));
        assert!(receipts(&history,5).iter().all(|e| e.tick <= 5));
    }

    #[test]
    fn camera_focus_preserves_real_realm_history_and_only_changes_camera_words() {
        let (world,kingdoms) = river_scenario::build().unwrap();
        let mut s = ApotheosisSession::new(world.settings.clone()).unwrap();
        s.world = world;
        s.kingdoms = kingdoms;
        let before = s.snapshot().unwrap();
        let text = snapshot(&s);
        assert_eq!(before,s.snapshot().unwrap());
        assert!(text.is_ascii() && text.len() <= MAX_BYTES && !text.ends_with('\n'));
        assert_eq!(text.lines().count(),3);
        assert!(text.lines().all(|line| line.split('\t').count() == 3));
        let bad = HistoricalEvent { id: ChronicleEventId(99), tick: 0, kind: E::Migration,
            primary_settlement: Some(SettlementId(u32::MAX)), secondary_settlement: None,
            inhabitant: None, value: 1 };
        assert_eq!(anchor(&s,&bad),None);
        assert!(!focus(&mut s,99));
        assert_eq!(before,s.snapshot().unwrap());
        let reopened = ApotheosisSession::restore(&before,false).unwrap();
        assert_eq!(text,snapshot(&reopened));

        let event = receipts(&s.kingdoms.civilization().chronicle,s.world.tick)[0];
        let (x,y) = anchor(&s,&event).unwrap();
        assert!(focus(&mut s,event.id.0));
        assert_eq!((s.camera_x,s.camera_y,s.tile_pitch),(f32::from(x)+0.5,f32::from(y)+0.5,FOCUS_PITCH));
        assert_eq!(text,snapshot(&s));
        let a = decode_dme5_bundle(&before).unwrap();
        let mut b = decode_dme5_bundle(&s.snapshot().unwrap()).unwrap();
        // APH1 magic then x, y and pitch, all other runtime bytes (resident
        // order, clock and ecology included) must compare exactly.
        b.neural_brain_blob[4..16].copy_from_slice(&a.neural_brain_blob[4..16]);
        assert_eq!(before,encode_dme5_bundle(&b).unwrap());
    }
}
