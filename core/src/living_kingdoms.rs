//! A bounded projection lets Pantheon's existing civilization ledger operate on
//! Apotheosis' real realm, without embedding a second surface or clock.
use crate::{
    WADE_MAX,
    biome_field::Biome,
    biosphere::{BiosphereEcosystem, SpeciesId},
    civilization::{
        CivilizationState, CivilizationTickReport, FoundError,
        ids::SettlementId,
        surface_access::{RegionCoord as SurfaceRegion, WorldSurfaceAccess},
    },
    cosmogenesis::BiomeKind,
    omnisphere::{
        OmnisphereWorld,
        region_cache::{RegionCell, RegionCoord},
    },
    surface_dynamics::SurfaceTile,
    realm_seasons::Season,
};
use std::collections::{BTreeMap, BTreeSet};

mod survey;
mod expedition;
mod autonomous_outposts;
mod prowler_den;
#[cfg(test)]
mod seasonal_farms_tests;
mod starter_kingdoms;
pub use starter_kingdoms::seed_early_kingdoms;
pub mod river_scenario;
pub mod refuge_scenario;
pub mod watercourse_scenario;
pub mod accord_scenario;
pub mod wetland_scenario;
pub mod expedition_scenario;
pub mod firebreak_scenario;
pub mod season_scenario;

const MAX_SETTLEMENTS: usize = 6;
const MAX_PINNED_REGIONS: usize = 48;
const MAX_LAIRS: usize = 8;
const RADIUS: u16 = 12;
const LAIR_RADIUS: u16 = 2;
const MAGIC_COST: u8 = 24;
pub const DEMON_MAGIC_MIN: u8 = 64;
pub const DEMON_MAGIC_COST: u8 = 48;
const MAX_CHECKPOINT: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Culture {
    Human = 0,
    Dwarf = 1,
    Elf = 2,
    Orc = 3,
    Goblin = 4,
    Demon = 5,
}
impl Culture {
    pub fn label(self) -> &'static str {
        match self {
            Self::Human => "Human",
            Self::Dwarf => "Dwarf",
            Self::Elf => "Elf",
            Self::Orc => "Orc",
            Self::Goblin => "Goblin",
            Self::Demon => "Demon",
        }
    }
    fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::Human),
            1 => Some(Self::Dwarf),
            2 => Some(Self::Elf),
            3 => Some(Self::Orc),
            4 => Some(Self::Goblin),
            5 => Some(Self::Demon),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LairKind {
    Wisp = 0,
    ProwlerDen = 1,
}

impl LairKind {
    fn from_byte(byte: u8) -> Option<Self> {
        match byte { 0 => Some(Self::Wisp), 1 => Some(Self::ProwlerDen), _ => None }
    }

