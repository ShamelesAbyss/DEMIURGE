//! Authored River Crossing QA sandbox. Uses the live realm and caravan rules;
//! only geography, founder jobs, provisions, and treaties are scenario presets.
use super::{Culture, LivingKingdoms, OmnisphereWorld};
use crate::{
    civilization::{concordia::TreatyKind, hominis::Occupation},
    cosmogenesis::{BiomeKind, WorldGenSettings, WorldSizePreset},
    omnisphere::region_cache::RegionCell,
};

pub const SEED: u64 = 4507;
pub const HOME: (u16, u16) = (112, 112);
pub const MARKET: (u16, u16) = (120, 112);
pub const ALTERNATE: (u16, u16) = (112, 120);
pub const CROSSING: (u16, u16) = (116, 112);
pub const SWITCHBACK: (u16, u16) = (112, 116);

/// Makes a fresh realm by value; callers never pass an active world or existing save.
/// The two narrow causeways are surrounded by water throughout the settlements'
/// live walking footprints. The player controls flooding and draining thereafter.
pub fn build() -> Result<(OmnisphereWorld, LivingKingdoms), &'static str> {
    let mut world = OmnisphereWorld::new(
        WorldGenSettings {
            name: "River Crossing QA".to_owned(),
            seed: SEED,
            size: WorldSizePreset::Tiny,
            starting_wildlife: 0,
            starting_civ_density: 0,
            ..WorldGenSettings::default()
        },
        48,
    );

    for y in 100u16..=132 {
        for x in 100u16..=132 {
            let at = (x, y);
            let nearby = |center: (u16, u16)| {
                x.abs_diff(center.0) <= 1 && y.abs_diff(center.1) <= 1
            };
            let home_isle = nearby(HOME);
            let trade_isle = nearby(MARKET);
            let alt_isle = nearby(ALTERNATE);
            let causeway = (y == HOME.1 && (HOME.0..=MARKET.0).contains(&x))
                || (x == HOME.0 && (HOME.1..=ALTERNATE.1).contains(&y));
            let dry = home_isle || trade_isle || alt_isle || causeway;
            *world.cell_mut(x, y).ok_or("Scenario terrain out of bounds")? = RegionCell {
                biome: if dry { BiomeKind::Beach } else { BiomeKind::Shallows },
                elevation: if dry { 150 } else { 96 },
                moisture: if dry { 120 } else { 220 },
                water: if dry { 0 } else { 250 },
                timber: if home_isle && at != HOME { 42 } else { 0 },
                forage: if home_isle || trade_isle || alt_isle { 16 } else { 0 },
                modified: true,
                ..RegionCell::default()
            };
        }
    }
    let mut kingdoms = LivingKingdoms::new(SEED);
    let home = kingdoms.found(&mut world, Culture::Human, HOME.0, HOME.1)
        .map_err(|_| "Human founders could not establish River Crossing")?;
    let market = kingdoms.found(&mut world, Culture::Dwarf, MARKET.0, MARKET.1)
        .map_err(|_| "Dwarf founders could not establish the east market")?;
    let alternate = kingdoms.found(&mut world, Culture::Elf, ALTERNATE.0, ALTERNATE.1)
        .map_err(|_| "Elf founders could not establish the south market")?;
    let civ = &mut kingdoms.civilization;
    // Preset occupations prevent unrelated resource gathering from obscuring the
    // short custody experiment. Only the real Trader can load a trip.
    for resident in &mut civ.inhabitants {
        resident.occupation = Occupation::Healer;
    }
    let trader = civ.inhabitants.iter_mut().find(|r| r.settlement_id == home)
        .ok_or("No trader could be assigned")?;
    trader.occupation = Occupation::Trader;
    for id in [market, alternate] {
        civ.diplomacy.ensure(home, id).treaty = TreatyKind::TradeAgreement;
        civ.polis.get_mut(id).ok_or("Missing market")?.inventory.stone = 6;
    }
    civ.polis.get_mut(home).ok_or("Missing timber store")?.inventory.wood = 24;
    kingdoms.refresh_territory(&world);
    Ok((world, kingdoms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biosphere::BiosphereEcosystem,
        civilization::{hominis::ActionGoal, oikonomia::TradeRouteStatus, polis::ResourceKind},
        divinity::{BrushSize, PowerId, PowerIntensity, cast_power},
    };

    #[test]
    fn real_realm_god_powers_hold_cargo_and_open_the_original_route() {
        let (mut world, mut kingdoms) = build().unwrap();
        let mut wildlife = BiosphereEcosystem::new(SEED, world.side(), 16);
        let home = kingdoms.civilization.polis.iter().find(|town| town.site == HOME).unwrap().id;
        let market = kingdoms.civilization.polis.iter().find(|town| town.site == MARKET).unwrap().id;
        let trader = |k: &LivingKingdoms| {
            let t = k.civilization.inhabitants.iter().find(|r| r.occupation == Occupation::Trader).unwrap();
            (t.goal, t.target_settlement, t.carry.amount, (t.x, t.y))
        };
        let step = |w: &mut OmnisphereWorld, k: &mut LivingKingdoms, e: &BiosphereEcosystem| {
            k.refresh_residency(w);
            w.step_tick(None);
            k.step(w, e);
        };
        let cast = |power, w: &mut OmnisphereWorld, e: &mut BiosphereEcosystem, (x, y)| {
            assert_eq!(cast_power(power, w, e, x, y, BrushSize::Single, PowerIntensity::Standard).tiles_changed, 1);
        };

        assert_eq!(kingdoms.trade_route_status(&world, HOME, MARKET), TradeRouteStatus::Reachable);
        step(&mut world, &mut kingdoms, &wildlife);
        let loaded = trader(&kingdoms);
        assert_eq!(loaded, (ActionGoal::TradeOutbound, Some(market), 4, HOME));
        cast(PowerId::Flood, &mut world, &mut wildlife, CROSSING);
        assert_ne!(kingdoms.trade_route_status(&world, HOME, MARKET), TradeRouteStatus::Reachable);
        assert_eq!(kingdoms.trade_route_status(&world, HOME, ALTERNATE), TradeRouteStatus::Reachable);
        step(&mut world, &mut kingdoms, &wildlife);
        assert_eq!(trader(&kingdoms), loaded);
        assert_eq!(kingdoms.civilization.polis.get(home).unwrap().inventory.wood, 20);

        let bytes = kingdoms.encode_checkpoint();
        let dme5 = world.export_dme5(bytes, Vec::new()).unwrap();
        let (mut reopened_world, restored_kingdoms, _) = OmnisphereWorld::import_dme5(&dme5, 48).unwrap();
        let mut restored = LivingKingdoms::decode_checkpoint(
            &restored_kingdoms, SEED, reopened_world.side(),
        ).unwrap();
        let mut reopened_wildlife = BiosphereEcosystem::new(SEED, reopened_world.side(), 16);
        assert_eq!(trader(&restored), loaded);
        step(&mut reopened_world, &mut restored, &reopened_wildlife);
        step(&mut world, &mut kingdoms, &wildlife);
        assert_eq!(trader(&restored), loaded);
        assert_eq!(kingdoms.encode_checkpoint(), restored.encode_checkpoint());

        for _ in 0..4 {
            cast(PowerId::Drought, &mut world, &mut wildlife, CROSSING);
            cast(PowerId::Drought, &mut reopened_world, &mut reopened_wildlife, CROSSING);
        }
        assert_eq!(kingdoms.trade_route_status(&world, HOME, MARKET), TradeRouteStatus::Reachable);
        for _ in 0..24 {
            step(&mut world, &mut kingdoms, &wildlife);
            step(&mut reopened_world, &mut restored, &reopened_wildlife);
            assert_eq!(kingdoms.encode_checkpoint(), restored.encode_checkpoint());
            if kingdoms.civilization.polis.get(home).unwrap().stats.trade_in == 3 {
                break;
            }
        }
        let civ = kingdoms.civilization();
        let from = civ.polis.get(home).unwrap();
        let to = civ.polis.get(market).unwrap();
        assert_eq!((to.stats.trade_in, to.inventory.get(ResourceKind::Wood)), (4, 4));
        assert_eq!((from.stats.trade_in, from.inventory.get(ResourceKind::Stone)), (3, 3));
        assert_eq!(from.inventory.get(ResourceKind::Wood) + to.inventory.get(ResourceKind::Wood), 24);
        assert!(civ.validate());
    }
}
