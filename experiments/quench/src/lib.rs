//! A closed, nonpersistent DEMIURGE experiment driven by EIDOLITH Living Terrain.
use eidolith::{
    worldforge::cosmogenesis::materials::CosmoMatter,
    living_terrain::{FLUID_FULL, LivingCell, LivingStepStats, LivingTerrainWorld2D},
};

pub const SIDE: usize = 16;
pub const MAX_ACTIONS: usize = 192;
pub const MAX_STEPS: u16 = 128;
pub const WATER_PORT: (i32, i32) = (6, 9);
pub const LAVA_PORT: (i32, i32) = (7, 9);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PourWater,
    PourLava(LavaCharge),
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LavaCharge {
    Low,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChamberError {
    ActionLimit,
    StepLimit,
    PortOccupied,
}

pub struct Chamber {
    world: LivingTerrainWorld2D,
    steps: u16,
    history: Vec<Action>,
}

impl Chamber {
    /// Start with a closed stone box and a protected hearth below the ports.
    pub fn new() -> Self {
        let mut world = LivingTerrainWorld2D::new(1);
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                let edge = x == 0 || y == 0 || x == SIDE as i32 - 1 || y == SIDE as i32 - 1;
                let hearth = y == 10 && (5..=8).contains(&x);
                if edge || hearth {
                    world.set_matter(x, y, CosmoMatter::Stone, true);
                }
            }
        }
        Self {
            world,
            steps: 0,
            history: Vec::with_capacity(MAX_ACTIONS),
        }
    }

    pub fn steps(&self) -> u16 {
        self.steps
    }

    pub fn history(&self) -> &[Action] {
        &self.history
    }

    pub fn contents(&self) -> [LivingCell; SIDE * SIDE] {
        std::array::from_fn(|i| self.world.get((i % SIDE) as i32, (i / SIDE) as i32))
    }

    pub fn loaded_chunks(&self) -> usize {
        self.world.loaded_chunks()
    }

    /// Apply an action atomically. Only Step advances any simulated time.
    pub fn apply(&mut self, action: Action) -> Result<Option<LivingStepStats>, ChamberError> {
        if self.history.len() >= MAX_ACTIONS {
            return Err(ChamberError::ActionLimit);
        }

        let report = match action {
            Action::Step if self.steps >= MAX_STEPS => return Err(ChamberError::StepLimit),
            Action::Step => {
                self.steps += 1;
                Some(self.world.step())
            }
            Action::PourWater => {
                self.pour(WATER_PORT, CosmoMatter::Water, FLUID_FULL / 2)?;
                None
            }
            Action::PourLava(charge) => {
                let volume = match charge {
                    LavaCharge::Low => FLUID_FULL / 4,
                    LavaCharge::Full => FLUID_FULL,
                };
                self.pour(LAVA_PORT, CosmoMatter::Lava, volume)?;
                None
            }
        };
        self.history.push(action);
        Ok(report)
    }

    fn pour(
        &mut self,
        (x, y): (i32, i32),
        matter: CosmoMatter,
        volume: u16,
    ) -> Result<(), ChamberError> {
        if self.world.get(x, y).matter != CosmoMatter::Air {
            return Err(ChamberError::PortOccupied);
        }
        let mut cell = LivingCell::from_matter(matter);
        cell.fluid_amount = volume;
        self.world.set_cell(x, y, cell);
        Ok(())
    }

    /// Rebuild the experiment from a bounded in-memory trace, including the
    /// engine's internal scheduler state. This is not an ELT1 snapshot.
    pub fn replay(trace: &[Action]) -> Result<Self, ChamberError> {
        if trace.len() > MAX_ACTIONS {
            return Err(ChamberError::ActionLimit);
        }
        let mut chamber = Self::new();
        for &action in trace {
            chamber.apply(action)?;
        }
        Ok(chamber)
    }
}

impl Default for Chamber {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(chamber: &Chamber, (x, y): (i32, i32)) -> LivingCell {
        chamber.contents()[y as usize * SIDE + x as usize]
    }

    #[test]
    fn real_pair_quenches_and_yields_steam_but_each_fluid_alone_does_not() {
        for (charge, solid) in [
            (LavaCharge::Low, CosmoMatter::Stone),
            (LavaCharge::Full, CosmoMatter::Obsidian),
        ] {
            for (water, lava) in [(true, false), (false, true), (true, true)] {
                let mut chamber = Chamber::new();
                if water {
                    assert!(chamber.apply(Action::PourWater).unwrap().is_none());
                }
                if lava {
                    assert!(chamber.apply(Action::PourLava(charge)).unwrap().is_none());
                }
                assert_eq!(chamber.steps(), 0);
                let stats = chamber.apply(Action::Step).unwrap().unwrap();
                let reacted = water && lava;
                assert_eq!(stats.reactions, u32::from(reacted));
                let cells = chamber.contents();
                assert_eq!(cells.iter().any(|c| c.matter == CosmoMatter::Steam), reacted);
                if reacted {
                    assert_eq!(at(&chamber, LAVA_PORT).matter, solid);
                    assert_eq!(at(&chamber, LAVA_PORT).fluid_amount, 0);
                }
            }
        }
    }

    #[test]
    fn mid_trace_replay_preserves_next_127_steps_exactly() {
        let mut original =
            Chamber::replay(&[Action::PourWater, Action::PourLava(LavaCharge::Full), Action::Step])
                .unwrap();
        let mut replay = Chamber::replay(original.history()).unwrap();
        for _ in 1..MAX_STEPS {
            original.apply(Action::Step).unwrap();
            replay.apply(Action::Step).unwrap();
            assert_eq!(original.contents(), replay.contents());
            assert_eq!(original.loaded_chunks(), 1);
            assert_eq!(replay.loaded_chunks(), 1);
        }
        let before = original.contents();
        let len = original.history().len();
        assert!(matches!(original.apply(Action::Step), Err(ChamberError::StepLimit)));
        assert_eq!(original.contents(), before);
        assert_eq!(original.history().len(), len);
    }

    #[test]
    fn large_trace_and_occupied_port_rejected_without_mutation() {
        assert!(matches!(
            Chamber::replay(&[Action::Step; MAX_ACTIONS + 1]),
            Err(ChamberError::ActionLimit)
        ));
        let mut chamber = Chamber::replay(&[Action::PourWater]).unwrap();
        let before = chamber.contents();
        assert!(matches!(chamber.apply(Action::PourWater), Err(ChamberError::PortOccupied)));
        assert_eq!(chamber.contents(), before);
        assert_eq!(chamber.history(), &[Action::PourWater]);
        assert_eq!(chamber.steps(), 0);
    }
}
