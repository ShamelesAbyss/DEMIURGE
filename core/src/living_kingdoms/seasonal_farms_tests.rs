use super::*;
use crate::{
    civilization::{
        architekton::{BuildingKind,BuildingRecord}, hominis::{ActionGoal,Occupation},
        ids::BuildingId, polis::ResourceKind,
    },
    cosmogenesis::{WorldGenSettings,WorldSizePreset},
    realm_seasons::season_at,
};

struct FarmFixture {
    world: OmnisphereWorld,
    kingdoms: LivingKingdoms,
    fauna: BiosphereEcosystem,
    town: SettlementId,
    farm: BuildingId,
}

impl FarmFixture {
    fn new(growth:u8,water:u16)->Self {
        let mut world=OmnisphereWorld::new(WorldGenSettings {
            seed:4507,size:WorldSizePreset::Tiny,..WorldGenSettings::default()
        },48);
        for y in 116..=140 {
            for x in 116..=140 {
                *world.cell_mut(x,y).unwrap()=RegionCell {
                    biome:BiomeKind::Grassland,elevation:124,temperature:131,forage:0,timber:0,
                    ..RegionCell::default()
                };
            }
        }
        let mut kingdoms=LivingKingdoms::new(4507);
        let town=kingdoms.found(&mut world,Culture::Human,128,128).unwrap();
        let farm=kingdoms.civilization.allocate_building_id();
        let mut building=BuildingRecord::new_complete(farm,town,BuildingKind::Farm,130,128);
        building.crop_growth=growth;
        world.cell_mut(130,128).unwrap().water=water;
        kingdoms.civilization.buildings.push(building);
        kingdoms.civilization.inhabitants.truncate(1);
        let c=&mut kingdoms.civilization.inhabitants[0];
        c.occupation=Occupation::Farmer;
        (c.x,c.y)=(129,128);
        kingdoms.civilization.polis.get_mut(town).unwrap().inventory.set(ResourceKind::Food,6);
        let fauna=BiosphereEcosystem::new(4507,world.side(),32);
        Self{world,kingdoms,fauna,town,farm}
    }

    fn step(&mut self, season:Season)->CivilizationTickReport {
        self.world.tick+=1;
        self.kingdoms.step_with_season(&mut self.world,&self.fauna,season)
    }

    fn crop(&self)->u8 {
        self.kingdoms.civilization.buildings.iter().find(|b|b.id==self.farm).unwrap().crop_growth
    }

    fn stored(&self)->u32 {
        self.kingdoms.civilization.polis.get(self.town).unwrap().inventory.food
    }

    fn carry(&self)->u16 {
        self.kingdoms.civilization.inhabitants[0].carry.amount
    }
}

#[test]
fn summer_immature_field_yields_food_after_delivery_but_winter_waits() {
    let mut summer=FarmFixture::new(1,0);
    let mut winter=FarmFixture::new(1,0);
    for _ in 0..3 {
        assert_eq!(summer.step(Season::Summer).food_delivered,0);
        assert_eq!(winter.step(Season::Winter).food_delivered,0);
    }
    assert_eq!(summer.crop(),1);
    assert_eq!(summer.step(Season::Summer).food_delivered,0);
    assert_eq!((summer.crop(),summer.carry(),summer.stored()),(0,4,6));
    assert_eq!(summer.kingdoms.civilization.inhabitants[0].goal,ActionGoal::ReturnCargo);
    assert_eq!(summer.step(Season::Summer).food_delivered,4);
    assert_eq!((summer.carry(),summer.stored()),(0,10));
    for _ in 0..7 {assert_eq!(winter.step(Season::Winter).food_delivered,0);}
    // The unmodified demographic tick spends 2 real food on one birth.
    assert_eq!((winter.crop(),winter.carry(),winter.stored()),(1,0,4));
}

#[test]
fn ripe_winter_crops_survive_flood_are_harvested_once_after_drain() {
    let mut f=FarmFixture::new(3,90);
    for _ in 0..4 {assert_eq!(f.step(Season::Winter).food_delivered,0);}
    assert_eq!((f.crop(),f.carry(),f.stored()),(3,0,6));
    f.world.cell_mut(130,128).unwrap().water=0;
    assert_eq!(f.step(Season::Winter).food_delivered,0);
    assert_eq!((f.crop(),f.carry(),f.stored()),(0,4,6));
    assert_eq!(f.step(Season::Winter).food_delivered,4);
    for _ in 0..4 {assert_eq!(f.step(Season::Winter).food_delivered,0);}
    assert_eq!((f.crop(),f.carry(),f.stored()),(0,0,8));
}

#[test]
fn cold_reopen_on_winter_boundary_preserves_stage_and_replays_exactly() {
    let mut warm=FarmFixture::new(1,0);
    warm.world.tick=287;
    warm.kingdoms.civilization.tick=287;
    let payload=warm.world.export_dme5(warm.kingdoms.encode_checkpoint(),
        warm.fauna.encode_checkpoint()).unwrap();
    let (mut world,civ,eco)=OmnisphereWorld::import_dme5(&payload,48).unwrap();
    let kingdoms=LivingKingdoms::decode_checkpoint(&civ,4507,world.side()).unwrap();
    let fauna=BiosphereEcosystem::decode_checkpoint(&eco,4507,world.side()).unwrap();
    kingdoms.refresh_residency(&mut world);
    let mut cold=FarmFixture {world,kingdoms,fauna,town:warm.town,farm:warm.farm};
    for _ in 0..8 {
        let season=season_at(warm.world.tick+1,2).unwrap().season;
        assert_eq!(season,Season::Winter);
        assert_eq!(warm.step(season).food_delivered,cold.step(season).food_delivered);
        assert_eq!(warm.kingdoms.encode_checkpoint(),cold.kingdoms.encode_checkpoint());
        assert_eq!(warm.world.export_dme5(vec![],vec![]).unwrap(),
            cold.world.export_dme5(vec![],vec![]).unwrap());
    }
    assert_eq!((cold.crop(),cold.carry(),cold.stored()),(1,0,4));
}

#[test]
fn legacy_still_grows_on_tick_six_and_does_not_change_save_schema() {
    let mut explicit=FarmFixture::new(1,0);
    let mut plain=FarmFixture::new(1,0);
    for tick in 1..=7 {
        plain.world.tick+=1;
        let old=plain.kingdoms.step(&mut plain.world,&plain.fauna);
        let actual=explicit.step(Season::LegacyWarm);
        assert_eq!(old.food_delivered,actual.food_delivered);
        assert_eq!(explicit.kingdoms.encode_checkpoint(),plain.kingdoms.encode_checkpoint());
        if tick<=5 { assert_eq!(explicit.crop(),1); }
        if tick==6 { assert_eq!((explicit.crop(),explicit.carry()),(0,4)); }
    }
    assert_eq!(explicit.stored(),10);
    assert!(explicit.kingdoms.encode_checkpoint().starts_with(b"LKG1"));
}
