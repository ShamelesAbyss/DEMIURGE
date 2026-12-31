use super::*;
use demiurge_core::omnisphere::region_cache::RegionCoord;
use std::collections::BTreeSet;

const MAGIC: &[u8; 4] = b"APH1";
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
        // The core bundle's extensible session/brain payload keeps the legacy
        // civilization payload reserved for actual Pantheon saves.
        let mut runtime = Vec::with_capacity(256 + brain.len() + ecosystem.len());
        runtime.extend_from_slice(MAGIC);
        for f in [self.camera_x, self.camera_y, self.tile_pitch.clamp(24.0, 120.0), self.storm_intensity] {
            runtime.extend_from_slice(&f.to_le_bytes());
        }
        runtime.extend_from_slice(&self.world.seam_transfers.to_le_bytes());
        runtime.extend_from_slice(&[u8::from(self.day_night_enabled), u8::from(self.eclipse_active),
            u8::from(self.snow_mode), self.season_offset as u8,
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
        self.world.export_dme5(Vec::new(), runtime).ok()
    }

    pub fn restore(bytes: &[u8], painterly: bool) -> Option<Self> {
        let (mut world, civ, runtime) = OmnisphereWorld::import_dme5(bytes, RESIDENT_CAP).ok()?;
        // No implicit migration: a Pantheon payload must never be silently discarded.
        if !civ.is_empty() { return None; }
        let mut r = Reader(&runtime);
        if r.take(4)? != MAGIC { return None; }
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
        let season_offset = u64::from(boolean(r.u8()?)?);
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
        let ecosystem = BiosphereEcosystem::decode_checkpoint(r.0, seed, side)?;
        if ecosystem.tick != world.tick { return None; }
        let mut anthropos = AnthroposEngine::new(seed, 256).ok()?;
        anthropos.import_brains_and_memories(brain).ok()?;
        // The engine's importer is intentionally tolerant; require a canonical
        // round trip here so partial restoration cannot overwrite a good session.
        if anthropos.export_brains_and_memories() != brain { return None; }
        let engine = TitanheartRuntime::new(seed, i32::from(side), i32::from(side), GovernorMode::AutoAdaptive).ok()?;
        Some(Self {
            world, ecosystem, anthropos, euphonia: EuphoniaEngine::new(), engine,
            morphos: MorphosInterpolator::new(), vfx_events: Vec::new(),
            hud: SovereignHudState { selected_power, active_category: selected_power.meta().category,
                brush, intensity, ..SovereignHudState::default() },
            day_night_enabled, eclipse_active, storm_intensity, snow_mode, camera_x, camera_y,
            tile_pitch, painterly, season_offset,
        })
    }
}
