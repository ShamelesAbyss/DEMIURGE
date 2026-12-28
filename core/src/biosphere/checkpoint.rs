//! Bounded, deterministic ecosystem state embedded inside an Apotheosis DME5 bundle.
//! It is validated in full before the caller replaces a running session.

use super::*;
use std::collections::BTreeSet;

const MAGIC: &[u8; 4] = b"BSP1";

pub(crate) struct Reader<'a>(pub &'a [u8]);
impl<'a> Reader<'a> {
    pub fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (value, remainder) = self.0.split_at_checked(len)?;
        self.0 = remainder;
        Some(value)
    }
    pub fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    pub fn u16(&mut self) -> Option<u16> { Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?)) }
    pub fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    pub fn u64(&mut self) -> Option<u64> { Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?)) }
    pub fn f32(&mut self) -> Option<f32> {
        let f = f32::from_bits(self.u32()?);
        f.is_finite().then_some(f)
    }
}

impl BiosphereEcosystem {
    pub fn encode_checkpoint(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(80 + self.creatures.len() * 44 + 4700);
        out.extend_from_slice(MAGIC);
        for v in [self.seed, self.tick, self.next_id, self.birth_ordinal, self.rng.state(),
            self.pollination_events, self.predation_events, self.scavenged_events] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in [self.world_side, self.max_creatures as u16, self.creatures.len() as u16] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for c in &self.creatures {
            out.extend_from_slice(&c.id.to_le_bytes());
            for v in [c.x, c.y, c.vx, c.vy] { out.extend_from_slice(&v.to_le_bytes()); }
            out.extend_from_slice(&[c.species as u8, c.facing_x as u8, c.health,
                u8::from(c.diseased), c.anim as u8, c.anim_phase]);
            for v in [c.age, c.energy].into_iter().chain(c.traits) {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        for s in &self.stats {
            out.extend_from_slice(&s.alive.to_le_bytes());
            out.extend_from_slice(&s.total_births.to_le_bytes());
            out.extend_from_slice(&s.total_deaths.to_le_bytes());
            out.extend_from_slice(&s.extinctions.to_le_bytes());
            out.extend_from_slice(&s.mean_speed.to_le_bytes());
            out.extend_from_slice(&s.mean_cold_tol.to_le_bytes());
            out.push(s.history.len() as u8);
            for v in &s.history { out.extend_from_slice(&v.to_le_bytes()); }
        }
        out
    }

    pub fn decode_checkpoint(bytes: &[u8], seed: u64, side: u16) -> Option<Self> {
        let mut r = Reader(bytes);
        if r.take(4)? != MAGIC || r.u64()? != seed { return None; }
        let tick = r.u64()?;
        let next_id = r.u64()?;
        let birth_ordinal = r.u64()?;
        let rng = DeterministicRng::new(r.u64()?);
        let pollination_events = r.u64()?;
        let predation_events = r.u64()?;
        let scavenged_events = r.u64()?;
        let world_side = r.u16()?;
        let max_creatures = usize::from(r.u16()?);
        let count = usize::from(r.u16()?);
        if world_side != side || !(256..=8192).contains(&side) ||
            !(32..=4096).contains(&max_creatures) || count > max_creatures ||
            next_id == 0 || next_id == u64::MAX || birth_ordinal == 0 {
            return None;
        }

        let mut ids = BTreeSet::new();
        let mut observed = [0u32; SPECIES_COUNT];
        let mut creatures = Vec::with_capacity(count);
        for _ in 0..count {
            let id = r.u64()?;
            if id == 0 || id >= next_id || !ids.insert(id) { return None; }
            let (x, y, vx, vy) = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
            let map = 0.0..f32::from(side);
            if !map.contains(&x) || !map.contains(&y) { return None; }
            let species = SpeciesId::from_u8(r.u8()?)?;
            let facing_x = r.u8()? as i8;
            if ![-1, 1].contains(&facing_x) { return None; }
            let health = r.u8()?;
            let diseased = match r.u8()? { 0 => false, 1 => true, _ => return None };
            let anim = match r.u8()? {
                0 => CreatureAnim::Idle, 1 => CreatureAnim::Walk, 2 => CreatureAnim::Run,
                3 => CreatureAnim::Eat, 4 => CreatureAnim::Sleep, 5 => CreatureAnim::Swim,
                6 => CreatureAnim::Fly, 7 => CreatureAnim::Attack, 8 => CreatureAnim::Flee,
                9 => CreatureAnim::Death, _ => return None,
            };
            let (anim_phase, age, energy) = (r.u8()?, r.u16()?, r.u16()?);
            let mut traits = [0u16; 6];
            for v in &mut traits { *v = r.u16()?; }
            observed[species as usize] += 1;
            creatures.push(Creature { id, species, x, y, vx, vy, facing_x, age, energy,
                health, diseased, traits, anim, anim_phase });
        }

        let mut stats = core::array::from_fn(|_| SpeciesStats::default());
        for (i, s) in stats.iter_mut().enumerate() {
            s.alive = r.u32()?;
            if s.alive != observed[i] { return None; }
            s.total_births = r.u64()?;
            s.total_deaths = r.u64()?;
            s.extinctions = r.u32()?;
            s.mean_speed = r.u16()?;
            s.mean_cold_tol = r.u16()?;
            let count = usize::from(r.u8()?);
            if count > OBSERVATORY_HISTORY_LEN { return None; }
            for _ in 0..count { s.history.push_back(r.u32()?); }
        }
        if !r.0.is_empty() { return None; }
        Some(Self { seed, tick, world_side, creatures, stats, max_creatures, next_id,
            birth_ordinal, rng, pollination_events, predation_events, scavenged_events })
    }
}
