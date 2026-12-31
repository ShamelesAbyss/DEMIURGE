use super::*;
use demiurge_core::{living_kingdoms::LivingKingdoms, omnisphere::region_cache::RegionCoord};
use std::collections::BTreeSet;

const MAGIC: &[u8; 4] = b"APH1";
const SEASON_MAGIC: &[u8; 4] = b"APH2";
const RESIDENT_CAP: usize = 48;

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (value, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(value)
    }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?)) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    fn u64(&mut self) -> Option<u64> { Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?)) }
    fn f32(&mut self) -> Option<f32> {
        let f = f32::from_bits(self.u32()?);
        f.is_finite().then_some(f)
    }
}

impl ApotheosisSession {
    pub fn snapshot(&self) -> Option<Vec<u8>> {
        let brain = self.anthropos.export_brains_and_memories();
        let ecosystem = self.ecosystem.encode_checkpoint();
        // Keep the established APH1 runtime payload byte-compatible. The
        // separate civilization payload is empty for pre-Kingdoms realms or
        // contains the LivingKingdoms codec's distinct versioned schema.
        let mut runtime = Vec::with_capacity(256 + brain.len() + ecosystem.len());
        runtime.extend_from_slice(if self.season_offset <= 1 { MAGIC } else { SEASON_MAGIC });
        for f in [self.camera_x, self.camera_y, self.tile_pitch.clamp(24.0, 120.0), self.storm_intensity] {
            runtime.extend_from_slice(&f.to_le_bytes());
        }
        runtime.extend_from_slice(&self.world.seam_transfers.to_le_bytes());
        runtime.extend_from_slice(&[u8::from(self.day_night_enabled), u8::from(self.eclipse_active),
            u8::from(self.snow_mode), self.season_offset,
            self.hud.selected_power as u8, self.hud.brush as u8, self.hud.intensity as u8]);
        let mut resident: Vec<_> = self.world.cache.iter_resident().collect();
        resident.sort_by_key(|(_, region)| region.last_access_seq);
        runtime.push(u8::try_from(resident.len()).ok()?);
        for (coord, _) in resident {
            runtime.extend_from_slice(&coord.rx.to_le_bytes());
            runtime.extend_from_slice(&coord.ry.to_le_bytes());
        }
        runtime.extend_from_slice(&(brain.len() as u32).to_le_bytes());
        runtime.extend_from_slice(&brain);
        runtime.extend_from_slice(&ecosystem);
        // Pristine realms still produce the exact pre-Kingdoms payload.
        let kingdoms = if self.kingdoms.is_pristine() {
            Vec::new()
        } else {
            self.kingdoms.encode_checkpoint()
        };
        self.world.export_dme5(kingdoms, runtime).ok()
    }