    fn species(self) -> SpeciesId {
        match self { Self::Wisp => SpeciesId::AetherWisp, Self::ProwlerDen => SpeciesId::DuskProwler }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lair {
    pub x: u16,
    pub y: u16,
    pub active: bool,
    pub kind: LairKind,
    guardian: u64,
}

impl Lair {
    pub fn guardian_id(&self) -> u64 { self.guardian }

    pub fn guardian_alive(&self, ecosystem: &BiosphereEcosystem) -> bool {
        ecosystem.creatures.iter().any(|c|
            c.id == self.guardian && c.species == self.kind.species() && c.health > 0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LivingKingdoms {
    civilization: CivilizationState,
    cultures: BTreeMap<SettlementId, Culture>,
    lairs: Vec<Lair>,
    expedition: Option<expedition::Expedition>,
    autonomous_outposts: bool,
}
impl LivingKingdoms {
    pub fn new(seed: u64) -> Self {
        Self {
            civilization: CivilizationState::new(seed),
            cultures: BTreeMap::new(),
            lairs: Vec::new(),
            expedition: None,
            autonomous_outposts: false,
        }
    }
    pub fn civilization(&self) -> &CivilizationState {
        &self.civilization
    }
    pub fn culture(&self, id: SettlementId) -> Option<Culture> {
        self.cultures.get(&id).copied()
    }
    pub fn lairs(&self) -> &[Lair] {
        &self.lairs
    }
    pub fn is_pristine(&self) -> bool {
        self.cultures.is_empty() && self.lairs.is_empty() && !self.autonomous_outposts
    }

    /// Read-only route assessment exposed to the inspector. This uses the same
    /// bounded live realm and legal crossings as the caravan simulation.
    pub fn trade_route_status(
        &self, world: &OmnisphereWorld, from: (u16,u16), to: (u16,u16),
    ) -> crate::civilization::oikonomia::TradeRouteStatus {
        use crate::civilization::{architekton::BuildingKind, oikonomia};
        let surface = RealmSurface::new(world, self.sites());
        let bridges = self.civilization.buildings.iter()
            .filter(|b| b.kind == BuildingKind::Bridge && b.stage.is_operational())
            .map(|b| (b.x,b.y)).collect();
        let budget = if self.civilization.inhabitants.len() > 250 { 32 } else { 128 };
        oikonomia::trade_route_status(&surface, &bridges, from, to, budget)
    }

    fn sites(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.civilization.polis.iter().map(|p| p.site)
    }

    pub fn pinned_regions(&self, side: u16) -> BTreeSet<RegionCoord> {
        let mut regions = BTreeSet::new();
        for site in self.sites() {
            insert_regions(&mut regions, site, RADIUS, side);
        }
        for lair in &self.lairs {
            insert_regions(&mut regions, (lair.x, lair.y), LAIR_RADIUS, side);
        }
        if let Some(expedition) = &self.expedition {
            insert_regions(&mut regions, expedition.target(), RADIUS, side);
        }
        regions
    }

    /// Project real wildlife consumption onto already materialized Pantheon food stocks.
    /// Unseen stocks will instead initialize from the changed live terrain.
    pub fn record_ecological_food_loss(&mut self, x: u16, y: u16, amount: u16) {
        if let Some(mut stock) = self.civilization.ledger.get(x, y).copied() {
            let lost = stock.food_remaining().min(amount);
            if lost != 0 {
                stock.food_lost += lost;
                self.civilization.ledger.insert_exact(x, y, stock);
            }
        }
    }

    /// Pin the bounded working set for this tick regardless of viewport.
    /// Do this before environmental physics, not just before civilization.
    pub fn refresh_residency(&self, world: &mut OmnisphereWorld) {
        let regions = self.pinned_regions(world.side());
        debug_assert!(regions.len() <= MAX_PINNED_REGIONS);
        if world.cache.max_resident() < regions.len() {
            world.cache.set_max_resident(regions.len());
        }
        for coord in regions {
            world.cache.ensure_resident(&world.settings, coord);
        }
    }

    pub fn found(
        &mut self,
        world: &mut OmnisphereWorld,
        culture: Culture,
        x: u16,
        y: u16,
    ) -> Result<SettlementId, FoundError> {
        if self.cultures.len() + usize::from(self.expedition.is_some()) >= MAX_SETTLEMENTS {
            return Err(FoundError::CapacityReached);
        }
        if self.sites().chain(self.expedition.iter().map(|e|e.target())).any(|site| {
            distance(site, (x, y)) < u32::from(crate::civilization::polis::MIN_SETTLEMENT_SPACING)
        }) {
            return Err(FoundError::TooCloseToExisting);
        }
        let Some(cell) = realm_tile(world, x, y) else {
            return Err(FoundError::OutsideLoadedRegion);
        };
        if !passable(cell)
            || (culture == Culture::Demon && !demon_site(cell))
            || self
                .lairs
                .iter()
                .any(|l| distance((l.x, l.y), (x, y)) <= u32::from(LAIR_RADIUS))
        {
            return Err(FoundError::Impassable);
        }
        let mut pinned = self.pinned_regions(world.side());
        insert_regions(&mut pinned, (x, y), RADIUS, world.side());
        if pinned.len() > MAX_PINNED_REGIONS {
            return Err(FoundError::CapacityReached);
        }
        if world.cache.max_resident() < pinned.len() {
            world.cache.set_max_resident(pinned.len());
        }
        for coord in pinned {
            world.cache.ensure_resident(&world.settings, coord);
        }
        let surface = RealmSurface::new(world, self.sites().chain([(x, y)]));
        let founders = match culture {
            Culture::Human => 3,
            Culture::Dwarf => 5,
            Culture::Elf => 4,
            Culture::Orc | Culture::Goblin | Culture::Demon => 5,
        };
        let id = self
            .civilization
            .found_settlement(&surface, x, y, founders)?;
        use crate::civilization::hominis::Occupation;
        let priorities = &mut self.civilization.polis.get_mut(id)
            .expect("founder registered").priorities;
        let first_roles = match culture {
            Culture::Human => None,
            Culture::Dwarf => {
                priorities.stone_weight = 55;
                priorities.build_weight = 55;
                None
            }
            Culture::Elf => {
                priorities.food_weight = 70;
                priorities.wood_weight = 17;
                priorities.trade_weight = 45;
                Some((Occupation::Builder, Occupation::Hunter))
            }
            Culture::Orc => {
                priorities.defense_weight = 60;
                priorities.wood_weight = 40;
                Some((Occupation::Miner, Occupation::Guard))
            }
            Culture::Goblin => {
                priorities.trade_weight = 70;
                priorities.food_weight = 52;
                Some((Occupation::Miner, Occupation::Trader))
            }
            Culture::Demon => {
                priorities.defense_weight = 45;
                priorities.build_weight = 50;
                Some((Occupation::Miner, Occupation::Healer))
            }
        };
        if let Some((from, to)) = first_roles {
            if let Some(worker) = self.civilization.inhabitants.iter_mut()
                .find(|c| c.settlement_id == id && c.occupation == from)
            {
                worker.occupation = to;
            }
        }
        self.cultures.insert(id, culture);
        if culture == Culture::Demon {
            let tile = world.cell_mut(x, y).expect("dry arcane founder site was validated");
            tile.magic -= DEMON_MAGIC_COST;
        }
        Ok(id)
    }

    pub fn action(
        &mut self,
        world: &mut OmnisphereWorld,
        ecosystem: &mut BiosphereEcosystem,
        action: u8,
        x: u16,
        y: u16,
    ) -> String {
        let founders = match action {
            0 => Some(Culture::Human), 1 => Some(Culture::Dwarf),
            3 => Some(Culture::Elf), 4 => Some(Culture::Orc),
            5 => Some(Culture::Goblin), 6 => Some(Culture::Demon), _ => None,
        };
        if let Some(culture) = founders {
            return match self.found(world, culture, x, y) {
                Ok(id) => {
                    let site = self
                        .civilization
                        .polis
                        .get(id)
                        .expect("founder is registered");
                    let detail = match culture {
                        Culture::Goblin => " A trader joined; caravans still need stock and a route.".into(),
                        Culture::Demon => format!(" Spent {DEMON_MAGIC_COST} site magic."),
                        _ => String::new(),
                    };
                    format!(
                        "{} founded {} at ({x}, {y}) with {} residents.{detail}",
                        culture.label(),
                        std::str::from_utf8(site.name.as_bytes()).unwrap_or("Settlement"),
                        site.population_count
                    )
                }
                Err(FoundError::Impassable) if culture == Culture::Demon => {
                    format!("Demon founders need dry Aether Grove with {DEMON_MAGIC_MIN} magic, away from fire and lairs. Try Celestial Anomaly.")
                }
                Err(FoundError::Impassable) => {
                    "Founders need dry land away from fire and lairs.".into()
                }
                Err(FoundError::OutsideLoadedRegion) => "That site is outside the realm.".into(),
                Err(FoundError::TooCloseToExisting) => {
                    "That site is too close to another settlement.".into()
                }
                Err(FoundError::CapacityReached) => {
                    "Settlement limit or active region budget reached.".into()
                }
            };
        }
        if action != 2 {
            return "Unknown kingdom action.".into();
        }
        match self.place_lair(world, ecosystem, x, y) {
            Ok(()) => format!(
                "Wisp Lair at ({x}, {y}): spent {MAGIC_COST} magic; nearby forage feeds the lair."
            ),
            Err(reason) => reason.into(),
        }
    }

    fn place_lair(
        &mut self,
        world: &mut OmnisphereWorld,
        ecosystem: &mut BiosphereEcosystem,
        x: u16,
        y: u16,
    ) -> Result<(), &'static str> {
        self.validate_lair_site(world,x,y)?;
        let cell = realm_tile(world, x, y).ok_or("That site is outside the realm.")?;
        if !passable(cell) || cell.magic < 32 {
            return Err("A Wisp Lair needs dry land with 32 magic. Try Celestial Anomaly first.");
        }
        let wisp = ecosystem
            .spawn(SpeciesId::AetherWisp, f32::from(x), f32::from(y), None)
            .ok_or("The wildlife population limit prevents a lair here.")?;
        let cell = world.cell_mut(x, y).expect("lair site validated");
        cell.magic -= MAGIC_COST;
        self.lairs.push(Lair {
            x,
            y,
            active: true,
            kind: LairKind::Wisp,
            guardian: wisp,
        });
        self.civilization.tick = world.tick;
        Ok(())
    }

    fn validate_lair_site(&self,world:&OmnisphereWorld,x:u16,y:u16) -> Result<(), &'static str> {
        let side = world.side();
        if self.lairs.len() >= MAX_LAIRS {
            return Err("This realm has reached its wildlife lair and den limit.");
        }
        if x == 0 || y == 0 || x >= side.saturating_sub(1) || y >= side.saturating_sub(1) {
            return Err("Choose a site inside the realm for a lair.");
        }
        if self
            .lairs
            .iter()
            .any(|l| distance((l.x, l.y), (x, y)) <= 2 * u32::from(LAIR_RADIUS))
        {
            return Err("Choose a site farther from the other lair.");
        }
        if self
            .sites()
            .chain(self.expedition.iter().map(|e|e.target()))
            .any(|site| distance(site, (x, y)) <= u32::from(LAIR_RADIUS))
        {
            return Err("Choose a site farther from the settlement center.");
        }
        let mut pinned = self.pinned_regions(side);
        insert_regions(&mut pinned, (x, y), LAIR_RADIUS, side);
        if pinned.len() > MAX_PINNED_REGIONS {
            return Err("Active region budget reached. Choose a site near an existing realm settlement.");
        }
        Ok(())
    }

    pub fn step(
        &mut self,
        world: &mut OmnisphereWorld,
        ecosystem: &BiosphereEcosystem,
    ) -> CivilizationTickReport {
        self.step_with_season(world,ecosystem,Season::LegacyCool)
    }

    pub fn step_with_season(
        &mut self,
        world: &mut OmnisphereWorld,
        ecosystem: &BiosphereEcosystem,
        season: Season,
    ) -> CivilizationTickReport {
        if self.is_pristine() {
            return CivilizationTickReport::default();
        }
        for lair in &mut self.lairs {
            let live = lair.guardian_alive(ecosystem);
            let cell = world.sample_or_cached(lair.x,lair.y);
            if lair.kind == LairKind::ProwlerDen {
                // A restored dry den can shelter its original animal only.
                // The predator always uses the ordinary BIOSPHERE hunt/move loop.
                lair.active = live && cell.is_some_and(prowler_den::den_habitat);
                continue;
            }
            // Preserve the Wisp lair's permanent shutdown semantics.
            lair.active &= live && cell.is_some_and(passable);
            if lair.active && world.tick % 4 == 0 {
                for y in lair.y.saturating_sub(LAIR_RADIUS)..=lair.y.saturating_add(LAIR_RADIUS) {
                    for x in lair.x.saturating_sub(LAIR_RADIUS)..=lair.x.saturating_add(LAIR_RADIUS)
                    {
                        if distance((lair.x, lair.y), (x, y)) > u32::from(LAIR_RADIUS) {
                            continue;
                        }
                        if world
                            .sample_or_cached(x, y)
                            .is_some_and(|c| passable(c) && c.forage > 0)
                            && let Some(cell) = world.cell_mut(x, y)
                        {
                            cell.forage -= 1;
                            if let Some(mut stock) = self.civilization.ledger.get(x, y).copied()
                                && stock.food_remaining() > 0
                            {
                                stock.food_lost += 1;
                                self.civilization.ledger.insert_exact(x, y, stock);
                            }
                        }
                    }
                }
            }
        }
        let surface = RealmSurface::new(world, self.sites());
        self.civilization.refresh_territory(&surface);
        let cultures = &self.cultures;
        let did_advance = world.tick > self.civilization.tick;
        let expedition_people = self.expedition.as_ref().map(|e| e.people);
        let report = crate::civilization::oikonomia::step_civilization_with_season(
            &mut self.civilization, &surface, &|from,to| {
                cultures.get(&from).zip(cultures.get(&to)).is_some_and(|(a,b)| a == b)
            }, expedition_people.as_slice().first().map_or(&[],|ids| ids.as_slice()), season,
        );
        if did_advance && expedition_people.is_some() {
            self.progress_expedition(world, Some(&surface));
            self.refresh_territory(world);
        } else {
            self.civilization.refresh_territory(&surface);
        }
        if did_advance && expedition_people.is_none() {
            self.try_autonomous_outpost(world);
        }
        report
    }

    /// Rebuild derived data deliberately omitted by the DMCV codec.
    pub fn refresh_territory(&mut self, world: &OmnisphereWorld) {
        let surface = RealmSurface::new(world, self.sites());
        self.civilization.refresh_territory(&surface);
    }

    /// Canonical local envelope; the outer DME5 chunk and inner DMCV each
    /// retain their existing integrity checks.
    pub fn encode_checkpoint(&self) -> Vec<u8> {
        let Ok(civ) = self.civilization.to_bytes() else {
            return Vec::new();
        };
        let typed = self.lairs.iter().any(|l| l.kind != LairKind::Wisp);
        let mut bytes = if typed {b"LKG3"} else if self.expedition.is_some() {b"LKG2"} else {b"LKG1"}.to_vec();
        if self.autonomous_outposts {
            bytes.splice(..0, *b"LKG4");
        }
        bytes.extend_from_slice(&(civ.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&civ);
        bytes.push(self.cultures.len() as u8);
        for (&id, &culture) in &self.cultures {
            bytes.extend_from_slice(&id.0.to_le_bytes());
            bytes.push(culture as u8);
        }
        bytes.push(self.lairs.len() as u8);
        for lair in &self.lairs {
            bytes.extend_from_slice(&lair.x.to_le_bytes());
            bytes.extend_from_slice(&lair.y.to_le_bytes());
            bytes.push(u8::from(lair.active));
            bytes.extend_from_slice(&lair.guardian.to_le_bytes());
            if typed { bytes.push(lair.kind as u8); }
        }
        if typed { bytes.push(u8::from(self.expedition.is_some())); }
        if let Some(e) = &self.expedition { e.encode(&mut bytes); }
        bytes
    }

    pub fn decode_checkpoint(mut bytes: &[u8], seed: u64, side: u16) -> Option<Self> {
        fn take<'a>(bytes: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (prefix, rest) = bytes.split_at_checked(n)?;
            *bytes = rest;
            Some(prefix)
        }
        if bytes.len() > MAX_CHECKPOINT { return None; }
        let autonomous_outposts = bytes.starts_with(b"LKG4");
        if autonomous_outposts { take(&mut bytes, 4)?; }
        let schema = match take(&mut bytes,4)? { b"LKG1"=>1,b"LKG2"=>2,b"LKG3"=>3,_=>return None };
        let len = u32::from_le_bytes(take(&mut bytes, 4)?.try_into().ok()?) as usize;
        let civilization = CivilizationState::from_bytes(take(&mut bytes, len)?).ok()?;
        let count = take(&mut bytes, 1)?[0] as usize;
        if civilization.seed != seed
            || count > MAX_SETTLEMENTS
            || civilization.polis.len() != count
            || !civilization.validate()
        {
            return None;
        }
        let in_bounds = |(x, y): (u16, u16)| x < side && y < side;
        if civilization.polis.iter().any(|p| !in_bounds(p.site))
            || civilization
                .inhabitants
                .iter()
                .any(|c| !in_bounds((c.x, c.y)))
            || civilization
                .buildings
                .iter()
                .any(|b| !in_bounds((b.x, b.y)))
            || civilization.ledger.iter().any(|(pos, _)| !in_bounds(*pos))
        {
            return None;
        }
        let mut cultures = BTreeMap::new();
        let mut prev = 0;
        for _ in 0..count {
            let id = u32::from_le_bytes(take(&mut bytes, 4)?.try_into().ok()?);
            if id <= prev || civilization.polis.get(SettlementId(id)).is_none() {
                return None;
            }
            prev = id;
            cultures.insert(
                SettlementId(id),
                Culture::from_byte(take(&mut bytes, 1)?[0])?,
            );
        }
        let count = take(&mut bytes, 1)?[0] as usize;
        if count > MAX_LAIRS {
            return None;
        }
        let mut lairs: Vec<Lair> = Vec::with_capacity(count);
        for _ in 0..count {
            let x = u16::from_le_bytes(take(&mut bytes, 2)?.try_into().ok()?);
            let y = u16::from_le_bytes(take(&mut bytes, 2)?.try_into().ok()?);
            let active = match take(&mut bytes, 1)?[0] {
                0 => false,
                1 => true,
                _ => return None,
            };
            let guardian = u64::from_le_bytes(take(&mut bytes, 8)?.try_into().ok()?);
            let kind = if schema == 3 { LairKind::from_byte(take(&mut bytes,1)?[0])? } else { LairKind::Wisp };
            if x == 0
                || y == 0
                || x >= side.saturating_sub(1)
                || y >= side.saturating_sub(1)
                || guardian == 0
                || lairs.iter().any(|l| {
                    l.guardian == guardian || distance((l.x, l.y), (x, y)) <= 2 * u32::from(LAIR_RADIUS)
                })
                || civilization
                    .polis
                    .iter()
                    .any(|p| distance(p.site, (x, y)) <= u32::from(LAIR_RADIUS))
            {
                return None;
            }
            lairs.push(Lair { x, y, active, kind, guardian });
        }
        let has_expedition = match schema {
            1 => false,
            2 => true,
            _ => {
                if !lairs.iter().any(|l|l.kind == LairKind::ProwlerDen) { return None; }
                match take(&mut bytes,1)?[0] { 0=>false, 1=>true, _=>return None }
            }
        };
        let expedition = if has_expedition {
            if cultures.len() >= MAX_SETTLEMENTS || side < 64 { return None; }
            let e = expedition::Expedition::decode(take(&mut bytes,29)?,&civilization,side)?;
            if lairs.iter().any(|l|distance((l.x,l.y),e.target())<=u32::from(LAIR_RADIUS)) {return None;}
            Some(e)
        } else {None};
        if !bytes.is_empty() { return None; }
        let next = Self { civilization, cultures, lairs, expedition, autonomous_outposts };
        if next.pinned_regions(side).len() > MAX_PINNED_REGIONS {
            return None;
        }
        Some(next)
    }
}

fn demon_site(cell: RegionCell) -> bool {
    cell.biome == BiomeKind::AetherGrove && cell.magic >= DEMON_MAGIC_MIN
}

fn realm_tile(world: &OmnisphereWorld, x: u16, y: u16) -> Option<RegionCell> {
    let coord = RegionCoord::from_tile(x, y);
    if !world.in_bounds(x, y) {
        return None;
    }
    if world.cache.get(coord).is_none() && !world.cache.archived_dirty.contains_key(&coord) {
        // Use the same pristine tile recipe as a real load, without changing
        // LRU order or archive membership for a rejected command.
        return Some(
            crate::omnisphere::region_cache::ResidentRegion::generate(&world.settings, coord, 0)
                .cells[RegionCoord::local_index(x, y)],
        );
    }
    world.sample_or_cached(x, y)
}
fn passable(cell: RegionCell) -> bool {
    !cell.biome.is_water() && cell.water <= u16::from(WADE_MAX) && cell.fire == 0 && cell.lava == 0
}
fn distance(a: (u16, u16), b: (u16, u16)) -> u32 {
    u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1))
}
fn insert_regions(regions: &mut BTreeSet<RegionCoord>, (x, y): (u16, u16), radius: u16, side: u16) {
    let min = RegionCoord::from_tile(x.saturating_sub(radius), y.saturating_sub(radius));
    let max = RegionCoord::from_tile(
        x.saturating_add(radius).min(side - 1),
        y.saturating_add(radius).min(side - 1),
    );
    for ry in min.ry..=max.ry {
        for rx in min.rx..=max.rx {
            regions.insert(RegionCoord { rx, ry });
        }
    }
}

struct RealmSurface {
    seed: u64,
    tick: u64,
    tiles: BTreeMap<(u16, u16), (SurfaceTile, Biome)>,
}
impl RealmSurface {
    fn new(world: &OmnisphereWorld, sites: impl Iterator<Item = (u16, u16)>) -> Self {
        let mut tiles = BTreeMap::new();
        for (wx, wy) in sites {
            for y in wy.saturating_sub(RADIUS)..=wy.saturating_add(RADIUS).min(world.side() - 1) {
                for x in wx.saturating_sub(RADIUS)..=wx.saturating_add(RADIUS).min(world.side() - 1)
                {
                    if let Some(cell) = world.sample_or_cached(x, y) {
                        tiles.entry((x, y)).or_insert_with(|| survey::project_cell(cell));
                    }
                }
            }
        }
        Self {
            seed: world.settings.seed,
            tick: world.tick,
            tiles,
        }
    }
}
impl WorldSurfaceAccess for RealmSurface {
    fn world_seed(&self) -> u64 {
        self.seed
    }
    fn tick_count(&self) -> u64 {
        self.tick
    }
    fn is_loaded(&self, x: u16, y: u16) -> bool {
        self.tiles.contains_key(&(x, y))
    }
    fn live_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        self.tiles.get(&(x, y)).map(|t| &t.0)
    }
    // Pantheon snapshots a finite stock on first access; later calls use its
    // conserved ledger, never recreate stock because the camera moved.
    fn baseline_tile(&self, x: u16, y: u16) -> Option<&SurfaceTile> {
        self.live_tile(x, y)
    }
    fn baseline_biome(&self, x: u16, y: u16) -> Option<Biome> {
        self.tiles.get(&(x, y)).map(|t| t.1)
    }
    fn loaded_regions(&self) -> Vec<SurfaceRegion> {
        self.tiles
            .keys()
            .map(|&(x, y)| SurfaceRegion::containing(x, y))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilization::polis::ResourceKind,
        cosmogenesis::{WorldGenSettings, WorldSizePreset},
    };

