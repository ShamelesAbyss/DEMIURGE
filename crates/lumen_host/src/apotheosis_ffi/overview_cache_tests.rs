use super::*;
use std::{hint::black_box, time::Instant};

fn setup(size: WorldSizePreset) -> ApotheosisSession {
    let mut s = ApotheosisSession::new(WorldGenSettings { size, ..WorldGenSettings::default() })
        .expect("create world");
    s.tile_pitch = MIN_REALM_PITCH;
    s.painterly = true;
    s
}

#[test]
fn overview_cache_is_byte_exact_before_and_after_a_real_visible_edit() {
    let mut s = setup(WorldSizePreset::Tiny);
    let mut baseline = vec![0u8; 1024 * 1024];
    let mut cached = baseline.clone();
    let dims = [(1_076, 1_635), (1_635, 1_076), (480, 480)];
    let mut compare = |s: &ApotheosisSession, size: (u32, u32)| {
        let (w, h) = size;
        let a = s.build_dmr3_packet_inner(w, h, 1.7, &mut baseline, false);
        let b = s.build_dmr3_packet_inner(w, h, 1.7, &mut cached, true);
        assert!(a > DMR3_HEADER_BYTES);
        assert_eq!(&cached[..b], &baseline[..a]);
        let b = s.build_dmr3_packet_inner(w, h, 1.7, &mut cached, true);
        assert_eq!(&cached[..b], &baseline[..a]);
        baseline[..a].to_vec()
    };

    let saved = s.snapshot().unwrap();
    let count = s.world.cache.resident_len();
    for dims in dims {
        compare(&s, dims);
    }
    let previous = compare(&s, dims[0]);
    assert_eq!(s.world.cache.resident_len(), count);
    assert_eq!(s.snapshot().unwrap(), saved);

    // Whole-world Tiny at this aspect reads 4x4 block centers: (10,10).
    // Make a terrain change that must immediately reach the rendered packet.
    let cell = s.world.cell_mut(10, 10).unwrap();
    cell.biome = BiomeKind::Grassland;
    cell.water = 0;
    cell.lava = 120;
    let after = compare(&s, dims[0]);
    let cols = u32::from_le_bytes(after[16..20].try_into().unwrap()) as usize;
    let at = DMR3_HEADER_BYTES + (2 * cols + 2) * 3;
    assert_eq!(after[at], 41, "sampled cell appears as lava in the real packet");
    assert_ne!(previous[at], after[at]);

    let edited = s.snapshot().unwrap();
    let mut reopened = ApotheosisSession::restore(&edited, true).unwrap();
    compare(&reopened, dims[0]);
    assert_eq!(reopened.snapshot().unwrap(), edited);
    // A pan to local detail (stride 1) bypasses the overview memo altogether.
    assert!(reopened.set_camera(55.0, 62.0, 24.0));
    compare(&reopened, dims[2]);
}

#[test]
#[ignore = "opt-in optimized host benchmark; not GPU or on-device FPS"]
fn overview_cache_host_benchmark() {
    let uncached = setup(WorldSizePreset::Titanic);
    let cached = setup(WorldSizePreset::Titanic);
    let mut base = vec![0u8; 1024 * 1024];
    let mut mem = base.clone();
    let (w, h) = (1_076, 1_635);
    let base_size = uncached.build_dmr3_packet_inner(w, h, 1.7, &mut base, false);
    let now = Instant::now();
    let mem_size = cached.build_dmr3_packet_inner(w, h, 1.7, &mut mem, true);
    let cold = now.elapsed().as_secs_f64() * 1000.0;
    assert!(base_size > DMR3_HEADER_BYTES);
    assert_eq!(&base[..base_size], &mem[..mem_size]);

    let mut plain = Vec::new();
    let mut warm = Vec::new();
    // Interleave measurements to reduce sensitivity to environmental drift.
    for i in 0..24 {
        let phase = 1.7 + i as f32 / 60.0;
        let start = Instant::now();
        let n = uncached.build_dmr3_packet_inner(w, h, phase, black_box(&mut base), false);
        black_box(n);
        plain.push(start.elapsed().as_secs_f64() * 1000.0);
        let start = Instant::now();
        let m = cached.build_dmr3_packet_inner(w, h, phase, black_box(&mut mem), true);
        black_box(m);
        warm.push(start.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(&base[..n], &mem[..m]);
    }
    let sort = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        (v[v.len() / 2], v[(v.len() * 95).div_ceil(100) - 1])
    };
    let plain = sort(&mut plain);
    let warm = sort(&mut warm);
    // Changing overview dimensions exercises invalidation in both instances.
    let n = uncached.build_dmr3_packet_inner(h, w, 1.7, &mut base, false);
    let m = cached.build_dmr3_packet_inner(h, w, 1.7, &mut mem, true);
    assert_eq!(&base[..n], &mem[..m]);
    eprintln!(
        "TITANIC overview {w}x{h}, 24 samples each, byte-exact: uncached median/p95={:.3}/{:.3}ms, cached cold={cold:.3}ms warm median/p95={:.3}/{:.3}ms, {:.2}x median",
        plain.0, plain.1, warm.0, warm.1, plain.0 / warm.0
    );
}