    pub fn restore(bytes: &[u8], painterly: bool) -> Option<Self> {
        let (mut world, civ, runtime) = OmnisphereWorld::import_dme5(bytes, RESIDENT_CAP).ok()?;
        let mut r = Reader(&runtime);
        let four_seasons = match r.take(4)? {
            b"APH1" => false,
            b"APH2" => true,
            _ => return None,
        };
        let (camera_x, camera_y, tile_pitch, storm_intensity) = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
        let camera_bounds = 0.5..=(f32::from(world.side()) - 0.5);
        if !camera_bounds.contains(&camera_x) || !camera_bounds.contains(&camera_y) ||
            !(24.0..=120.0).contains(&tile_pitch) || !(0.0..=1.0).contains(&storm_intensity) {
            return None;
        }
        world.seam_transfers = r.u64()?;
        let boolean = |n| match n { 0 => Some(false), 1 => Some(true), _ => None };
        let day_night_enabled = boolean(r.u8()?)?;
        let eclipse_active = boolean(r.u8()?)?;
        let snow_mode = boolean(r.u8()?)?;
        let season_offset = r.u8()?;
        if (!four_seasons && season_offset > 1) || (four_seasons && !(2..=5).contains(&season_offset)) {
            return None;
        }
        let selected_power = PowerId::from_u8(r.u8()?)?;
        let brush_id = r.u8()?;
        let brush = BrushSize::ALL.into_iter().find(|b| *b as u8 == brush_id)?;
        let intensity = match r.u8()? {
            0 => PowerIntensity::Gentle, 1 => PowerIntensity::Standard, 2 => PowerIntensity::Cataclysmic,
            _ => return None,
        };

        let count = usize::from(r.u8()?);
        if count == 0 || count > RESIDENT_CAP { return None; }
        let mut seen = BTreeSet::new();
        let r_side = world.regions_per_side();
        for _ in 0..count {
            let coord = RegionCoord { rx: r.u16()?, ry: r.u16()? };
            if coord.rx >= r_side || coord.ry >= r_side || !seen.insert(coord) { return None; }
            world.cache.ensure_resident(&world.settings, coord);
        }
        let size = r.u32()? as usize;
        let brain = r.take(size)?;
        let seed = world.settings.seed;
        let side = world.side();
        let mut kingdoms = if civ.is_empty() {
            LivingKingdoms::new(seed)
        } else {
            // Only the branded codec is accepted here. In particular, never
            // interpret a Pantheon DME4 payload as a newly seeded kingdom.
            let kingdoms = LivingKingdoms::decode_checkpoint(&civ, seed, side)?;
            if kingdoms.is_pristine() || kingdoms.civilization().tick > world.tick ||
                kingdoms.encode_checkpoint() != civ {
                return None;
            }
            kingdoms
        };
        let ecosystem = BiosphereEcosystem::decode_checkpoint(r.0, seed, side)?;
        if ecosystem.tick != world.tick { return None; }
        let mut anthropos = AnthroposEngine::new(seed, 256).ok()?;
        anthropos.import_brains_and_memories(brain).ok()?;
        // The engine's importer is intentionally tolerant; require a canonical
        // round trip here so partial restoration cannot overwrite a good session.
        if anthropos.export_brains_and_memories() != brain { return None; }
        kingdoms.refresh_territory(&world);
        let engine = TitanheartRuntime::new(seed, i32::from(side), i32::from(side), GovernorMode::AutoAdaptive).ok()?;
        Some(Self {
            world, ecosystem, kingdoms, anthropos, euphonia: EuphoniaEngine::new(), engine,
            morphos: MorphosInterpolator::new(), vfx_events: Vec::new(),
            hud: SovereignHudState { selected_power, active_category: selected_power.meta().category,
                brush, intensity, ..SovereignHudState::default() },
            day_night_enabled, eclipse_active, storm_intensity, snow_mode, camera_x, camera_y,
            tile_pitch, atlas_open: false, atlas_claims: false, painterly, season_offset, last_visual_tick: 0.0,
            marble_overlooks: Default::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::omnisphere::persistence::{decode_dme5_bundle, encode_dme5_bundle};

    #[test]
    fn living_kingdoms_reads_legacy_empty_payload_without_rewriting_it() {
        let seed = 1234;
        let mut s = ApotheosisSession::new(WorldGenSettings { seed, ..WorldGenSettings::default() }).unwrap();
        for _ in 0..3 { s.step_tick(); }
        // Reproduce the old writer after a nonzero world tick: APH1 runtime
        // and ecosystem state exist, but there was no Kingdoms payload.
        let mut bundle = decode_dme5_bundle(&s.snapshot().unwrap()).unwrap();
        assert_eq!(bundle.tick, 3);
        bundle.embedded_civ_dme4.clear();
        let original = encode_dme5_bundle(&bundle).unwrap();
        s.kingdoms = LivingKingdoms::new(seed);
        let mut reopened = ApotheosisSession::restore(&original, true).unwrap();
        assert_eq!(reopened.kingdoms.encode_checkpoint(), LivingKingdoms::new(seed).encode_checkpoint());
        assert_eq!(reopened.snapshot().unwrap(), original);

        let mut uninterrupted = s;
        reopened.step_tick();
        uninterrupted.step_tick();
        assert_eq!(reopened.snapshot(), uninterrupted.snapshot());
    }

    #[test]
    fn living_kingdoms_populated_dme5_cold_reopen_replays_next_tick() {
        use demiurge_core::living_kingdoms::Culture;

        let mut active = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        let (x, y) = (active.world.side() / 2, active.world.side() / 2);
        let tile = active.world.cell_mut(x, y).unwrap();
        tile.biome = BiomeKind::Grassland;
        tile.water = 0;
        tile.fire = 0;
        tile.lava = 0;
        tile.ash = 0;
        tile.forage = 20;
        active.kingdoms.found(&mut active.world, Culture::Human, x, y).unwrap();
        for _ in 0..3 { active.step_tick(); }
        let original = active.snapshot().unwrap();
        let bundle = decode_dme5_bundle(&original).unwrap();
        assert!(!bundle.embedded_civ_dme4.is_empty());

        let mut reopened = ApotheosisSession::restore(&original, true).unwrap();
        assert_eq!(reopened.kingdoms.encode_checkpoint(), active.kingdoms.encode_checkpoint());
        assert_eq!(reopened.snapshot().unwrap(), original);
        active.step_tick();
        reopened.step_tick();
        assert_eq!(reopened.snapshot(), active.snapshot());
    }

    #[test]
    fn living_kingdoms_rejects_corrupt_or_unrelated_civ_payload_transactionally() {
        let s = ApotheosisSession::new(WorldGenSettings::default()).unwrap();
        let original = s.snapshot().unwrap();
        let valid = s.kingdoms.encode_checkpoint();
        let mut trailing = valid.clone();
        trailing.push(0);
        for malformed in [b"DME4".to_vec(), valid[..valid.len() - 1].to_vec(), trailing, valid] {
            let mut bundle = decode_dme5_bundle(&original).unwrap();
            bundle.embedded_civ_dme4 = malformed;
            let corrupted = encode_dme5_bundle(&bundle).unwrap();
            // This is a well-formed outer bundle, not a CRC failure.
            assert!(decode_dme5_bundle(&corrupted).is_ok());
            let mut active = ApotheosisSession::restore(&original, true).unwrap();
            let result = unsafe {
                dm_apotheosis_load_dme5(&mut active, corrupted.as_ptr(), corrupted.len() as i32)
            };
            assert_eq!(result, 0);
            assert_eq!(active.snapshot().unwrap(), original);
        }
    }
}