    fn realm() -> OmnisphereWorld {
        let settings = WorldGenSettings {
            seed: 4507,
            size: WorldSizePreset::Tiny,
            ..WorldGenSettings::default()
        };
        let mut world = OmnisphereWorld::new(settings, 48);
        for y in 95..154 {
            for x in 95..154 {
                let cell = world.cell_mut(x, y).unwrap();
                *cell = RegionCell {
                    biome: if (x + y) % 3 == 0 {
                        BiomeKind::TemperateForest
                    } else {
                        BiomeKind::Grassland
                    },
                    elevation: 128,
                    moisture: 128,
                    temperature: 128,
                    water: 0,
                    fire: 0,
                    lava: 0,
                    forage: 70,
                    timber: 65,
                    fertility: 128,
                    magic: 80,
                    modified: true,
                    ..RegionCell::default()
                };
            }
        }
        world
    }

    #[test]
    fn founders_live_on_one_surface_and_round_trip() {
        let mut world = realm();
        let mut kin = LivingKingdoms::new(world.settings.seed);
        let human = kin.found(&mut world, Culture::Human, 112, 112).unwrap();
        let dwarf = kin.found(&mut world, Culture::Dwarf, 140, 140).unwrap();
        assert_eq!(kin.culture(human), Some(Culture::Human));
        assert_eq!(kin.culture(dwarf), Some(Culture::Dwarf));
        assert_eq!(
            kin.civilization()
                .polis
                .get(human)
                .unwrap()
                .population_count,
            3
        );
        assert_eq!(
            kin.civilization()
                .polis
                .get(dwarf)
                .unwrap()
                .population_count,
            5
        );
        assert!(
            kin.civilization()
                .polis
                .get(human)
                .unwrap()
                .inventory
                .get(ResourceKind::Food)
                > 0
        );
        assert_eq!(
            kin.found(&mut world, Culture::Dwarf, 113, 113),
            Err(FoundError::TooCloseToExisting)
        );
        world.cell_mut(141, 112).unwrap().water = 90;
        assert_eq!(
            kin.found(&mut world, Culture::Human, 141, 112),
            Err(FoundError::Impassable)
        );
        let eco = BiosphereEcosystem::new(world.settings.seed, world.side(), 64);
        let mut gathered = 0;
        for _ in 0..20 {
            kin.refresh_residency(&mut world);
            world.tick += 1;
            let report = kin.step(&mut world, &eco);
            gathered += report.food_delivered + report.wood_delivered;
        }
        assert!(gathered > 0, "workers never brought real stock home");
        assert!(kin.civilization().validate());
        let packed = kin.encode_checkpoint();
        let saved =
            LivingKingdoms::decode_checkpoint(&packed, world.settings.seed, world.side()).unwrap();
        assert!(saved.encode_checkpoint() == kin.encode_checkpoint());
        let mut trailing = packed.clone();
        trailing.push(0);
        assert!(
            LivingKingdoms::decode_checkpoint(&trailing, world.settings.seed, world.side())
                .is_none()
        );
        assert!(LivingKingdoms::decode_checkpoint(&packed, 123, world.side()).is_none());
        assert!(LivingKingdoms::decode_checkpoint(&packed, world.settings.seed, 128).is_none());
    }

