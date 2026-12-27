//! A small deterministic wildlife experiment. This is independent of Android,
//! rendering and wire formats. All coordinates are local to one active patch.

pub const MAX_SIDE: u16 = 32;
pub const MAX_ANIMALS: usize = 256;
pub const MAX_FORAGE: u16 = 255;
pub const MAX_ENERGY: u16 = 100;
pub const ENERGY_PER_FORAGE: u16 = 3;
pub const GRAZE_LIMIT: u16 = 4;
pub const HUNT_GAIN_LIMIT: u16 = 18;
const VACANT: u16 = u16::MAX;
const SENSE_RADIUS: u16 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Grazer,
    Predator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnimalId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animal {
    pub id: AnimalId,
    pub species: Species,
    pub x: u16,
    pub y: u16,
    pub energy: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnError {
    OutOfBounds,
    Impassable,
    Occupied,
    InvalidEnergy,
    AtCapacity,
    IdExhausted,
}

/// Amounts for one completed tick. Habitat/spawn edits are not part of the
/// tick ledger. Predation transfers only some of the killed prey's remaining
/// energy; the untransferred remainder leaves tracked wildlife.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WildlifeTick {
    pub tick: u64,
    pub animals_before: usize,
    pub animals_after: usize,
    pub energy_before: u64,
    pub energy_after: u64,
    pub metabolism: u64,
    pub grazing_energy: u64,
    pub prey_energy_removed: u64,
    pub predator_energy: u64,
    pub forage_before: u64,
    pub forage_after: u64,
    /// Wildlife forage credited by eligible habitat, never lab fuel or camp supplies.
    pub forage_grown: u64,
    pub forage_eaten: u64,
    pub moved: u16,
    pub starved: u16,
    pub kills: u16,
}

