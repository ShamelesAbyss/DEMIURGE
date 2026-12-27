#[cfg(test)]
mod tests {
    use demiurge_lumen_host::{terrain_toolbar::hit, world_frame::WorldView};
    use eidolith::oracle::{OracleProfiler, OracleTickRecord, SubsystemTimingsUs};
    use std::{ffi::c_void, time::Instant};

    unsafe extern "C" {
        fn dm_world_tap(world: *mut c_void, width: i32, height: i32, x: f32, y: f32) -> i32;
        fn dm_world_pump(world: *mut c_void, now: u64) -> i32;
        fn dm_world_select_clock_rate(world: *mut c_void, rate: i32) -> i32;
        fn dm_world_snapshot(world: *const c_void, out: *mut u8, capacity: i32) -> i32;
        fn dm_world_restore(world: *mut c_void, bytes: *const u8, count: i32) -> i32;
    }

    const W: i32 = 588;
    const H: i32 = 1174;
    fn select(world: &mut WorldView, id: u8) {
        let (x, y) = (0..H).rev().step_by(4).find_map(|y| (0..W).step_by(4).find_map(|x|
            (hit(W, H, x as f32, y as f32) == Some(Some(id))).then_some((x as f32, y as f32))
        )).unwrap();
        assert_eq!(unsafe { dm_world_tap((world as *mut WorldView).cast(), W, H, x, y) }, 2);
    }

    fn snapshot(world: &WorldView) -> Vec<u8> {
        let mut b = vec![0; 98_116];
        let n = unsafe { dm_world_snapshot((world as *const WorldView).cast(), b.as_mut_ptr(), b.len() as i32) };
        assert!(n > 0);
        b.truncate(n as usize);
        b
    }

    fn witness(bytes: &[u8]) -> u64 {
        // Non-cryptographic checkpoint fingerprint, not a replacement for exact comparison.
        bytes.iter().fold(0xcbf29ce484222325_u64, |h, &b|
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
    }

    fn run(enabled: bool) -> (Vec<Vec<u8>>, OracleProfiler) {
        let mut world = WorldView::default();
        let mut oracle = OracleProfiler::new(enabled, 4, 1).unwrap();
        let mut trace = Vec::new();
        select(&mut world, 4); // Step creates the Lab and performs real tick one.
        let start = Instant::now();
        assert_eq!(unsafe { dm_world_tap((&mut world as *mut WorldView).cast(), W, H, 294., 587.) }, 3);
        let duration = start.elapsed().as_micros() as u64;
        trace.push(snapshot(&world));
        oracle.record_tick(record(1, duration, trace.last().unwrap()));
        select(&mut world, 8); // Rain is a player intervention, not itself an Oracle tick.
        assert_eq!(unsafe { dm_world_tap((&mut world as *mut WorldView).cast(), W, H, 294., 587.) }, 3);
        assert_eq!(unsafe { dm_world_select_clock_rate((&mut world as *mut WorldView).cast(), 5) }, 5);
        assert_eq!(unsafe { dm_world_pump((&mut world as *mut WorldView).cast(), 100_000_000) }, 0);
        for i in 1..=5 {
            let start = Instant::now();
            assert_eq!(unsafe { dm_world_pump((&mut world as *mut WorldView).cast(), 100_000_000 + i * 40_000_000) }, 1);
            let duration = start.elapsed().as_micros() as u64;
            trace.push(snapshot(&world));
            oracle.record_tick(record(i + 1, duration, trace.last().unwrap()));
        }
        oracle.record_save();
        let saved = trace.last().unwrap();
        assert_eq!(unsafe { dm_world_restore((&mut world as *mut WorldView).cast(), saved.as_ptr(), saved.len() as i32) }, 1);
        oracle.record_load();
        assert_eq!(&snapshot(&world), saved);
        (trace, oracle)
    }

    fn record(tick: u64, total_tick_us: u64, bytes: &[u8]) -> OracleTickRecord {
        OracleTickRecord {
            tick, state_hash: witness(bytes),
            timings: SubsystemTimingsUs { total_tick_us, ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn oracle_witness_is_bounded_read_only_and_explicit_about_missing_platform_samples() {
        let (without, mut off) = run(false);
        let (with, mut on) = run(true);
        assert_eq!(without, with);
        assert_ne!(with.first(), with.last());
        assert!(off.recorder().is_empty());
        assert_eq!(off.summarize().samples, 0);
        assert_eq!(on.recorder().iter_chronological().map(|r|r.tick).collect::<Vec<_>>(), [3, 4, 5, 6]);
        assert_eq!(on.recorder().wrapped_count(), 2);
        let summary = on.summarize();
        assert_eq!(summary.total_ticks_observed, 6);
        assert_eq!(summary.total_saves, 1);
        assert_eq!(summary.total_loads, 1);
        assert_eq!(summary.last_state_hash, witness(with.last().unwrap()));
        assert_eq!(summary.observed_gpu_samples, 0);
        assert_eq!(summary.observed_present_fps_samples, 0);
        assert!(!on.recorder().latest().unwrap().gpu_timestamp_us.is_observed());
        assert!(!on.recorder().latest().unwrap().present_fps.is_observed());
        println!("ORACLE observed 6 DEMIURGE transitions, retained ticks 3–6, wrapped twice, verified 1 restore; all 6 snapshots byte-identical to observer off. GPU/FPS unavailable.");
    }
}