    #[test]
    fn wisp_lair_spends_magic_drains_real_forage_then_goes_dormant_in_flood() {
        let mut world = realm();
        let mut kin = LivingKingdoms::new(world.settings.seed);
        let mut eco = BiosphereEcosystem::new(world.settings.seed, world.side(), 64);
        let site = (128, 128);
        kin.place_lair(&mut world, &mut eco, site.0, site.1)
            .unwrap();
        assert_eq!(eco.creatures.len(), 1);
        assert_eq!(world.sample_or_cached(site.0, site.1).unwrap().magic, 56);
        let before = world.sample_or_cached(130, 128).unwrap().forage;
        let far = world.sample_or_cached(131, 128).unwrap().forage;
        world.tick = 4;
        kin.step(&mut world, &eco);
        assert_eq!(world.sample_or_cached(130, 128).unwrap().forage, before - 1);
        assert_eq!(world.sample_or_cached(131, 128).unwrap().forage, far);
        world.cell_mut(site.0, site.1).unwrap().water = 80;
        world.tick = 8;
        kin.step(&mut world, &eco);
        assert!(!kin.lairs()[0].active);
        assert_eq!(world.sample_or_cached(130, 128).unwrap().forage, before - 1);
        let saved = LivingKingdoms::decode_checkpoint(
            &kin.encode_checkpoint(),
            world.settings.seed,
            world.side(),
        )
        .unwrap();
        assert!(saved.encode_checkpoint() == kin.encode_checkpoint());
    }

