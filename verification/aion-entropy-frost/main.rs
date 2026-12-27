use demiurge_core::biome_field::{sample, Biome};
use eidolith::entropy::{EdgePolicy, EntropyCell, EntropyGeometry, EntropyWorld};

const SEED: u64 = 42;
const TOTAL_MU: u64 = 800;
fn phases(w: &EntropyWorld) -> (u32, u32) {
    let a = w.get_cell(0, 0).unwrap();
    let b = w.get_cell(1, 0).unwrap();
    assert_eq!(w.total_h2o_mu(), TOTAL_MU);
    assert_eq!(w.ledger.expected_h2o_mu(), i128::from(TOTAL_MU));
    assert_eq!(w.ledger.evaporated_mu, 0);
    assert_eq!(w.ledger.drained_h2o_mu, 0);
    (a.water_mu + b.water_mu, a.ice_mu + b.ice_mu)
}

fn warm(w: &mut EntropyWorld) {
    for x in 0..2 {
        let mut cell = w.get_cell(x, 0).unwrap();
        cell.temp_d10 = 60;
        w.set_cell(x, 0, cell).unwrap();
    }
}

fn main() {
    // Site identity only. No terrain elevation, temperature or water is transferred.
    let (x, y, site) = (0..512)
        .flat_map(|y| (0..512).map(move |x| (x, y)))
        .filter_map(|(x,y)| sample(SEED, x, y).map(|site| (x,y,site)))
        .find(|(_,_,site)| site.biome == Biome::Snow)
        .expect("seeded climate must contain snow");
    println!("DEMIURGE read-only site: seed={SEED} x={x} y={y} {site:?}");

    // Separate two-cell closed pocket; fixed authored cm, tenths C, and milli-units.
    let mut w = EntropyWorld::new(2, 1, EntropyGeometry::TopDownPlanar,
                                   EdgePolicy::ClosedReflective, 1).unwrap();
    for x in 0..2 {
        w.set_cell(x, 0, EntropyCell { elevation_cm: 100, temp_d10: -40,
            water_mu: 400, ..EntropyCell::default() }).unwrap();
    }
    assert_eq!(phases(&w), (800, 0));
    w.step_tick(None).unwrap();
    assert_eq!(phases(&w), (400, 400));
    assert_eq!(w.ledger.freeze_events, 2);
    let encoded = w.encode_ent1().unwrap();
    let mut reloaded = EntropyWorld::decode_ent1(&encoded).unwrap();
    assert_eq!(reloaded.encode_ent1().unwrap(), encoded);
    for arm in [&mut w, &mut reloaded] {
        warm(arm);
        arm.step_tick(None).unwrap();
        assert_eq!(phases(arm), (600, 200));
        assert_eq!(arm.ledger.thaw_events, 2);
    }
    assert_eq!(w.encode_ent1().unwrap(), reloaded.encode_ent1().unwrap());
    assert_eq!(w.state_hash(), reloaded.state_hash());
    println!("ENT1 bytes={}, tick={}, liquid/ice mu: 800/0 -> 400/400 -> 600/200; exact warm-step replay", encoded.len(), w.tick());
}
