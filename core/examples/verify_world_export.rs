//! Read-only validator for raw bytes produced by the Android world export.
use demiurge_core::settlement_snapshot::{self, MAX_WORLD_SNAPSHOT_BYTES, RestoredWorld};
use std::{
    env,
    fs::{self, File},
    io::{self, Read},
    path::Path,
    process::ExitCode,
};

fn read_bounded(reader: impl Read, expected: u64) -> io::Result<Vec<u8>> {
    if expected > MAX_WORLD_SNAPSHOT_BYTES as u64 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "world file is too large"));
    }
    let mut bytes = Vec::with_capacity(expected as usize);
    // Bound by the measured length plus one, not merely by a pre-read stat:
    // even a file that grows after opening cannot force an unbounded read.
    reader.take(expected + 1).read_to_end(&mut bytes)?;
    if bytes.len() != expected as usize {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "world file changed size or exceeds the limit"));
    }
    Ok(bytes)
}

fn read_world(path: &Path) -> Result<Vec<u8>, &'static str> {
    let initial = fs::metadata(path).map_err(|_| "cannot inspect the world file")?;
    if !initial.is_file() {
        return Err("choose a regular world export file");
    }
    if initial.len() > MAX_WORLD_SNAPSHOT_BYTES as u64 {
        return Err("world file is too large");
    }
    let file = File::open(path).map_err(|_| "cannot open the world file")?;
    let opened = file.metadata().map_err(|_| "cannot inspect the opened world file")?;
    if !opened.is_file() {
        return Err("choose a regular world export file");
    }
    let bytes = read_bounded(&file, opened.len()).map_err(|_| "cannot read a stable, bounded world file")?;
    if file.metadata().map_err(|_| "cannot recheck the world file")?.len() != opened.len() {
        return Err("world file changed size");
    }
    Ok(bytes)
}

fn describe(bytes: &[u8]) -> Result<String, &'static str> {
    let format = match bytes.get(..4) {
        Some(b"DME1") => "DME1",
        Some(b"DME2") => "DME2",
        Some(b"DME3") => "DME3",
        _ => return Err("expected a raw DME1, DME2 or DME3 world export"),
    };
    let RestoredWorld { lab, camp } = settlement_snapshot::restore(bytes)
        .map_err(|_| "world export failed the engine's save validation")?;
    let mut summary = format!("Format: {format}\nSeed: {}\n", lab.terrain.seed());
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

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(path) = args.next().filter(|_| args.next().is_none()) else {
        eprintln!("Usage: verify_world_export <world-file.dme>");
        return ExitCode::FAILURE;
    };
    match read_world(Path::new(&path)).and_then(|bytes| describe(&bytes)) {
        Ok(summary) => {
            print!("{summary}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::{
        biome_field::Biome, lab_snapshot, settlement::Settlement,
        surface_dynamics::Weather, surface_region::{REGION_SIDE, SurfaceRegion},
        terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid,
    };

    #[test]
    fn all_engine_generated_exports_and_corruption() {
        let mut terrain = TerrainEdits::new(4507);
        terrain.paint((75..=85).flat_map(|y| (75..=85).map(move |x| (x, y))), Biome::Forest).unwrap();
        let legacy = terrain.snapshot();
        assert_eq!(describe(&legacy).unwrap(),
            "Format: DME1\nSeed: 4507\nLab: absent\nCamp: absent\n");

        let mut region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
        let mut wildlife = WildlifeGrid::new(terrain.seed(), REGION_SIDE, REGION_SIDE,
            vec![30; usize::from(REGION_SIDE).pow(2)]).unwrap();
        let mut camp = Settlement::found(&region, 80, 80).unwrap();
        for _ in 0..10 {
            region.step(Weather::default()).unwrap();
            wildlife.step(|_, _| true).unwrap();
            camp.step(&region).unwrap();
        }
        let lab = lab_snapshot::snapshot(&terrain, &region, &wildlife).unwrap();
        assert_eq!(describe(&lab).unwrap(),
            "Format: DME2\nSeed: 4507\nLab tick: 10\nCamp: absent\n");
        let world = settlement_snapshot::snapshot(&terrain, &region, &wildlife, &camp).unwrap();
        assert!(camp.houses() > 0);
        assert_eq!(describe(&world).unwrap(), format!(
            "Format: DME3\nSeed: 4507\nLab tick: 10\nCamp: {} people, {} shelters, {} food, {} wood\n",
            camp.population(), camp.houses(), camp.ledger().food.stored, camp.ledger().wood.stored));

        for mut bytes in [legacy, lab, world] {
            assert!(describe(&bytes[..bytes.len()-1]).is_err());
            let last = bytes.len() - 1;
            bytes[last] ^= 1;
            assert!(describe(&bytes).is_err());
        }
        assert!(describe(b"DMSE").is_err());
    }

    #[test]
    fn fixed_size_read_rejects_growth_truncation_and_oversize() {
        assert_eq!(read_bounded(&b"DME1"[..], 4).unwrap(), b"DME1");
        assert!(read_bounded(&b"DME1-extra"[..], 4).is_err());
        assert!(read_bounded(&b"DM"[..], 4).is_err());
        assert!(read_bounded(io::repeat(0), MAX_WORLD_SNAPSHOT_BYTES as u64 + 1).is_err());
    }

    #[test]
    fn inspect_a_file_without_writing_it_and_reject_oversized_metadata() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = env::temp_dir().join(format!("verify-world-fixture-{}-{unique}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
        }
        let dir = Cleanup(dir);
        let sample = dir.0.join("sample.dme");
        let world = TerrainEdits::new(11).snapshot();
        fs::write(&sample, &world).unwrap();
        let bytes = read_world(&sample).unwrap();
        assert!(describe(&bytes).unwrap().contains("Seed: 11\n"));
        assert_eq!(fs::read(&sample).unwrap(), world);

        let oversized = dir.0.join("oversized.dme");
        File::create(&oversized).unwrap()
            .set_len(MAX_WORLD_SNAPSHOT_BYTES as u64 + 1).unwrap();
        assert_eq!(read_world(&oversized).unwrap_err(), "world file is too large");
        assert_eq!(read_world(&dir.0).unwrap_err(), "choose a regular world export file");
    }

}
