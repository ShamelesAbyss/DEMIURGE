//! BIOSPHERE — Complete 16-species living ecosystem with trophic food webs,
//! HEREDITAS trait evolution, seasonal migration, disease, extinction/recovery,
//! Species Encyclopedia, and Population Observatory.

use std::collections::VecDeque;

use crate::anthropos::{InheritedTraits, breed_traits};
use crate::cosmogenesis::BiomeKind;
use crate::engine_bridge::DeterministicRng;

mod checkpoint;
pub const SPECIES_COUNT: usize = 16;
pub const OBSERVATORY_HISTORY_LEN: usize = 64;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpeciesId {
    // Herbivores
    VeldtGrazer = 0,
    CanopyStag = 1,
    TundraElk = 2,
    // Carnivores
    DuskProwler = 3,
    CragViper = 4,
    GlacierFang = 5,
    // Omnivores
    BriarBoar = 6,
    MireBear = 7,
    // Aquatic
    ShoalGlimmer = 8,
    AbyssLeviathan = 9,
    // Birds
    GaleSwift = 10,
    SunHawk = 11,
    // Insects & Scavengers
    AmberPollinator = 12,
    AshVulture = 13,
    // Fantastical
    AetherWisp = 14,
    EmberDrake = 15,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrophicClass {
    Herbivore = 0,
    Carnivore = 1,
    Omnivore = 2,
    Pollinator = 3,
    Scavenger = 4,
    Mystic = 5,
}

#[derive(Clone, Copy, Debug)]
pub struct SpeciesDescriptor {
    pub id: SpeciesId,
    pub name: &'static str,
    pub trophic: TrophicClass,
    pub is_aquatic: bool,
    pub is_flying: bool,
    pub max_age: u16,
    pub repro_energy: u16,
    pub speed_base: u16,
    pub ideal_temp_min: u8,
    pub ideal_temp_max: u8,
    pub summary: &'static str,
}

pub const SPECIES_CATALOG: [SpeciesDescriptor; SPECIES_COUNT] = [
    SpeciesDescriptor { id: SpeciesId::VeldtGrazer, name: "Veldt Grazer", trophic: TrophicClass::Herbivore, is_aquatic: false, is_flying: false, max_age: 260, repro_energy: 80, speed_base: 520, ideal_temp_min: 90, ideal_temp_max: 190, summary: "Herd browser of sunlit meadows and grasslands." },
    SpeciesDescriptor { id: SpeciesId::CanopyStag, name: "Canopy Stag", trophic: TrophicClass::Herbivore, is_aquatic: false, is_flying: false, max_age: 300, repro_energy: 85, speed_base: 620, ideal_temp_min: 80, ideal_temp_max: 185, summary: "Swift antlered guardian of temperate forests." },
    SpeciesDescriptor { id: SpeciesId::TundraElk, name: "Tundra Elk", trophic: TrophicClass::Herbivore, is_aquatic: false, is_flying: false, max_age: 290, repro_energy: 88, speed_base: 490, ideal_temp_min: 10, ideal_temp_max: 115, summary: "Cold-forged migratory grazer of snowy ridges." },
    SpeciesDescriptor { id: SpeciesId::DuskProwler, name: "Dusk Prowler", trophic: TrophicClass::Carnivore, is_aquatic: false, is_flying: false, max_age: 220, repro_energy: 95, speed_base: 680, ideal_temp_min: 85, ideal_temp_max: 195, summary: "Pack stalker balancing grassland herbivore herds." },
    SpeciesDescriptor { id: SpeciesId::CragViper, name: "Crag Viper", trophic: TrophicClass::Carnivore, is_aquatic: false, is_flying: false, max_age: 190, repro_energy: 72, speed_base: 580, ideal_temp_min: 120, ideal_temp_max: 245, summary: "Venomous ambusher of deserts and rocky crags." },
    SpeciesDescriptor { id: SpeciesId::GlacierFang, name: "Glacier Fang", trophic: TrophicClass::Carnivore, is_aquatic: false, is_flying: false, max_age: 250, repro_energy: 105, speed_base: 660, ideal_temp_min: 0, ideal_temp_max: 105, summary: "Apex white hunter of frozen lakes and peaks." },
    SpeciesDescriptor { id: SpeciesId::BriarBoar, name: "Briar Boar", trophic: TrophicClass::Omnivore, is_aquatic: false, is_flying: false, max_age: 240, repro_energy: 78, speed_base: 510, ideal_temp_min: 70, ideal_temp_max: 200, summary: "Hardy root-forager thriving in forest and marsh." },
    SpeciesDescriptor { id: SpeciesId::MireBear, name: "Mire Bear", trophic: TrophicClass::Omnivore, is_aquatic: false, is_flying: false, max_age: 340, repro_energy: 115, speed_base: 470, ideal_temp_min: 55, ideal_temp_max: 185, summary: "Territorial omnivore patrolling wetlands and woods." },
    SpeciesDescriptor { id: SpeciesId::ShoalGlimmer, name: "Shoal Glimmer", trophic: TrophicClass::Herbivore, is_aquatic: true, is_flying: false, max_age: 160, repro_energy: 60, speed_base: 600, ideal_temp_min: 60, ideal_temp_max: 220, summary: "Iridescent schooling fish feeding coastal villages." },
    SpeciesDescriptor { id: SpeciesId::AbyssLeviathan, name: "Abyss Leviathan", trophic: TrophicClass::Carnivore, is_aquatic: true, is_flying: false, max_age: 600, repro_energy: 180, speed_base: 440, ideal_temp_min: 20, ideal_temp_max: 200, summary: "Ancient deep-sea sovereign of the outer oceans." },
    SpeciesDescriptor { id: SpeciesId::GaleSwift, name: "Gale Swift", trophic: TrophicClass::Omnivore, is_aquatic: false, is_flying: true, max_age: 180, repro_energy: 65, speed_base: 840, ideal_temp_min: 40, ideal_temp_max: 220, summary: "High-altitude courier bird riding seasonal winds." },
    SpeciesDescriptor { id: SpeciesId::SunHawk, name: "Sun Hawk", trophic: TrophicClass::Carnivore, is_aquatic: false, is_flying: true, max_age: 260, repro_energy: 92, speed_base: 890, ideal_temp_min: 70, ideal_temp_max: 235, summary: "Solar raptor circling cliffs, plains, and farms." },
    SpeciesDescriptor { id: SpeciesId::AmberPollinator, name: "Amber Pollinator", trophic: TrophicClass::Pollinator, is_aquatic: false, is_flying: true, max_age: 90, repro_energy: 42, speed_base: 720, ideal_temp_min: 95, ideal_temp_max: 215, summary: "Golden insect swarm renewing meadows and crops." },
    SpeciesDescriptor { id: SpeciesId::AshVulture, name: "Ash Vulture", trophic: TrophicClass::Scavenger, is_aquatic: false, is_flying: true, max_age: 240, repro_energy: 74, speed_base: 760, ideal_temp_min: 100, ideal_temp_max: 255, summary: "Carrion cleanser curbing disease near volcanic ash." },
    SpeciesDescriptor { id: SpeciesId::AetherWisp, name: "Aether Wisp", trophic: TrophicClass::Mystic, is_aquatic: false, is_flying: true, max_age: 500, repro_energy: 110, speed_base: 700, ideal_temp_min: 0, ideal_temp_max: 255, summary: "Luminous spirit born in Aether Groves and sanctuaries." },
    SpeciesDescriptor { id: SpeciesId::EmberDrake, name: "Ember Drake", trophic: TrophicClass::Mystic, is_aquatic: false, is_flying: true, max_age: 580, repro_energy: 165, speed_base: 780, ideal_temp_min: 145, ideal_temp_max: 255, summary: "Winged cinder beast nesting above volcanic rifts." },
];

impl SpeciesId {
    pub const ALL: [Self; SPECIES_COUNT] = [
        Self::VeldtGrazer, Self::CanopyStag, Self::TundraElk,
        Self::DuskProwler, Self::CragViper, Self::GlacierFang,
        Self::BriarBoar, Self::MireBear,
        Self::ShoalGlimmer, Self::AbyssLeviathan,
        Self::GaleSwift, Self::SunHawk,
        Self::AmberPollinator, Self::AshVulture,
        Self::AetherWisp, Self::EmberDrake,
    ];

    pub const fn descriptor(self) -> &'static SpeciesDescriptor {
        &SPECIES_CATALOG[self as usize]
    }

    pub const fn from_u8(v: u8) -> Option<Self> {
        if (v as usize) < SPECIES_COUNT {
            Some(Self::ALL[v as usize])
        } else {
            None
        }
    }

    pub const fn preferred_for_biome(biome: BiomeKind) -> Self {
        match biome {
            BiomeKind::DeepOcean => Self::AbyssLeviathan,
            BiomeKind::Shallows => Self::ShoalGlimmer,
            BiomeKind::Beach => Self::GaleSwift,
            BiomeKind::Grassland => Self::VeldtGrazer,
            BiomeKind::FlowerMeadow => Self::AmberPollinator,
            BiomeKind::TemperateForest => Self::CanopyStag,
            BiomeKind::DenseJungle => Self::BriarBoar,
            BiomeKind::Marshland => Self::MireBear,
            BiomeKind::Desert => Self::CragViper,
            BiomeKind::RockyFoothills => Self::SunHawk,
            BiomeKind::Mountain => Self::GaleSwift,
            BiomeKind::SnowPeak => Self::TundraElk,
            BiomeKind::FrozenLake => Self::GlacierFang,
            BiomeKind::VolcanicWasteland => Self::EmberDrake,
            BiomeKind::AetherGrove => Self::AetherWisp,
            BiomeKind::CrystalSteppe => Self::SunHawk,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureAnim {
    Idle,
    Walk,
    Run,
    Eat,
    Sleep,
    Swim,
    Fly,
    Attack,
    Flee,
    Death,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Creature {
    pub id: u64,
    pub species: SpeciesId,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing_x: i8, // -1 left, 1 right
    pub age: u16,
    pub energy: u16,
    pub health: u8,
    pub diseased: bool,
    pub traits: InheritedTraits,
    pub anim: CreatureAnim,
    pub anim_phase: u8,
}

#[derive(Clone, Debug, Default)]
pub struct SpeciesStats {
    pub alive: u32,
    pub total_births: u64,
    pub total_deaths: u64,
    pub extinctions: u32,
    pub mean_speed: u16,
    pub mean_cold_tol: u16,
    pub history: VecDeque<u32>,
}

/// Complete ecosystem runtime + Population Observatory.
pub struct BiosphereEcosystem {
    pub seed: u64,
    pub tick: u64,
    pub world_side: u16,
    pub creatures: Vec<Creature>,
    pub stats: [SpeciesStats; SPECIES_COUNT],
    pub max_creatures: usize,
    next_id: u64,
    birth_ordinal: u64,
    rng: DeterministicRng,
    pub pollination_events: u64,
    pub predation_events: u64,
    pub scavenged_events: u64,
}

impl BiosphereEcosystem {
    pub fn new(seed: u64, world_side: u16, max_creatures: usize) -> Self {
        Self {
            seed,
            tick: 0,
            world_side: world_side.max(64),
            creatures: Vec::new(),
            stats: core::array::from_fn(|_| SpeciesStats::default()),
            max_creatures: max_creatures.clamp(32, 4096),
            next_id: 1,
            birth_ordinal: 1,
            rng: DeterministicRng::new(seed ^ 0xB105_FEAE),
            pollination_events: 0,
            predation_events: 0,
            scavenged_events: 0,
        }
    }

    pub fn spawn(&mut self, species: SpeciesId, x: f32, y: f32, traits: Option<InheritedTraits>) -> Option<u64> {
        if self.creatures.len() >= self.max_creatures {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        let desc = species.descriptor();
        let base_traits = traits.unwrap_or([desc.speed_base, 500, 500, 550, 500, 500]);
        let anim = if desc.is_flying {
            CreatureAnim::Fly
        } else if desc.is_aquatic {
            CreatureAnim::Swim
        } else {
            CreatureAnim::Idle
        };
        self.creatures.push(Creature {
            id,
            species,
            x: x.clamp(1.0, (self.world_side - 2) as f32),
            y: y.clamp(1.0, (self.world_side - 2) as f32),
            vx: 0.0,
            vy: 0.0,
            facing_x: 1,
            age: 0,
            energy: desc.repro_energy / 2 + 15,
            health: 100,
            diseased: false,
            traits: base_traits,
            anim,
            anim_phase: (id & 7) as u8,
        });
        self.stats[species as usize].alive += 1;
        Some(id)
    }

    /// Populate a starter balanced food web around an area.
    pub fn seed_starter_biome(&mut self, cx: f32, cy: f32, spread: f32, density: u8) {
        let count_scale = (usize::from(density) / 18).clamp(1, 5);
        for &sp in &SpeciesId::ALL {
            let n = if matches!(sp.descriptor().trophic, TrophicClass::Mystic) {
                1
            } else if matches!(sp.descriptor().trophic, TrophicClass::Carnivore) {
                count_scale.min(2)
            } else {
                count_scale * 2
            };
            for _ in 0..n {
                let ox = self.rng.next_signed_f32() * spread;
                let oy = self.rng.next_signed_f32() * spread;
                let _ = self.spawn(sp, cx + ox, cy + oy, None);
            }
        }
    }

    /// Advance one full ecosystem tick (foraging, pollination, predation, scavenging,
    /// disease, aging, reproduction with HEREDITAS traits, and Observatory sampling).
    pub fn step_tick(&mut self, season_temp_shift: i16) {
        self.step_tick_inner(season_temp_shift, None);
    }

    pub fn step_tick_with_habitat(
        &mut self, season_temp_shift: i16, habitat: &mut crate::realm_habitat::RealmHabitat<'_>,
    ) {
        self.step_tick_inner(season_temp_shift, Some(habitat));
    }

    fn step_tick_inner(
        &mut self, season_temp_shift: i16,
        mut habitat: Option<&mut crate::realm_habitat::RealmHabitat<'_>>,
    ) {
        self.tick = self.tick.wrapping_add(1);
        let max_coord = (self.world_side - 2) as f32;
        let len = self.creatures.len();

        // Movement, aging, metabolism, disease
        let mut newborns: Vec<(SpeciesId, f32, f32, InheritedTraits)> = Vec::new();
        let mut killed_indices: Vec<usize> = Vec::new();
        let mut dead_this_tick = habitat.is_some().then(|| vec![false; len]);

        for i in 0..len {
            let origin = (self.creatures[i].x, self.creatures[i].y);
            if habitat.as_ref().is_some_and(|h| !h.locally_simulated(origin)) { continue; }
            let species = self.creatures[i].species;
            let desc = species.descriptor();
            self.creatures[i].age = self.creatures[i].age.saturating_add(1);
            self.creatures[i].anim_phase = self.creatures[i].anim_phase.wrapping_add(1);

            let speed = 0.08 + (f32::from(self.creatures[i].traits[0]) / 1000.0) * 0.24;
            let dx = self.rng.next_signed_f32() * speed;
            let dy = self.rng.next_signed_f32() * speed;
            // Seasonal gentle migration bias
            let mig_y = if matches!(self.creatures[i].species, SpeciesId::TundraElk | SpeciesId::GaleSwift) {
                (season_temp_shift as f32) * 0.002
            } else {
                0.0
            };
            let proposed = ((origin.0 + dx).clamp(1.0, max_coord), (origin.1 + dy + mig_y).clamp(1.0, max_coord));
            let pos = habitat.as_ref().map_or(proposed, |h| h.route(species, origin, proposed, season_temp_shift));
            let (vx,vy) = if habitat.is_some() { (pos.0 - origin.0,pos.1 - origin.1) } else { (dx,dy+mig_y) };
            self.creatures[i].vx = vx;
            self.creatures[i].vy = vy;
            self.creatures[i].x = pos.0;
            self.creatures[i].y = pos.1;
            if vx.abs() > 0.02 {
                self.creatures[i].facing_x = if vx >= 0.0 { 1 } else { -1 };
            }

            // Metabolic tick
            let cost = if desc.trophic == TrophicClass::Carnivore { 2 } else { 1 };
            self.creatures[i].energy = self.creatures[i].energy.saturating_sub(cost);

            // Ambient resource gain for herbivores / pollinators / omnivores / mystics
            match desc.trophic {
                TrophicClass::Herbivore | TrophicClass::Omnivore => {
                    let food = if self.rng.next_bounded(3) == 0 {
                        habitat.as_mut().map_or(5, |h| h.feed(species, pos, season_temp_shift))
                    } else { 0 };
                    if food > 0 {
                        self.creatures[i].energy = self.creatures[i].energy.saturating_add(food);
                        self.creatures[i].anim = CreatureAnim::Eat;
                    } else if desc.is_aquatic {
                        self.creatures[i].anim = CreatureAnim::Swim;
                    } else if desc.is_flying {
                        self.creatures[i].anim = CreatureAnim::Fly;
                    } else {
                        self.creatures[i].anim = CreatureAnim::Walk;
                    }
                }
                TrophicClass::Pollinator => {
                    let food = habitat.as_mut().map_or(3, |h| h.feed(species, pos, season_temp_shift));
                    self.creatures[i].energy = self.creatures[i].energy.saturating_add(food);
                    self.creatures[i].anim = CreatureAnim::Fly;
                    if food > 0 { self.pollination_events = self.pollination_events.saturating_add(1); }
                }
                TrophicClass::Scavenger => {
                    self.creatures[i].energy = self.creatures[i].energy.saturating_add(3);
                    self.creatures[i].anim = CreatureAnim::Fly;
                    if self.creatures[i].diseased {
                        self.creatures[i].diseased = false;
                    }
                    self.scavenged_events = self.scavenged_events.saturating_add(1);
                }
                TrophicClass::Mystic => {
                    let food = habitat.as_mut().map_or(4, |h| h.feed(species, pos, season_temp_shift));
                    self.creatures[i].energy = self.creatures[i].energy.saturating_add(food);
                    self.creatures[i].anim = CreatureAnim::Fly;
                }
                TrophicClass::Carnivore => {
                    self.creatures[i].anim = if desc.is_flying {
                        CreatureAnim::Fly
                    } else if desc.is_aquatic {
                        CreatureAnim::Swim
                    } else {
                        CreatureAnim::Run
                    };
                }
            }

            if self.creatures[i].diseased {
                self.creatures[i].health = self.creatures[i].health.saturating_sub(2);
            } else if self.creatures[i].energy == 0 {
                self.creatures[i].health = self.creatures[i].health.saturating_sub(5);
            } else if self.creatures[i].health < 100 && self.tick % 4 == 0 {
                self.creatures[i].health += 1;
            }

            if self.creatures[i].age >= desc.max_age || self.creatures[i].health == 0 {
                killed_indices.push(i);
                if let Some(dead) = &mut dead_this_tick { dead[i] = true; }
                continue;
            }

            // Reproduction with HEREDITAS trait recombination
            let candidate_child = (pos.0 + 0.5, pos.1 + 0.5);
            let child_pos = habitat.as_ref().map_or(candidate_child, |h| {
                if h.breeding_ok(species, candidate_child, season_temp_shift) { candidate_child } else { pos }
            });
            if self.creatures[i].energy >= desc.repro_energy
                && self.creatures.len() + newborns.len() < self.max_creatures
                && habitat.as_ref().is_none_or(|h| h.breeding_ok(species, child_pos, season_temp_shift))
                && self.rng.next_bounded(10) == 0
            {
                let child_traits = breed_traits(
                    self.seed,
                    self.birth_ordinal,
                    self.creatures[i].traits,
                    self.creatures[i].traits,
                );
                self.birth_ordinal += 1;
                self.creatures[i].energy /= 2;
                newborns.push((
                    self.creatures[i].species,
                    child_pos.0,
                    child_pos.1,
                    child_traits,
                ));
            }
        }

        // Bounded pairwise predation pass (carnivores eat nearby smaller prey)
        let mut pred_budget = 16usize;
        for i in 0..len {
            if pred_budget == 0 {
                break;
            }
            if self.creatures[i].species.descriptor().trophic != TrophicClass::Carnivore {
                continue;
            }
            if self.creatures[i].energy >= self.creatures[i].species.descriptor().repro_energy {
                continue;
            }
            let (px, py) = (self.creatures[i].x, self.creatures[i].y);
            if habitat.as_ref().is_some_and(|h|
                !h.locally_simulated((px,py)) || dead_this_tick.as_ref().is_some_and(|dead| dead[i])) { continue; }
            for j in 0..len {
                if i == j || dead_this_tick.as_ref().is_some_and(|dead| dead[j]) {
                    continue;
                }
                if !matches!(
                    self.creatures[j].species.descriptor().trophic,
                    TrophicClass::Herbivore | TrophicClass::Omnivore
                ) {
                    continue;
                }
                let dx = self.creatures[j].x - px;
                let dy = self.creatures[j].y - py;
                if dx * dx + dy * dy <= 4.0 && habitat.as_ref().is_none_or(|h|
                    h.can_reach_prey(self.creatures[i].species, (px,py), (self.creatures[j].x,self.creatures[j].y))
                ) {
                    self.creatures[i].energy = self.creatures[i].energy.saturating_add(45);
                    self.creatures[i].anim = CreatureAnim::Attack;
                    killed_indices.push(j);
                    if let Some(dead) = &mut dead_this_tick { dead[j] = true; }
                    self.predation_events = self.predation_events.saturating_add(1);
                    pred_budget -= 1;
                    break;
                }
            }
        }

        killed_indices.sort_unstable();
        killed_indices.dedup();
        for idx in killed_indices.into_iter().rev() {
            let dead = self.creatures.swap_remove(idx);
            let s = &mut self.stats[dead.species as usize];
            s.alive = s.alive.saturating_sub(1);
            s.total_deaths = s.total_deaths.saturating_add(1);
            if s.alive == 0 {
                s.extinctions = s.extinctions.saturating_add(1);
            }
        }

        for (sp, x, y, tr) in newborns {
            if self.spawn(sp, x, y, Some(tr)).is_some() {
                self.stats[sp as usize].total_births =
                    self.stats[sp as usize].total_births.saturating_add(1);
            }
        }

        // Refresh Population Observatory averages every 4 ticks
        if self.tick % 4 == 0 {
            let mut spd_sum = [0u64; SPECIES_COUNT];
            let mut cold_sum = [0u64; SPECIES_COUNT];
            let mut cnt = [0u32; SPECIES_COUNT];
            for c in &self.creatures {
                let k = c.species as usize;
                spd_sum[k] += u64::from(c.traits[0]);
                cold_sum[k] += u64::from(c.traits[1]);
                cnt[k] += 1;
            }
            for k in 0..SPECIES_COUNT {
                let st = &mut self.stats[k];
                st.alive = cnt[k];
                if cnt[k] > 0 {
                    st.mean_speed = (spd_sum[k] / u64::from(cnt[k])) as u16;
                    st.mean_cold_tol = (cold_sum[k] / u64::from(cnt[k])) as u16;
                }
                if st.history.len() >= OBSERVATORY_HISTORY_LEN {
                    st.history.pop_front();
                }
                st.history.push_back(cnt[k]);
            }
        }
    }

    pub fn alive_total(&self) -> usize {
        self.creatures.len()
    }
}
