//! Bounded, opt-in admission only: the existing expedition handles all work,
//! payment, residents, settlement creation, and return custody.
use super::*;
use crate::civilization::polis::SettlementStatus;

const PERIOD: u64 = 128;
const MIN_POPULATION: u16 = 8;
const MIN_PROSPERITY: u16 = 16;
const CANDIDATES: [(i16, i16); 8] = [
    (6, 0), (0, 6), (-6, 0), (0, -6), (4, 4), (-4, 4), (-4, -4), (4, -4),
];

impl LivingKingdoms {
    pub fn autonomous_outposts(&self) -> bool {
        self.autonomous_outposts
    }

    /// This gates new launches only. Existing expeditions retain their custody.
    pub fn set_autonomous_outposts(&mut self, enabled: bool) {
        self.autonomous_outposts = enabled;
    }

    // Called once after actual civilization tick advancement.
    pub(super) fn try_autonomous_outpost(&mut self, world: &OmnisphereWorld) {
        if !self.autonomous_outposts || self.expedition.is_some()
            || world.tick == 0 || !world.tick.is_multiple_of(PERIOD)
            || self.cultures.len() >= MAX_SETTLEMENTS
        {
            return;
        }

        let eligible = || self.civilization.polis.iter().filter(|town| {
            town.status == SettlementStatus::Active
                && matches!(self.culture(town.id), Some(Culture::Human | Culture::Dwarf))
                && town.population_count >= MIN_POPULATION
                && town.prosperity_ticks >= MIN_PROSPERITY
                && town.famine_ticks == 0 && town.polity_id.is_some()
                && expedition::affordable(town)
        });
        let count = eligible().count();
        if count == 0 { return; }
        // Registry iteration is ID ordered. Rotate eligible sponsors once per
        // cadence rather than giving the earliest founder permanent priority.
        let slot = ((world.tick / PERIOD - 1) % count as u64) as usize;
        let Some((sponsor, (x, y))) = eligible().nth(slot).map(|s| (s.id, s.site)) else { return; };
        let mut surveyed = BTreeSet::new();
        insert_regions(&mut surveyed, (x, y), RADIUS, world.side());

        for (dx, dy) in CANDIDATES {
            let (Some(tx), Some(ty)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else { continue; };
            let _ = self.launch_expedition_scoped(world, (tx, ty), Some((sponsor, &surveyed)));
            if self.expedition.is_some() { return; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilization::polis::ResourceKind,
        cosmogenesis::{WorldGenSettings, WorldSizePreset},
        divinity::{BrushSize, PowerId, PowerIntensity, cast_power},
    };

    const HOME: (u16, u16) = (128, 128);
    const TARGET: (u16, u16) = (134, 128);

    fn fixture() -> (OmnisphereWorld, LivingKingdoms, SettlementId) {
        let mut world = OmnisphereWorld::new(WorldGenSettings {
            seed: 4507, size: WorldSizePreset::Tiny, ..WorldGenSettings::default()
        }, 48);
        for y in 116..=140 {
            for x in 116..=140 {
                *world.cell_mut(x, y).unwrap() = RegionCell {
                    biome: BiomeKind::Grassland, elevation: 120, temperature: 120, forage: 20,
                    water: if y == 128 && (128..=135).contains(&x) { 0 } else { 120 },
                    ..RegionCell::default()
                };
            }
        }
        let mut kingdoms = LivingKingdoms::new(4507);
        let sponsor = kingdoms.found(&mut world, Culture::Dwarf, HOME.0, HOME.1).unwrap();
        let civil = &mut kingdoms.civilization;
        let mut resident = civil.inhabitants.iter()
            .find(|person| person.occupation != crate::civilization::hominis::Occupation::Leader)
            .unwrap().clone();
        while civil.inhabitants.len() < usize::from(MIN_POPULATION) {
            resident.id = civil.allocate_inhabitant_id();
            civil.inhabitants.push(resident.clone());
        }
        for person in &mut civil.inhabitants { person.age_ticks = 30; }
        let town = civil.polis.get_mut(sponsor).unwrap();
        town.inventory.set(ResourceKind::Food, 80);
        town.inventory.set(ResourceKind::Wood, 12);
        town.population_count = MIN_POPULATION;
        town.prosperity_ticks = 20;
        (world, kingdoms, sponsor)
    }

    #[test]
    fn opted_in_flood_blocks_admission_then_dry_launch_reuses_exact_expedition() {
        let (mut world, mut k, sponsor) = fixture();
        let mut wildlife = BiosphereEcosystem::new(4507, world.side(), 16);
        let cast = |power, world: &mut OmnisphereWorld, wildlife: &mut BiosphereEcosystem| {
            assert_eq!(cast_power(power, world, wildlife, TARGET.0, TARGET.1,
                BrushSize::Single, PowerIntensity::Standard).tiles_changed, 1);
        };
        let old = k.encode_checkpoint();
        world.tick = PERIOD;
        k.try_autonomous_outpost(&world);
        assert_eq!(k.encode_checkpoint(), old);
        assert!(!LivingKingdoms::decode_checkpoint(&old, 4507, world.side()).unwrap().autonomous_outposts());

        k.set_autonomous_outposts(true);
        let armed = k.encode_checkpoint();
        assert_eq!(&armed[..4], b"LKG4");
        assert_eq!(&armed[4..], old);
        cast(PowerId::Flood, &mut world, &mut wildlife);
        k.try_autonomous_outpost(&world);
        assert_eq!(k.encode_checkpoint(), armed, "flood leaves inventory and residents untouched");
        for _ in 0..4 { cast(PowerId::Drought, &mut world, &mut wildlife); }
        world.tick += PERIOD - 1;
        k.try_autonomous_outpost(&world);
        assert_eq!(k.encode_checkpoint(), armed, "no off-cadence admission");

        world.tick += 1;
        let saved = world.export_dme5(armed, Vec::new()).unwrap();
        let (mut cold, embedded, _) = OmnisphereWorld::import_dme5(&saved, 48).unwrap();
        let mut restored = LivingKingdoms::decode_checkpoint(&embedded, 4507, cold.side()).unwrap();
        assert!(restored.autonomous_outposts());
        cold.stream_around_camera(8, 8, 1);
        restored.refresh_residency(&mut cold);
        restored.try_autonomous_outpost(&cold);
        k.try_autonomous_outpost(&world);
        assert_eq!(k.encode_checkpoint(), restored.encode_checkpoint());

        let next = k.civilization.next_inhabitant_id;
        let stock = k.civilization.polis.get(sponsor).unwrap().inventory;
        assert_eq!(k.expedition.as_ref().unwrap().target(), TARGET);
        assert_eq!(k.expedition.as_ref().unwrap().people.len(), 2);
        k.try_autonomous_outpost(&world);
        assert_eq!(k.encode_checkpoint(), restored.encode_checkpoint());
        k.set_autonomous_outposts(false);
        assert!(k.expedition.is_some());
        assert_eq!(&k.encode_checkpoint()[..4], b"LKG2");
        for _ in 0..7 {
            world.tick += 1;
            k.progress_expedition(&world, None);
            if k.civilization.polis.get(sponsor).unwrap().inventory.wood < stock.wood {
                break;
            }
        }
        let paid = k.civilization.polis.get(sponsor).unwrap().inventory;
        assert_eq!((stock.wood - paid.wood, stock.food - paid.food), (4, 6));
        assert_eq!(k.civilization.next_inhabitant_id, next);
    }

    #[test]
    fn authoritative_same_tick_does_not_readmit() {
        let (mut world, mut k, _) = fixture();
        let wildlife = BiosphereEcosystem::new(4507, world.side(), 16);
        k.set_autonomous_outposts(true);
        world.tick = PERIOD;
        k.step(&mut world, &wildlife);
        assert!(k.expedition.take().is_some());
        k.step(&mut world, &wildlife);
        assert!(k.expedition.is_none());
    }
}
