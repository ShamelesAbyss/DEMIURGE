//! Paid Dusk Prowler den. Its one founding animal is the existing BIOSPHERE
//! predator, not a second simulation or a fabricated regional penalty.
use super::*;

const DEN_WOOD: u8 = 8;

pub(super) fn den_habitat(cell: RegionCell) -> bool {
    let climate = SpeciesId::DuskProwler.descriptor();
    passable(cell)
        && matches!(cell.biome, BiomeKind::TemperateForest | BiomeKind::DenseJungle)
        && cell.temperature >= climate.ideal_temp_min.saturating_sub(18)
        && cell.temperature <= climate.ideal_temp_max.saturating_add(18)
}

impl LivingKingdoms {
    pub fn place_prowler_den(
        &mut self, world:&mut OmnisphereWorld, ecosystem:&mut BiosphereEcosystem, x:u16,y:u16,
    ) -> String {
        match self.try_prowler_den(world,ecosystem,x,y) {
            Ok(id) => format!("Dusk Prowler Den at {x},{y}: spent {DEN_WOOD} timber; resident #{id} hunts nearby wild prey."),
            Err(reason) => format!("Dusk Prowler Den not placed: {reason}"),
        }
    }

    fn try_prowler_den(
        &mut self, world:&mut OmnisphereWorld, ecosystem:&mut BiosphereEcosystem, x:u16,y:u16,
    ) -> Result<u64,&'static str> {
        self.validate_lair_site(world,x,y)?;
        if ecosystem.world_side != world.side() {
            return Err("wildlife data is unavailable for this realm.");
        }
        let cell=realm_tile(world,x,y).ok_or("tile data is unavailable.")?;
        if !den_habitat(cell) {
            return Err("choose a dry, safe forest in the prowler's climate.");
        }
        if ecosystem.creatures.iter().any(|c| c.health > 0 && c.x as u16 == x && c.y as u16 == y) {
            return Err("another creature occupies this tile.");
        }
        // A previously materialized civic ledger mirrors this physical wood.
        // Stage observed losses on a copy so every failed placement is pure.
        let (live,biome)=survey::project_cell(cell);
        let mut stock=self.civilization.ledger.get(x,y).copied();
        if let Some(s)=&mut stock { s.observe_live_fire(biome,&live); }
        if cell.timber < DEN_WOOD || stock.is_some_and(|s|s.wood_remaining()<u16::from(DEN_WOOD)) {
            return Err("needs 8 unclaimed local timber.");
        }
        if ecosystem.creatures.len() >= ecosystem.max_creatures {
            return Err("the wildlife population is at its limit.");
        }
        // Everything that can reject has been checked before the sole spawn.
        let max=f32::from(world.side()-2);
        let guardian=ecosystem.spawn(SpeciesId::DuskProwler,
            (f32::from(x)+0.5).min(max),(f32::from(y)+0.5).min(max),None)
            .ok_or("the wildlife population is at its limit.")?;
        world.cell_mut(x,y).expect("validated den coordinate").timber -= DEN_WOOD;
        if let Some(mut s)=stock {
            s.wood_lost += u16::from(DEN_WOOD);
            self.civilization.ledger.insert_exact(x,y,s);
        }
        self.lairs.push(Lair {x,y,active:true,kind:LairKind::ProwlerDen,guardian});
        Ok(guardian)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        biosphere::CreatureAnim,
        civilization::polis::{ResourceKind, TileStock},
        cosmogenesis::{WorldGenSettings, WorldSizePreset},
        realm_habitat::RealmHabitat,
    };

    fn fixture() -> (OmnisphereWorld, LivingKingdoms, BiosphereEcosystem) {
        let mut world = OmnisphereWorld::new(WorldGenSettings {
            seed:4507, size:WorldSizePreset::Tiny, ..WorldGenSettings::default()
        },48);
        for y in 110..=150 {
            for x in 110..=150 {
                *world.cell_mut(x,y).unwrap()=RegionCell {
                    biome:BiomeKind::TemperateForest, elevation:124, temperature:130,
                    timber:14, forage:20, magic:80, ..RegionCell::default()
                };
            }
        }
        let kin=LivingKingdoms::new(4507);
        let fauna=BiosphereEcosystem::new(4507,world.side(),32);
        (world,kin,fauna)
    }

    #[test]
    fn timber_is_paid_once_and_all_rejections_leave_stock_and_fauna_unchanged() {
        let (mut world,mut kin,mut fauna)=fixture();
        let tile=world.sample_or_cached(128,128).unwrap();
        let (projected,biome)=survey::project_cell(tile);
        let mut stock=TileStock::from_biome_and_tile(biome,&projected);
        stock.take(ResourceKind::Wood,7);
        kin.civilization.ledger.insert_exact(128,128,stock);
        let without_spend=(kin.encode_checkpoint(),fauna.encode_checkpoint());
        assert!(kin.place_prowler_den(&mut world,&mut fauna,128,128).contains("unclaimed local timber"));
        assert_eq!((kin.encode_checkpoint(),fauna.encode_checkpoint()),without_spend);
        assert_eq!(world.sample_or_cached(128,128).unwrap(),tile);

        stock.wood_harvested=4;
        kin.civilization.ledger.insert_exact(128,128,stock);
        assert!(kin.place_prowler_den(&mut world,&mut fauna,128,128).starts_with("Dusk Prowler Den at"));
        assert_eq!(world.sample_or_cached(128,128).unwrap().timber,6);
        assert_eq!(world.sample_or_cached(128,128).unwrap().forage,20);
        let stock=*kin.civilization.ledger.get(128,128).unwrap();
        assert_eq!(stock.wood_remaining(),2);
        assert_eq!(stock.wood_lost,8);
        assert!(stock.balanced());
        let before=fauna.encode_checkpoint();
        assert!(kin.place_prowler_den(&mut world,&mut fauna,128,128).contains("farther"));
        assert_eq!(before,fauna.encode_checkpoint());

        while fauna.creatures.len()<fauna.max_creatures {
            fauna.spawn(SpeciesId::GaleSwift,120.5,120.5,None).unwrap();
        }
        let before=(kin.encode_checkpoint(),fauna.encode_checkpoint());
        assert!(kin.place_prowler_den(&mut world,&mut fauna,140,140).contains("population is at its limit"));
        assert_eq!((kin.encode_checkpoint(),fauna.encode_checkpoint()),before);
        assert_eq!(world.sample_or_cached(140,140).unwrap().timber,14);
    }

    #[test]
    fn den_cold_reopens_with_original_guardian_and_never_repopulates() {
        let (mut world,mut kin,mut fauna)=fixture();
        assert!(kin.try_prowler_den(&mut world,&mut fauna,128,128).is_ok());
        let id=kin.lairs()[0].guardian_id();
        world.cell_mut(128,128).unwrap().water=80;
        world.tick=1;
        kin.step(&mut world,&fauna);
        assert!(!kin.lairs()[0].active);
        assert!(kin.lairs()[0].guardian_alive(&fauna));
        let saved=kin.encode_checkpoint();
        assert_eq!(&saved[..4],b"LKG3");
        let payload=world.export_dme5(saved,fauna.encode_checkpoint()).unwrap();
        let (mut world,civ,animals)=OmnisphereWorld::import_dme5(&payload,48).unwrap();
        let mut kin=LivingKingdoms::decode_checkpoint(&civ,4507,world.side()).unwrap();
        let mut fauna=BiosphereEcosystem::decode_checkpoint(&animals,4507,world.side()).unwrap();
        assert_eq!(kin.encode_checkpoint(),civ);
        assert!(!kin.lairs()[0].active);
        assert_eq!(kin.lairs()[0].guardian_id(),id);

        world.cell_mut(128,128).unwrap().water=0;
        world.tick+=1;
        kin.step(&mut world,&fauna);
        assert!(kin.lairs()[0].active);
        assert_eq!(fauna.creatures.len(),1);
        assert_eq!(fauna.creatures[0].id,id);
        fauna.creatures[0].health=0;
        world.tick+=1;
        kin.step(&mut world,&fauna);
        assert!(!kin.lairs()[0].active);
        let second=fauna.spawn(SpeciesId::DuskProwler,128.5,128.5,None).unwrap();
        assert_ne!(second,id);
        world.tick+=1;
        kin.step(&mut world,&fauna);
        assert!(!kin.lairs()[0].active);
        assert!(!kin.lairs()[0].guardian_alive(&fauna));
        assert_eq!(kin.lairs()[0].guardian_id(),id);
    }

    #[test]
    fn founding_resident_eats_actual_prey_only_on_open_connected_habitat() {
        let trial = |flooded: bool| {
            let (mut world,mut kin,mut fauna)=fixture();
            let predator=kin.try_prowler_den(&mut world,&mut fauna,128,128).unwrap();
            let prey=fauna.spawn(SpeciesId::VeldtGrazer,130.1,128.5,None).unwrap();
            if flooded {
                for y in 125..=131 {world.cell_mut(129,y).unwrap().water=90;}
            }
            let stock=world.sample_or_cached(128,129).unwrap().forage;
            assert!(kin.lairs()[0].guardian_alive(&fauna));
            let before=fauna.creatures[0].energy;
            fauna.step_tick_with_habitat(0,&mut RealmHabitat::new(&mut world));
            let prowler=fauna.creatures.iter().find(|c|c.id==predator).unwrap();
            let prey_alive=fauna.creatures.iter().any(|c|c.id==prey);
            assert_eq!(world.sample_or_cached(128,129).unwrap().forage,stock);
            (fauna.predation_events,prowler.energy.saturating_add(2)-before,prowler.anim,prey_alive)
        };
        assert_eq!(trial(false),(1,45,CreatureAnim::Attack,false));
        assert_eq!(trial(true),(0,0,CreatureAnim::Run,true));
    }

    #[test]
    fn legacy_wisp_and_expedition_envelopes_and_typed_coexistence_are_canonical() {
        let (mut world,mut kin,mut fauna)=fixture();
        kin.place_lair(&mut world,&mut fauna,118,118).unwrap();
        let old=kin.encode_checkpoint();
        assert_eq!(&old[..4],b"LKG1");
        let mut kin=LivingKingdoms::decode_checkpoint(&old,4507,world.side()).unwrap();
        assert_eq!(kin.encode_checkpoint(),old);
        assert_eq!(kin.lairs()[0].kind,LairKind::Wisp);

        let id=kin.found(&mut world,Culture::Dwarf,128,128).unwrap();
        let town=kin.civilization.polis.get_mut(id).unwrap();
        town.inventory.set(ResourceKind::Food,16);
        town.inventory.set(ResourceKind::Wood,4);
        town.prosperity_ticks=1;
        for c in &mut kin.civilization.inhabitants {c.age_ticks=30;}
        assert!(kin.launch_expedition(&world,134,128).contains("assembling"));
        let old=kin.encode_checkpoint();
        assert_eq!(&old[..4],b"LKG2");
        let mut kin=LivingKingdoms::decode_checkpoint(&old,4507,world.side()).unwrap();
        assert_eq!(kin.encode_checkpoint(),old);
        assert!(kin.try_prowler_den(&mut world,&mut fauna,139,132).is_ok());

        let typed=kin.encode_checkpoint();
        assert_eq!(&typed[..4],b"LKG3");
        let restored=LivingKingdoms::decode_checkpoint(&typed,4507,world.side()).unwrap();
        assert_eq!(restored.encode_checkpoint(),typed);
        assert_eq!(restored.lairs()[1].kind,LairKind::ProwlerDen);
        assert!(restored.expedition.is_some());
        let mut broken=typed;
        let expedition_flag=broken.len()-30;
        broken[expedition_flag]=2;
        assert!(LivingKingdoms::decode_checkpoint(&broken,4507,world.side()).is_none());
    }
}