    #[test]
    fn seed_4507_has_actually_buildable_native_sites() {
        let settings = WorldGenSettings {
            seed: 4507,
            size: WorldSizePreset::Tiny,
            ..WorldGenSettings::default()
        };
        let mut world = OmnisphereWorld::new(settings, 48);
        world.stream_around_camera(128, 128, 2);
        let mut kin = LivingKingdoms::new(4507);
        let eco = BiosphereEcosystem::new(4507, world.side(), 64);
        let mut places = Vec::new();
        for culture in [Culture::Human, Culture::Dwarf] {
            'search: for dist in 0..=52u16 {
                for y in 128 - dist..=128 + dist {
                    for x in 128 - dist..=128 + dist {
                        if (x.abs_diff(128).max(y.abs_diff(128))) != dist {
                            continue;
                        }
                        if places
                            .iter()
                            .any(|&(px, py)| distance((px, py), (x, y)) < 12)
                        {
                            continue;
                        }
                        if let Some(c) = world.sample_or_cached(x, y)
                            && passable(c)
                            && c.forage >= 8
                            && (-2..=2i16).any(|dy| {
                                (-2..=2i16).any(|dx| {
                                    world
                                        .sample_or_cached(
                                            x.checked_add_signed(dx).unwrap(),
                                            y.checked_add_signed(dy).unwrap(),
                                        )
                                        .is_some_and(|n| passable(n) && n.timber >= 8)
                                })
                            })
                            && let Ok(id) = kin.found(&mut world, culture, x, y)
                        {
                            assert_eq!(kin.culture(id), Some(culture));
                            places.push((x, y));
                            break 'search;
                        }
                    }
                }
            }
        }
        assert_eq!(places.len(), 2);
        let start = std::time::Instant::now();
        for _ in 0..16 {
            kin.refresh_residency(&mut world);
            world.tick += 1;
            kin.step(&mut world, &eco);
        }
        eprintln!(
            "Native seed 4507 Tiny sites: {places:?}; projected civ timings for 16 synthetic clock ticks: {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn goblin_and_demon_keep_real_roles_paid_magic_and_stable_save_ids() {
        use crate::civilization::hominis::Occupation;
        let mut world = realm();
        let mut kin = LivingKingdoms::new(world.settings.seed);
        let mut eco = BiosphereEcosystem::new(world.settings.seed, world.side(), 64);
        let culture_cases = [
            (Culture::Human, 100, 100), (Culture::Dwarf, 111, 100),
            (Culture::Elf, 122, 100), (Culture::Orc, 133, 100),
        ];
        for (culture, x, y) in culture_cases {
            kin.found(&mut world, culture, x, y).unwrap();
        }
        let legacy_bytes = kin.encode_checkpoint();
        assert_eq!(LivingKingdoms::decode_checkpoint(&legacy_bytes, world.settings.seed, world.side())
            .unwrap().encode_checkpoint(), legacy_bytes);

        assert!(kin.action(&mut world, &mut eco, 5, 144, 100).contains("Goblin founded"));
        let goblin = kin.civilization.polis.settlement_at_tile(144, 100).unwrap();
        assert_eq!(kin.culture(goblin.id), Some(Culture::Goblin));
        assert_eq!(goblin.priorities.trade_weight, 70);
        assert_eq!(goblin.inventory.goods, 0);
        assert!(kin.civilization.inhabitants.iter().any(|worker|
            worker.settlement_id == goblin.id && worker.occupation == Occupation::Trader));

        fn rejection_state(world: &OmnisphereWorld, kin: &LivingKingdoms)
            -> (u64, Vec<u8>, Vec<(RegionCoord, u64)>) {
            (world.state_hash(), kin.encode_checkpoint(),
                world.cache.iter_resident().map(|(&coord, region)|
                    (coord,region.last_access_seq)).collect())
        }
        let before = rejection_state(&world,&kin);
        assert_eq!(kin.found(&mut world,Culture::Demon,140,130),Err(FoundError::Impassable),
            "magic alone does not make a non-Grove tile a demon site");
        assert_eq!(rejection_state(&world,&kin),before);
        let site = world.cell_mut(140,130).unwrap();
        site.biome=BiomeKind::AetherGrove;
        site.magic=DEMON_MAGIC_MIN-1;
        let before = rejection_state(&world,&kin);
        assert!(kin.action(&mut world,&mut eco,6,140,130).contains("64 magic"));
        assert_eq!(rejection_state(&world,&kin),before);
        let site = world.cell_mut(140,130).unwrap();
        site.magic=DEMON_MAGIC_MIN;
        site.water=90;
        let before = rejection_state(&world,&kin);
        assert_eq!(kin.found(&mut world,Culture::Demon,140,130),Err(FoundError::Impassable));
        assert_eq!(rejection_state(&world,&kin),before);
        world.cell_mut(140,130).unwrap().water=0;
        assert!(kin.action(&mut world,&mut eco,6,140,130).contains("Spent 48 site magic"));
        let demon = kin.civilization.polis.settlement_at_tile(140,130).unwrap();
        assert_eq!(kin.culture(demon.id),Some(Culture::Demon));
        assert_eq!(demon.priorities.defense_weight,45);
        assert!(kin.civilization.inhabitants.iter().any(|worker|
            worker.settlement_id == demon.id && worker.occupation == Occupation::Healer));
        assert_eq!(world.sample_or_cached(140,130).unwrap().magic,DEMON_MAGIC_MIN-DEMON_MAGIC_COST);
        assert!(eco.creatures.is_empty());
        assert_eq!(kin.civilization.polis.len(),6);
        let bytes=kin.encode_checkpoint();
        let mut reopen = LivingKingdoms::decode_checkpoint(&bytes,world.settings.seed,world.side()).unwrap();
        assert_eq!(reopen.encode_checkpoint(),bytes);
        world.tick += 1;
        assert_eq!(kin.step(&mut world,&eco),reopen.step(&mut world,&eco));
        assert_eq!(kin.encode_checkpoint(),reopen.encode_checkpoint());
    }