/// Logical state only, in stable ID order. Save envelopes can use this type
/// without serializing the grid's scratch buffers or tying it to terrain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildlifeCheckpoint {
    pub width: u16,
    pub height: u16,
    pub seed: u64,
    pub tick: u64,
    pub next_id: u64,
    pub forage: Vec<u16>,
    pub animals: Vec<Animal>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WildlifeCheckpointError {
    InvalidDimensions,
    InvalidForage,
    AtCapacity,
    InvalidId,
    InvalidEnergy,
    OutOfBounds,
    DuplicateOccupancy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WildlifeGrid {
    width: u16,
    height: u16,
    seed: u64,
    tick: u64,
    next_id: u64,
    forage: Vec<u16>,
    animals: Vec<Animal>,
    /// Dense per-cell occupant index; rebuilt when stable-ID animals compact.
    occupancy: Vec<u16>,
    passable: Vec<bool>,
}

impl WildlifeGrid {
    pub fn new(seed: u64, width: u16, height: u16, forage: Vec<u16>) -> Option<Self> {
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return None;
        }
        let area = usize::from(width) * usize::from(height);
        if forage.len() != area || forage.iter().any(|amount| *amount > MAX_FORAGE) {
            return None;
        }
        Some(Self {
            width,
            height,
            seed,
            tick: 0,
            next_id: 1,
            forage,
            animals: Vec::with_capacity(area.min(MAX_ANIMALS)),
            occupancy: vec![VACANT; area],
            passable: vec![false; area],
        })
    }

    pub fn checkpoint(&self) -> WildlifeCheckpoint {
        WildlifeCheckpoint {
            width: self.width,
            height: self.height,
            seed: self.seed,
            tick: self.tick,
            next_id: self.next_id,
            forage: self.forage.clone(),
            animals: self.animals.clone(),
        }
    }

    /// Validate all logical state and rebuild occupancy before publishing a
    /// grid. The next step samples every passability cell from the live
    /// terrain; a creature can legitimately occupy a recently flooded cell.
    pub fn from_checkpoint(state: WildlifeCheckpoint) -> Result<Self, WildlifeCheckpointError> {
        use WildlifeCheckpointError::*;
        if !(1..=MAX_SIDE).contains(&state.width) || !(1..=MAX_SIDE).contains(&state.height) {
            return Err(InvalidDimensions);
        }
        let area = usize::from(state.width) * usize::from(state.height);
        if state.animals.len() > MAX_ANIMALS.min(area) {
            return Err(AtCapacity);
        }
        if state.next_id == 0 {
            return Err(InvalidId);
        }
        let mut grid = Self::new(state.seed, state.width, state.height, state.forage)
            .ok_or(InvalidForage)?;
        let mut previous = 0;
        for animal in state.animals {
            if animal.id.0 <= previous || animal.id.0 >= state.next_id {
                return Err(InvalidId);
            }
            if !(1..=MAX_ENERGY).contains(&animal.energy) {
                return Err(InvalidEnergy);
            }
            let cell = grid.index(animal.x, animal.y).ok_or(OutOfBounds)?;
            if grid.occupancy[cell] != VACANT {
                return Err(DuplicateOccupancy);
            }
            grid.occupancy[cell] = grid.animals.len() as u16;
            grid.animals.push(animal);
            previous = animal.id.0;
        }
        grid.tick = state.tick;
        grid.next_id = state.next_id;
        Ok(grid)
    }

    pub fn dimensions(&self) -> (u16, u16) { (self.width, self.height) }
    pub fn tick_count(&self) -> u64 { self.tick }
    pub fn animals(&self) -> &[Animal] { &self.animals }
    pub fn forage(&self) -> &[u16] { &self.forage }

    pub fn set_forage(&mut self, x: u16, y: u16, amount: u16) -> bool {
        let Some(i) = self.index(x, y) else { return false; };
        if amount > MAX_FORAGE { return false; }
        self.forage[i] = amount;
        true
    }

    /// The caller's current terrain policy is evaluated on this cell before
    /// any mutation. Dead IDs are never recycled.
    pub fn spawn(
        &mut self,
        species: Species,
        x: u16,
        y: u16,
        energy: u16,
        mut is_passable: impl FnMut(u16, u16) -> bool,
    ) -> Result<AnimalId, SpawnError> {
        let cell = self.index(x, y).ok_or(SpawnError::OutOfBounds)?;
        if !(1..=MAX_ENERGY).contains(&energy) { return Err(SpawnError::InvalidEnergy); }
        if self.animals.len() >= MAX_ANIMALS { return Err(SpawnError::AtCapacity); }
        if self.occupancy[cell] != VACANT { return Err(SpawnError::Occupied); }
        if !is_passable(x, y) { return Err(SpawnError::Impassable); }
        let id = AnimalId(self.next_id);
        self.next_id = self.next_id.checked_add(1).ok_or(SpawnError::IdExhausted)?;
        self.occupancy[cell] = self.animals.len() as u16;
        self.animals.push(Animal { id, species, x, y, energy });
        Ok(id)
    }

    /// Advance one tick independently of render cadence. Passability is read
    /// once per cell in row-major order; callers may include e.g. a ford depth
    /// rule. With identical terrain and actions, runs are byte-for-byte equal
    /// in their logical simulation state and tick totals.
    ///
    /// Phase order: habitat credit, metabolism/starvation, movement, grazing, then hunting.
    /// Within phases, lower stable IDs act first; only cardinal neighbors can
    /// be walked or attacked. Sensory checks are clipped local windows rather
    /// than animal pairs. No frame-time allocation is required by this method.
    pub fn step(&mut self, is_passable: impl FnMut(u16, u16) -> bool) -> Option<WildlifeTick> {
        self.step_with_heat(is_passable, |_, _| false)
    }

    /// Acts on current heat at a cardinal edge. Animals prefer fewer
    /// directly adjacent heat sources among otherwise legal destinations.
    /// A grazer still avoids immediate hunting range first. Equal exposure
    /// retains the original movement scores and stable ID ordering.
    /// No hazard memory, temperature simulation or checkpoint fields.
    pub fn step_with_heat(&mut self, is_passable: impl FnMut(u16, u16) -> bool,
        is_hot: impl Fn(u16, u16) -> bool) -> Option<WildlifeTick>
    {
        self.step_with_habitat(is_passable, is_hot, |_, _, _| None)
    }

    /// A host may offer a forage cap for the saved tick and live habitat.
    /// Eligible cells grow by at most one unit before movement, never from
    /// zero and never above their cap. The tick reports the separate credit.
    pub fn step_with_habitat(&mut self, mut is_passable: impl FnMut(u16,u16)->bool,
        is_hot: impl Fn(u16,u16)->bool,
        mut forage_cap: impl FnMut(u16,u16,u64)->Option<u16>) -> Option<WildlifeTick>
    {
        let tick = self.tick.checked_add(1)?;
        self.tick = tick;
        let mut report = WildlifeTick {
            tick,
            animals_before: self.animals.len(),
            energy_before: self.energy(),
            forage_before: self.food(),
            ..WildlifeTick::default()
        };
        for y in 0..self.height {
            for x in 0..self.width {
                let i = usize::from(y) * usize::from(self.width) + usize::from(x);
                self.passable[i] = is_passable(x,y);
                if self.passable[i] && self.forage[i] != 0
                    && forage_cap(x,y,tick).is_some_and(|cap| self.forage[i] < cap.min(MAX_FORAGE))
                {
                    self.forage[i] += 1;
                    report.forage_grown += 1;
                }
            }
        }

        for i in 0..self.animals.len() {
            let animal = &mut self.animals[i];
            animal.energy -= 1;
            report.metabolism += 1;
            if animal.energy == 0 {
                let cell = usize::from(animal.y) * usize::from(self.width) + usize::from(animal.x);
                self.occupancy[cell] = VACANT;
                report.starved += 1;
            }
        }
        for i in 0..self.animals.len() {
            let animal = self.animals[i];
            if animal.energy == 0 { continue; }
            let here = self.index(animal.x, animal.y).expect("valid animal cell");
            let there = self.choose_destination(animal, here, &is_hot);
            if there != here {
                let (x, y) = self.coords(there);
                self.animals[i].x = x;
                self.animals[i].y = y;
                self.occupancy[here] = VACANT;
                self.occupancy[there] = i as u16;
                report.moved += 1;
            }
        }
        for i in 0..self.animals.len() {
            let animal = self.animals[i];
            if animal.species != Species::Grazer || animal.energy == 0 { continue; }
            let cell = self.index(animal.x, animal.y).expect("valid animal cell");
            if !self.passable[cell] { continue; }
            let intake = GRAZE_LIMIT.min(self.forage[cell])
                .min((MAX_ENERGY - animal.energy) / ENERGY_PER_FORAGE);
            self.forage[cell] -= intake;
            let gain = intake * ENERGY_PER_FORAGE;
            self.animals[i].energy += gain;
            report.forage_eaten += u64::from(intake);
            report.grazing_energy += u64::from(gain);
        }
        for i in 0..self.animals.len() {
            let hunter = self.animals[i];
            if hunter.species != Species::Predator || hunter.energy == 0
                || hunter.energy > MAX_ENERGY - HUNT_GAIN_LIMIT
            { continue; }
            let here = self.index(hunter.x, hunter.y).expect("valid animal cell");
            if !self.passable[here] { continue; }
            let target = self.neighbors(hunter.x, hunter.y).into_iter().flatten()
                .filter(|&cell| self.passable[cell])
                .filter_map(|cell| self.occupied_by(cell, Species::Grazer).map(|idx| (idx, cell)))
                .min_by_key(|&(idx, _)| self.animals[idx].id);
            let Some((prey_idx, prey_cell)) = target else { continue; };
            let prey_energy = self.animals[prey_idx].energy;
            let gain = prey_energy.min(HUNT_GAIN_LIMIT);
            self.animals[prey_idx].energy = 0;
            self.occupancy[prey_cell] = VACANT;
            self.animals[i].energy += gain;
            report.kills += 1;
            report.prey_energy_removed += u64::from(prey_energy);
            report.predator_energy += u64::from(gain);
        }

        if report.starved != 0 || report.kills != 0 {
            self.animals.retain(|a| a.energy != 0);
            self.occupancy.fill(VACANT);
            for (i, animal) in self.animals.iter().enumerate() {
                let cell = usize::from(animal.y) * usize::from(self.width) + usize::from(animal.x);
                self.occupancy[cell] = i as u16;
            }
        }
        report.animals_after = self.animals.len();
        report.energy_after = self.energy();
        report.forage_after = self.food();
        debug_assert_eq!(report.forage_before + report.forage_grown,
            report.forage_after + report.forage_eaten);
        Some(report)
    }

    fn index(&self, x: u16, y: u16) -> Option<usize> {
        (x < self.width && y < self.height)
            .then(|| usize::from(y) * usize::from(self.width) + usize::from(x))
    }

    fn coords(&self, cell: usize) -> (u16, u16) {
        let width = usize::from(self.width);
        ((cell % width) as u16, (cell / width) as u16)
    }

    /// Current grazers in open cardinal cells around a currently open origin.
    /// This observes occupancy and live terrain only, not future AI choices.
    pub fn adjacent_prey_count(&self, x: u16, y: u16,
        is_open: impl Fn(u16,u16) -> bool) -> u16 {
        if self.index(x,y).is_none() || !is_open(x,y) { return 0; }
        self.neighbors(x,y).into_iter().flatten().filter(|&cell| {
            let (x,y)=self.coords(cell);
            self.occupied_by(cell,Species::Grazer).is_some() && is_open(x,y)
        }).count() as u16
    }

    fn neighbors(&self, x: u16, y: u16) -> [Option<usize>; 4] {
        [
            x.checked_sub(1).and_then(|x| self.index(x, y)),
            self.index(x + 1, y),
            y.checked_sub(1).and_then(|y| self.index(x, y)),
            self.index(x, y + 1),
        ]
    }

    fn occupied_by(&self, cell: usize, species: Species) -> Option<usize> {
        let occupant = self.occupancy[cell];
        (occupant != VACANT)
            .then_some(usize::from(occupant))
            .filter(|&index| self.animals[index].species == species)
    }

    fn distance_to(&self, x: u16, y: u16, species: Species) -> u16 {
        let mut best = SENSE_RADIUS + 1;
        for dy in y.saturating_sub(SENSE_RADIUS)..=y.saturating_add(SENSE_RADIUS).min(self.height - 1) {
            for dx in x.saturating_sub(SENSE_RADIUS)..=x.saturating_add(SENSE_RADIUS).min(self.width - 1) {
                let dist = x.abs_diff(dx) + y.abs_diff(dy);
                if dist >= best || dist == 0 { continue; }
                let cell = self.index(dx, dy).expect("clipped scan");
                if self.passable[cell] && self.occupied_by(cell, species).is_some()
                    && self.sensing_route(x, y, dx, dy, dist)
                {
                    best = dist;
                }
            }
        }
        best
    }

    fn sensing_route(&self, x: u16, y: u16, tx: u16, ty: u16, distance: u16) -> bool {
        // At range three, only shortest paths can matter: adjacent targets
        // are already reachable, and any longer path to a target at distance
        // two or three would have to add at least two steps. Test intermediate
        // tiles only after the scan finds a matching animal.
        const _: () = assert!(SENSE_RADIUS == 3);
        if distance <= 1 { return true; }
        if x != tx {
            let nx = if x < tx { x + 1 } else { x - 1 };
            let cell = self.index(nx, y).expect("between valid endpoints");
            if self.passable[cell] && self.sensing_route(nx, y, tx, ty, distance - 1) {
                return true;
            }
        }
        if y != ty {
            let ny = if y < ty { y + 1 } else { y - 1 };
            let cell = self.index(x, ny).expect("between valid endpoints");
            if self.passable[cell] && self.sensing_route(x, ny, tx, ty, distance - 1) {
                return true;
            }
        }
        false
    }

    fn choose_destination(&self, animal: Animal, here: usize, is_hot: &impl Fn(u16,u16) -> bool) -> usize {
        std::iter::once(here)
            .chain(self.neighbors(animal.x, animal.y).into_iter().flatten())
            .filter(|&cell| self.passable[cell] && (cell == here || self.occupancy[cell] == VACANT))
            .max_by_key(|&cell| {
                let (x, y) = self.coords(cell);
                let heat_edges = self.neighbors(x, y).into_iter().flatten().filter(|&neighbor| {
                    let (x,y) = self.coords(neighbor);
                    is_hot(x,y)
                }).count();
                let mut prefer_staying = false;
                let mut immediate_attack = false;
                let score = match animal.species {
                    Species::Grazer => {
                        let threat = self.distance_to(x, y, Species::Predator);
                        immediate_attack = threat <= 1;
                        i32::from(threat) * 32 + i32::from(self.forage[cell].min(16))
                    }
                    Species::Predator => {
                        let prey = self.distance_to(x, y, Species::Grazer);
                        prefer_staying = prey == 1 && cell == here;
                        -i32::from(prey)
                    }
                };
                let noise = mix(self.seed ^ self.tick.rotate_left(19)
                    ^ animal.id.0.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ cell as u64);
                (!immediate_attack, core::cmp::Reverse(heat_edges), score, prefer_staying, noise, cell)
            })
            .unwrap_or(here)
    }

    fn energy(&self) -> u64 { self.animals.iter().map(|a| u64::from(a.energy)).sum() }
    fn food(&self) -> u64 { self.forage.iter().copied().map(u64::from).sum() }
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(_: u16, _: u16) -> bool { true }
    fn ledger(r: WildlifeTick) {
        assert_eq!(r.animals_after + usize::from(r.kills + r.starved), r.animals_before);
        assert_eq!(r.forage_after + r.forage_eaten, r.forage_before + r.forage_grown);
        assert_eq!(r.energy_after + r.metabolism + r.prey_energy_removed,
                   r.energy_before + r.grazing_energy + r.predator_energy);
        assert_eq!(r.grazing_energy, r.forage_eaten * u64::from(ENERGY_PER_FORAGE));
        assert!(r.predator_energy <= r.prey_energy_removed);
        if r.kills == 0 { assert_eq!(r.predator_energy, 0); }
    }

    #[test]
    fn habitat_credit_is_capped_measured_and_never_reseeds_empty_forage() {
        let mut grid = WildlifeGrid::new(1,4,1,vec![0,14,15,50]).unwrap();
        let report=grid.step_with_habitat(open,|_,_|false,|_,_,_|Some(15)).unwrap();
        assert_eq!((report.forage_grown,report.forage_eaten),(1,0));
        assert_eq!(grid.forage(),&[0,15,15,50]);
        ledger(report);
        let report=grid.step_with_heat(open,|_,_|false).unwrap();
        assert_eq!(report.forage_grown,0);
        ledger(report);
    }

    #[test]
    fn grazer_prefers_a_hot_edge_over_immediate_hunting_range() {
        let food = vec![0; 15];
        let mut grid = WildlifeGrid::new(1,5,3,food).unwrap();
        let grazer = grid.spawn(Species::Grazer,2,1,32,|_,_| true).unwrap();
        grid.spawn(Species::Predator,0,1,MAX_ENERGY,|_,_| true).unwrap();
        // Constrain the grazer to its current hot-adjacent tile or the
        // cooler tile directly beside a predator. It must not step west.
        let passable = |x,y| y == 1 && x <= 2;
        let mut control=grid.clone();
        let ordinary=control.step(passable).unwrap();
        let heat=grid.step_with_heat(passable,|x,y| x==2 && y==0).unwrap();
        let get=|g:&WildlifeGrid|g.animals().iter().find(|a|a.id==grazer).copied();
        assert_eq!(get(&grid),get(&control));
        assert_eq!(get(&grid).map(|a|(a.x,a.y)),Some((2,1)));
        ledger(ordinary);
        ledger(heat);
    }

    #[test]
    fn fixed_routes_replay_with_stable_ids_and_conserved_ledgers() {
        for seed in 0..32 {
            let mut a = WildlifeGrid::new(seed, 8, 8, vec![55; 64]).unwrap();
            for (i, (s, x, y, n)) in [
                (Species::Grazer, 0, 0, 23), (Species::Grazer, 3, 3, 36),
                (Species::Predator, 5, 5, 36), (Species::Grazer, 5, 6, 27),
                (Species::Predator, 7, 4, 30),
            ].into_iter().enumerate() {
                assert_eq!(a.spawn(s, x, y, n, open), Ok(AnimalId(i as u64 + 1)));
            }
            let mut b = a.clone();
            for round in 0..80 {
                let rule = |x,y| x != 4 || y == 2 || (round >= 10 && y == 5);
                let observed = a.step(rule).unwrap();
                assert_eq!(observed, b.step(rule).unwrap());
                ledger(observed);
                assert_eq!(a, b);
                assert!(a.animals().windows(2).all(|w| w[0].id < w[1].id));
                for animal in a.animals() {
                    assert!((1..=MAX_ENERGY).contains(&animal.energy));
                }
            }
        }
    }

    #[test]
    fn checkpoint_rebuilds_occupancy_and_replays_exactly_across_terrain_changes() {
        for seed in 0..12 {
            let mut before = WildlifeGrid::new(seed, 8, 5, vec![35; 40]).unwrap();
            before.spawn(Species::Grazer, 0, 0, 1, open).unwrap();
            before.spawn(Species::Grazer, 2, 1, 45, open).unwrap();
            before.spawn(Species::Predator, 6, 1, 46, open).unwrap();
            before.spawn(Species::Grazer, 3, 2, 39, open).unwrap();
            for _ in 0..4 { before.step(open).unwrap(); }
            let stored = before.checkpoint();
            assert!(stored.animals.iter().all(|a| a.id != AnimalId(1)));
            let mut resumed = WildlifeGrid::from_checkpoint(stored.clone()).unwrap();
            assert_eq!(resumed.checkpoint(), stored);
            let reserved = stored.animals[0];
            assert_eq!(resumed.spawn(Species::Grazer, reserved.x, reserved.y, 21, open),
                       Err(SpawnError::Occupied));
            let spawn = (0..stored.height).flat_map(|y| (0..stored.width).map(move |x| (x, y)))
                .find(|&(x,y)| !stored.animals.iter().any(|a| (a.x,a.y) == (x,y)))
                .unwrap();
            assert_eq!(resumed.spawn(Species::Grazer, spawn.0, spawn.1, 80, open),
                       Ok(AnimalId(stored.next_id)));
            assert_eq!(before.spawn(Species::Grazer, spawn.0, spawn.1, 80, open),
                       Ok(AnimalId(stored.next_id)));
            for round in 0..40 {
                // Remodel the cell beneath a creature immediately after saving.
                let passable = |x,y| (x,y) != (reserved.x,reserved.y) && (x != 4 || y == round % 5);
                let report = before.step(passable).unwrap();
                assert_eq!(resumed.step(passable), Some(report));
                ledger(report);
                assert_eq!(resumed.checkpoint(), before.checkpoint());
                assert_eq!(resumed, before);
            }
        }
    }

    #[test]
    fn checkpoint_rejects_unreachable_grid_states() {
        use WildlifeCheckpointError::*;
        let mut grid = WildlifeGrid::new(2, 3, 3, vec![3; 9]).unwrap();
        for x in 0..2 {
            grid.spawn(Species::Grazer, x, 0, 4, open).unwrap();
        }
        let good = grid.checkpoint();
        let reject = |edit: fn(&mut WildlifeCheckpoint), expected| {
            let mut checkpoint = good.clone();
            edit(&mut checkpoint);
            assert_eq!(WildlifeGrid::from_checkpoint(checkpoint), Err(expected));
        };
        reject(|s| s.width = 0, InvalidDimensions);
        reject(|s| s.height = MAX_SIDE + 1, InvalidDimensions);
        reject(|s| { s.forage.pop(); }, InvalidForage);
        reject(|s| s.forage[0] = MAX_FORAGE + 1, InvalidForage);
        reject(|s| s.animals.resize(10, s.animals[0]), AtCapacity);
        reject(|s| s.next_id = 0, InvalidId);
        reject(|s| s.next_id = 2, InvalidId);
        reject(|s| s.animals[0].id = AnimalId(0), InvalidId);
        reject(|s| s.animals[1].id = s.animals[0].id, InvalidId);
        reject(|s| s.animals.swap(0, 1), InvalidId);
        reject(|s| s.animals[0].energy = 0, InvalidEnergy);
        reject(|s| s.animals[0].energy = MAX_ENERGY + 1, InvalidEnergy);
        reject(|s| s.animals[0].x = s.width, OutOfBounds);
        reject(|s| s.animals[1].x = s.animals[0].x, DuplicateOccupancy);
        // Terminal counters may be reached naturally; restoration must not
        // wrap them or recycle an exhausted identifier.
        let mut terminal = good;
        terminal.tick = u64::MAX;
        terminal.next_id = u64::MAX;
        let mut restored = WildlifeGrid::from_checkpoint(terminal.clone()).unwrap();
        assert_eq!(restored.step(open), None);
        assert_eq!(restored.spawn(Species::Grazer, 2, 0, 4, open), Err(SpawnError::IdExhausted));
        assert_eq!(restored.checkpoint(), terminal);
    }

    #[test]
    fn grazing_consumes_actual_forage_and_starvation_removes_agent() {
        let mut grid = WildlifeGrid::new(1, 1, 1, vec![5]).unwrap();
        let id = grid.spawn(Species::Grazer, 0, 0, 12, open).unwrap();
        let r = grid.step(open).unwrap();
        assert_eq!(r.forage_eaten, 4);
        assert_eq!(r.grazing_energy, 12);
        assert_eq!(grid.animals()[0].energy, 23);
        ledger(r);
        assert_eq!(grid.step(open).unwrap().forage_eaten, 1);
        for _ in 0..26 { ledger(grid.step(open).unwrap()); }
        assert!(grid.animals().is_empty());
        assert!(grid.spawn(Species::Grazer, 0, 0, 1, open).unwrap() > id);
        assert_eq!(grid.step(open).unwrap().starved, 1);
        assert!(grid.animals().is_empty());
    }

    #[test]
    fn a_predator_can_only_eat_confirmed_adjacent_live_prey() {
        let mut grid = WildlifeGrid::new(1, 3, 1, vec![100;3]).unwrap();
        let k = grid.spawn(Species::Predator, 0, 0, 20, open).unwrap();
        grid.spawn(Species::Grazer, 1, 0, 10, open).unwrap();
        let r = grid.step(|x, _| x != 1).unwrap();
        assert_eq!((r.kills, r.predator_energy), (0, 0));
        assert_eq!(grid.animals()[0].energy, 19);
        assert_eq!(r.forage_eaten, 4); // Only the grazer, fleeing to the far bank.
        assert_eq!(grid.forage(), &[100,100,96]);
        ledger(r);

        let mut narrow = WildlifeGrid::new(1, 2, 1, vec![0,0]).unwrap();
        narrow.spawn(Species::Predator, 0, 0, 20, open).unwrap();
        narrow.spawn(Species::Grazer, 1, 0, 6, open).unwrap();
        let r = narrow.step(open).unwrap();
        assert_eq!((r.kills, r.prey_energy_removed, r.predator_energy), (1, 5, 5));
        assert_eq!(narrow.animals(), &[Animal {id:k, species:Species::Predator, x:0, y:0, energy:24}]);
        assert_eq!(narrow.step(open).unwrap().predator_energy, 0);
        ledger(r);
    }

    #[test]
    fn adjacent_predators_do_not_double_count_one_kill() {
        let mut grid = WildlifeGrid::new(12, 3, 1, vec![0, 0, 0]).unwrap();
        grid.spawn(Species::Predator, 0, 0, 50, open).unwrap();
        grid.spawn(Species::Predator, 2, 0, 50, open).unwrap();
        grid.spawn(Species::Grazer, 1, 0, 10, open).unwrap();
        let report = grid.step(open).unwrap();
        assert_eq!((report.kills, report.prey_energy_removed, report.predator_energy), (1, 9, 9));
        assert_eq!((grid.animals()[0].energy, grid.animals()[1].energy), (58, 49));
        ledger(report);
    }

    #[test]
    fn tag_cannot_cross_blocked_ford_then_crosses_after_terrain_opens() {
        let mut grid = WildlifeGrid::new(4, 3, 1, vec![0,0,23]).unwrap();
        let tag = grid.spawn(Species::Grazer, 0, 0, 50, open).unwrap();
        for _ in 0..8 {
            ledger(grid.step(|x,_| x != 1).unwrap());
            assert_eq!(grid.animals()[0].x, 0);
            assert_eq!(grid.forage()[2], 23);
        }
        assert!((0..20).any(|_| {
            ledger(grid.step(open).unwrap());
            grid.animals()[0].id == tag && grid.animals()[0].x == 2 && grid.forage()[2] < 23
        }));
    }

    #[test]
    fn lava_barrier_hides_the_near_grazer_and_the_predator_takes_a_safe_route() {
        use crate::{biome_field::Biome, lab_snapshot, surface_region::{REGION_SIDE, REGION_TILES, SurfaceInput, SurfaceRegion}, terrain_edits::TerrainEdits, WADE_MAX};
        const SEED: u64 = 4507;
        let mut terrain = TerrainEdits::new(SEED);
        terrain.paint((76..=84).flat_map(|x| (76..=84).map(move |y| (x, y))), Biome::Grass).unwrap();
        let mut lab = SurfaceRegion::new(&terrain, 80, 80).unwrap();
        let (ox, oy) = lab.origin();
        let mut grid = WildlifeGrid::new(SEED, REGION_SIDE, REGION_SIDE, vec![0; REGION_TILES]).unwrap();
        let hunter = grid.spawn(Species::Predator, 80 - ox, 80 - oy, 50, |_, _| true).unwrap();
        grid.spawn(Species::Grazer, 81 - ox, 81 - oy, 50, |_, _| true).unwrap();
        grid.spawn(Species::Grazer, 76 - ox, 80 - oy, 50, |_, _| true).unwrap();
        let bytes = lab_snapshot::snapshot(&terrain, &lab, &grid).unwrap();
        let save = lab_snapshot::restore(&bytes).unwrap();
        let (mut restored_lab, mut restored_grid) = save.experiment.unwrap();
        assert_eq!(lab_snapshot::snapshot(&save.terrain, &restored_lab, &restored_grid).unwrap(), bytes);
        let passable = |r: &SurfaceRegion, x, y| {
            let tile = r.tile(ox + x, oy + y).unwrap();
            tile.water <= u16::from(WADE_MAX) && tile.lava == 0 && !tile.burning
        };
        for tick in 1..=4 {
            lab.step(Default::default()).unwrap();
            restored_lab.step(Default::default()).unwrap();
            if tick == 1 {
                for (x, y) in [(81, 80), (80, 81)] {
                    assert!(lab.inject(x, y, SurfaceInput::Lava, 10).unwrap().accepted > 0);
                    restored_lab.inject(x, y, SurfaceInput::Lava, 10).unwrap();
                }
                assert!(!passable(&lab, 81 - ox, 80 - oy));
                assert!(!passable(&lab, 80 - ox, 81 - oy));
                assert!(passable(&lab, 79 - ox, 80 - oy));
                assert!(passable(&lab, 81 - ox, 81 - oy));
            }
            assert_eq!(
                grid.step(|x, y| passable(&lab, x, y)),
                restored_grid.step(|x, y| passable(&restored_lab, x, y)),
            );
            if tick == 1 {
                let actual = grid.animals().iter().find(|animal| animal.id == hunter).unwrap();
                assert_eq!((ox + actual.x, oy + actual.y), (79, 80), "predator ignored a safe approach");
            }
            assert_eq!(
                lab_snapshot::snapshot(&terrain, &lab, &grid).unwrap(),
                lab_snapshot::snapshot(&save.terrain, &restored_lab, &restored_grid).unwrap(),
            );
        }
    }

    #[test]
    fn enforces_capacity_and_distinct_live_cells() {
        let mut grid = WildlifeGrid::new(2, 32, 32, vec![0;1024]).unwrap();
        for i in 0..MAX_ANIMALS { grid.spawn(Species::Grazer, (i%32) as u16, (i/32) as u16, 1, open).unwrap(); }
        assert_eq!(grid.spawn(Species::Grazer, 0, 9, 5, open), Err(SpawnError::AtCapacity));
        let r = grid.step(open).unwrap();
        assert_eq!(usize::from(r.starved), MAX_ANIMALS);
        ledger(r);
        assert_eq!(grid.spawn(Species::Predator, 0, 0, 8, open), Ok(AnimalId(MAX_ANIMALS as u64 + 1)));
        assert_eq!(grid.spawn(Species::Grazer, 0, 0, 8, open), Err(SpawnError::Occupied));
        assert_eq!(grid.spawn(Species::Grazer, 1, 0, 8, |_,_| false), Err(SpawnError::Impassable));
        assert_eq!(grid.spawn(Species::Grazer, 32, 0, 8, open), Err(SpawnError::OutOfBounds));
        assert_eq!(grid.spawn(Species::Grazer, 1, 0, 0, open), Err(SpawnError::InvalidEnergy));
        assert!(WildlifeGrid::new(0, 33, 1, vec![0;33]).is_none());
        assert!(WildlifeGrid::new(0, 1, 1, vec![MAX_FORAGE + 1]).is_none());
    }
}