    #[test]
    fn dispersed_claims_cannot_exceed_the_48_region_working_set() {
        let mut world=realm();
        let mut kin=LivingKingdoms::new(world.settings.seed);
        for (x,y) in [(32,32),(96,32),(160,32),(224,32),(32,96)] {
            *world.cell_mut(x,y).unwrap()=RegionCell {
                biome:BiomeKind::Grassland,water:0,fire:0,lava:0,..RegionCell::default()
            };
            kin.found(&mut world,Culture::Human,x,y).unwrap();
        }
        for (i,(x,y)) in [(96,96),(160,96),(224,96),(32,160),(96,160),(160,160),(224,160)].into_iter().enumerate() {
            kin.lairs.push(Lair {x,y,active:false,kind:LairKind::Wisp,guardian:i as u64+1});
        }
        assert_eq!(kin.pinned_regions(world.side()).len(),MAX_PINNED_REGIONS);
        *world.cell_mut(32,224).unwrap()=RegionCell {
            biome:BiomeKind::AetherGrove,magic:80,water:0,fire:0,lava:0,..RegionCell::default()
        };
        let before=kin.encode_checkpoint();
        assert_eq!(kin.found(&mut world,Culture::Demon,32,224),Err(FoundError::CapacityReached));
        let mut eco=BiosphereEcosystem::new(world.settings.seed,world.side(),64);
        assert!(kin.place_lair(&mut world,&mut eco,32,224).unwrap_err().contains("region budget"));
        assert!(eco.creatures.is_empty());
        assert_eq!(world.sample_or_cached(32,224).unwrap().magic,80);
        assert_eq!(kin.encode_checkpoint(),before);
        assert!(LivingKingdoms::decode_checkpoint(&before,world.settings.seed,world.side()).is_some());
    }
}
