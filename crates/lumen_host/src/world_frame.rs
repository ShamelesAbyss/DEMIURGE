//! Bounded, reusable EIDOLITH render packets for the seeded terrain view.
//!
//! The world tile window and its pixel projection are independent. Changing
//! only the latter does not require refilling or reuploading the tile arrays.
use crate::{
    climate_view::{self, MAX_VIEW_SIDE},
    observatory_panel::{self, ObservatoryHit, ObservatoryTab},
    titanheart_budget::{RenderBudgetReport, RenderProfile},
    world_camera::{WORLD_SIDE, WorldCamera, WorldViewport},
};

use demiurge_core::{
    biome_field::Biome,
    civilization::{
        CivilizationState,
        ids::{InhabitantId, SettlementId},
        surface_access::SingleRegionSurface,
    },
    civilization_snapshot, lab_snapshot, settlement_snapshot,
    settlement::{CampCondition, Settlement},
    brush_mask::{Brush, Tile},
    terrain_edits::{EditError, EditReceipt, TerrainEdits},
    sim_clock::{SimClock, SimRate},
    wildlife_grid::{AnimalId, SpawnError, Species},
    surface_dynamics::Weather,
    surface_region::{DrainReceipt, MeteorReceipt, REGION_SIDE, SurfaceInput, SurfaceRegion, WATER_BRUSH_MAX_CELLS, WATER_BRUSH_MAX_RADIUS},
};

pub const DEFAULT_WORLD_SEED: u64 = 4507;
const MAX_CELLS: usize = MAX_VIEW_SIDE as usize * MAX_VIEW_SIDE as usize;
const FULL_LIGHT: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    x: u16,
    y: u16,
    cols: u16,
    rows: u16,
}

impl Window {
    fn from_viewport(v: &WorldViewport) -> Self {
        Self {
            x: v.offset_x,
            y: v.offset_y,
            cols: v.cols,
            rows: v.rows,
        }
    }

    fn count(self) -> Option<usize> {
        if !(1..=MAX_VIEW_SIDE).contains(&self.cols)
            || !(1..=MAX_VIEW_SIDE).contains(&self.rows)
            || self.x.checked_add(self.cols).is_none_or(|n| n > WORLD_SIDE)
            || self.y.checked_add(self.rows).is_none_or(|n| n > WORLD_SIDE)
        {
            return None;
        }
        Some(usize::from(self.cols) * usize::from(self.rows))
    }
}

/// Stable payload with a per-frame screen transform. Borrowed buffers are
/// valid until the caller releases the shared borrow of `WorldView`.
pub struct WorldFrame<'a> {
    pub viewport: WorldViewport,
    pub terrain_ids: &'a [i16],
    pub light_levels: &'a [u8],
    /// Increments on a new world cell window, not on pure sub-tile transforms.
    /// Replacing the entire WorldView requires the consumer to invalidate its
    /// own data cache, as this counter is scoped to one view.
    pub data_revision: u64,
}

/// A fully validated replacement detached from all active host and render state.
pub struct PreparedRestore {
    terrain: TerrainEdits,
    surface: Option<SurfaceRegion>,
    wildlife: Option<crate::region_wildlife::RegionWildlife>,
    camp: Option<Settlement>,
    civilization: Option<CivilizationState>,
    camera: Option<WorldCamera>,
}

impl PreparedRestore {
    pub(crate) fn decode(snapshot: &[u8]) -> Option<Self> {
        if snapshot.starts_with(b"DME4") {
            let restored = civilization_snapshot::restore_any(snapshot).ok()?;
            let (surface, wildlife, camera) = match restored.experiment {
                Some((region, grid)) => {
                    let wildlife = crate::region_wildlife::RegionWildlife::restore(grid, &region)?;
                    let (x, y) = region.origin();
                    let camera = WorldCamera::centered_on(x + REGION_SIDE / 2, y + REGION_SIDE / 2)?;
                    (Some(region), Some(wildlife), Some(camera))
                }
                None => (None, None, None),
            };
            return Some(Self {
                terrain: restored.terrain,
                surface,
                wildlife,
                camp: None,
                civilization: restored.civilization,
                camera,
            });
        }
        let restored = settlement_snapshot::restore(snapshot).ok()?;
        let validated = restored.lab;
        let (surface, wildlife, camera) = match validated.experiment {
            Some((region, grid)) => {
                let wildlife = crate::region_wildlife::RegionWildlife::restore(grid, &region)?;
                let (x, y) = region.origin();
                let camera = WorldCamera::centered_on(x + REGION_SIDE / 2, y + REGION_SIDE / 2)?;
                (Some(region), Some(wildlife), Some(camera))
            }
            None => (None, None, None),
        };
        Some(Self {
            terrain: validated.terrain,
            surface,
            wildlife,
            camp: restored.camp,
            civilization: None,
            camera,
        })
    }
}

const RAIN_MARK: [f32; 4] = [0.49, 0.88, 1.0, 0.91];
const DRAIN_MARK: [f32; 4] = [0.57, 1.0, 0.67, 0.91];

const QUENCH_MARK: [f32; 4] = [0.78, 0.67, 1.0, 0.91];

/// Only an in-memory receipt from the last successful bounded brush.
struct BrushMark {
    color: [f32; 4],
    cells: [Option<Tile>; WATER_BRUSH_MAX_CELLS],
}

type BrushBefore = [Option<(Tile, u16)>; WATER_BRUSH_MAX_CELLS];

fn water_level(tile: &demiurge_core::surface_dynamics::SurfaceTile) -> u16 { tile.water }
fn has_flame(tile: &demiurge_core::surface_dynamics::SurfaceTile) -> u16 { u16::from(tile.burning) }

fn brush_before(
    region: &SurfaceRegion, center: Tile, radius: u8,
    sample: fn(&demiurge_core::surface_dynamics::SurfaceTile) -> u16,
) -> Option<BrushBefore> {
    let mut before = [None; WATER_BRUSH_MAX_CELLS];
    for (slot, cell) in before.iter_mut().zip(SurfaceRegion::water_brush_radius(radius)?.tiles(center).ok()?) {
        *slot = region.tile(cell.x, cell.y).map(|value| (cell, sample(value)));
    }
    Some(before)
}

impl BrushMark {
    fn changed(
        region: &SurfaceRegion, old: BrushBefore,
        sample: fn(&demiurge_core::surface_dynamics::SurfaceTile) -> u16, color: [f32; 4],
    ) -> Option<Self> {
        let cells = old.map(|entry| entry.and_then(|(tile, value)| {
            region.tile(tile.x, tile.y).filter(|after| sample(after) != value).map(|_| tile)
        }));
        cells.iter().any(Option::is_some).then_some(Self { color, cells })
    }
}

/// A seeded terrain with bounded player edits and a mutable camera, with
/// preallocated host buffers. Construct outside the frame hot path.
pub struct WorldView {
    terrain_state: TerrainEdits,
    composited_edit_revision: u64,
    surface: Option<SurfaceRegion>,
    wildlife: Option<crate::region_wildlife::RegionWildlife>,
    camp: Option<Settlement>,
    civilization: Option<CivilizationState>,
    camp_inspector_open: bool,
    camp_population_change: i8,
    observatory_settlement: Option<SettlementId>,
    observatory_citizen: Option<InhabitantId>,
    observatory_tab: ObservatoryTab,
    render_profile: RenderProfile,
    daynight_enabled: bool,
    composited_daynight: bool,
    wildlife_inspection: Option<AnimalId>,
    terrain_survey: Option<(Tile, Biome)>,
    surface_revision: u64,
    composited_surface_revision: u64,
    camera: WorldCamera,
    selected_tool: u8,
    biome_brush: Option<Biome>,
    biome_brush_square: bool,
    paint_radius: u8,
    water_radius: u8,
    clock: SimClock,
    window: Option<Window>,
    base_terrain: Box<[i16]>,
    terrain: Box<[i16]>,
    light: Box<[u8]>,
    data_revision: u64,
    water_mark: Option<BrushMark>,
}

impl Default for WorldView {
    fn default() -> Self {
        Self::new(DEFAULT_WORLD_SEED)
    }
}

impl WorldView {
    pub fn new(seed: u64) -> Self {
        Self {
            terrain_state: TerrainEdits::new(seed),
            composited_edit_revision: 0,
            surface: None,
            wildlife: None,
            camp: None,
            civilization: None,
            camp_inspector_open: false,
            camp_population_change: 0,
            observatory_settlement: None,
            observatory_citizen: None,
            observatory_tab: ObservatoryTab::Overview,
            render_profile: RenderProfile::Balanced,
            daynight_enabled: false,
            composited_daynight: false,
            wildlife_inspection: None,
            terrain_survey: None,
            surface_revision: 0,
            composited_surface_revision: 0,
            camera: WorldCamera::default(),
            selected_tool: 0,
            biome_brush: None,
            biome_brush_square: false,
            paint_radius: 1,
            water_radius: 1,
            clock: SimClock::default(),
            window: None,
            base_terrain: vec![0; MAX_CELLS].into_boxed_slice(),
            terrain: vec![0; MAX_CELLS].into_boxed_slice(),
            light: vec![FULL_LIGHT; MAX_CELLS].into_boxed_slice(),
            data_revision: 0,
            water_mark: None,
        }
    }

    pub fn pan(&mut self, dx: f32, dy: f32, width: i32, height: i32) -> Option<()> {
        self.camera.pan(dx, dy, width, height)
    }

    pub fn zoom_at(
        &mut self,
        factor: f32,
        anchor_x: f32,
        anchor_y: f32,
        width: i32,
        height: i32,
    ) -> Option<()> {
        self.camera
            .zoom_at(factor, anchor_x, anchor_y, width, height)
    }

    pub(crate) fn snapshot_edits(&self) -> Option<Vec<u8>> {
        if let (Some(surface), Some(wildlife), Some(civ)) =
            (&self.surface, &self.wildlife, &self.civilization)
        {
            return civilization_snapshot::snapshot(
                &self.terrain_state, surface, wildlife.grid(), civ,
            ).ok();
        }
        match (&self.surface, &self.wildlife, &self.camp) {
            (None, None, None) => Some(self.terrain_state.snapshot()),
            (Some(surface), Some(wildlife), Some(camp)) =>
                settlement_snapshot::snapshot(&self.terrain_state, surface, wildlife.grid(), camp).ok(),
            (Some(surface), Some(wildlife), None) => {
                lab_snapshot::snapshot(&self.terrain_state, surface, wildlife.grid()).ok()
            }
            _ => None,
        }
    }

    pub(crate) fn restore_edits(&mut self, snapshot: &[u8]) -> bool {
        let Some(prepared) = PreparedRestore::decode(snapshot) else { return false; };
        self.install_restore(prepared);
        true
    }

    pub(crate) fn install_restore(&mut self, prepared: PreparedRestore) {
        self.terrain_state = prepared.terrain;
        self.surface = prepared.surface;
        self.wildlife = prepared.wildlife;
        self.camp = prepared.camp;
        self.civilization = prepared.civilization;
        self.camp_population_change = 0;
        self.camp_inspector_open = false;
        self.observatory_settlement = None;
        self.observatory_citizen = None;
        self.observatory_tab = ObservatoryTab::Overview;
        self.composited_daynight = !self.daynight_enabled;
        self.terrain_survey = None;
        self.wildlife_inspection = None; // Stable IDs are scoped to one loaded world.
        if let Some(camera) = prepared.camera { self.camera = camera; }
        self.surface_revision = 0;
        self.clock = SimClock::default();
        self.water_mark = None;
        self.selected_tool = 0; // Pan; no armed brush on the newly opened world.
        self.paint_radius = 1;
        self.water_radius = 1;
        self.biome_brush = None;
        self.biome_brush_square = false;
        self.window = None; // even equivalent revision numbers can describe different cells
    }

    pub fn civilization(&self) -> Option<&CivilizationState> {
        self.civilization.as_ref()
    }

    pub fn render_profile(&self) -> RenderProfile {
        self.render_profile
    }

    pub fn set_render_profile(&mut self, profile: RenderProfile) {
        self.render_profile = profile;
    }

    pub fn daynight_enabled(&self) -> bool {
        self.daynight_enabled
    }

    pub fn set_daynight_enabled(&mut self, enabled: bool) {
        self.daynight_enabled = enabled;
    }

    pub fn daylight(&self) -> f32 {
        let tick = self
            .civilization
            .as_ref()
            .map(|c| c.tick)
            .or_else(|| self.surface.as_ref().map(SurfaceRegion::tick_count))
            .unwrap_or(0);
        crate::lumen_lighting::daylight_for_tick(tick, self.daynight_enabled)
    }

    pub fn set_logos_neural(&mut self, enabled: bool) -> bool {
        let Some(civ) = self.civilization.as_mut() else { return false; };
        civ.neural_enabled = enabled;
        for c in &mut civ.inhabitants {
            c.logos.enabled = enabled;
        }
        true
    }

    /// Explicitly upgrades a legacy single-camp or empty Lab world into `DME4`
    /// multi-settlement Pantheon civilization mode.
    pub fn upgrade_to_pantheon(&mut self) -> bool {
        if self.civilization.is_some() {
            return true;
        }
        let Some(region) = self.surface.as_ref() else {
            return false;
        };
        let seed = self.terrain_state.seed();
        let civ = if let Some(camp) = self.camp.take() {
            CivilizationState::migrate_legacy_camp(seed, region, &camp)
        } else {
            let mut empty = CivilizationState::new(seed);
            empty.tick = region.tick_count();
            empty
        };
        if self.camp_inspector_open {
            self.observatory_settlement = civ.polis.iter().next().map(|s| s.id);
            self.camp_inspector_open = false;
        }
        self.civilization = Some(civ);
        self.composited_daynight = !self.daynight_enabled;
        true
    }

    pub(crate) fn legacy_camp_finder_row(&self) -> Option<((u16,u16),u8)> {
        self.camp.as_ref().map(|camp|(camp.site(),camp.population()))
    }

    pub(crate) fn focus_settlement(&mut self, id: SettlementId) -> bool {
        // Zero is reserved for the old single-camp format; real civilization IDs start at one.
        let site = if id.0 == 0 {
            self.legacy_camp_finder_row().map(|row| row.0)
        } else {
            self.civilization.as_ref().and_then(|c| c.polis.get(id)).map(|s| s.site)
        };
        let Some(site) = site else { return false; };
        if !self.camera.recenter(site.0,site.1) { return false; }
        self.select_tool(0); // disarm any active terrain/weather brush
        self.observatory_settlement = (id.0 != 0).then_some(id);
        self.observatory_citizen = None;
        self.observatory_tab = ObservatoryTab::Overview;
        self.camp_inspector_open = id.0 == 0;
        self.wildlife_inspection = None;
        self.terrain_survey = None;
        true
    }

    pub(crate) fn observatory_open(&self) -> bool {
        self.observatory_settlement.is_some() || self.observatory_citizen.is_some()
    }

    #[cfg(test)]
    pub(crate) fn observatory_settlement(&self) -> Option<SettlementId> {
        self.observatory_settlement
    }

    #[cfg(test)]
    pub(crate) fn observatory_citizen(&self) -> Option<InhabitantId> {
        self.observatory_citizen
    }

    #[cfg(test)]
    pub(crate) fn observatory_tab(&self) -> ObservatoryTab {
        self.observatory_tab
    }

    pub(crate) fn hit_observatory_at_pixel(
        &mut self, width: i32, height: i32, x: f32, y: f32,
    ) -> bool {
        let Some(civ) = self.civilization.as_ref() else { return false; };
        if self.observatory_citizen.is_some()
            && observatory_panel::contains_citizen_observatory(width, height, x, y)
        {
            self.observatory_citizen = None;
            return true;
        }
        if let Some(sid) = self.observatory_settlement {
            let has_multi = civ.polis.len() >= 2;
            if let Some(hit) = observatory_panel::hit_settlement_observatory(width, height, x, y, has_multi) {
                match hit {
                    ObservatoryHit::SwitchTab(tab) => {
                        self.observatory_tab = tab;
                    }
                    ObservatoryHit::CycleSettlement => {
                        let ids: Vec<SettlementId> = civ.polis.iter().map(|s| s.id).collect();
                        if let Some(pos) = ids.iter().position(|&id| id == sid) {
                            self.observatory_settlement = Some(ids[(pos + 1) % ids.len()]);
                        } else if let Some(&first) = ids.first() {
                            self.observatory_settlement = Some(first);
                        }
                    }
                    ObservatoryHit::Dismiss => {
                        self.observatory_settlement = None;
                    }
                }
                return true;
            }
        }
        false
    }

    pub(crate) fn inspect_civilization_at_tile(&mut self, x: u16, y: u16) -> bool {
        let Some(civ) = self.civilization.as_ref() else { return false; };
        if let Some(c) = civ.inhabitants.iter().find(|c| c.x == x && c.y == y) {
            let cid = c.id;
            self.observatory_citizen = if self.observatory_citizen == Some(cid) { None } else { Some(cid) };
            if self.observatory_citizen.is_some() {
                self.observatory_settlement = None;
                self.camp_inspector_open = false;
                self.wildlife_inspection = None;
                self.terrain_survey = None;
            }
            return true;
        }
        let settlement_hit = civ
            .polis
            .iter()
            .find(|s| s.site == (x, y))
            .map(|s| s.id)
            .or_else(|| civ.buildings.iter().find(|b| b.x == x && b.y == y).map(|b| b.settlement_id));
        if let Some(sid) = settlement_hit {
            self.observatory_settlement = if self.observatory_settlement == Some(sid) { None } else { Some(sid) };
            if self.observatory_settlement.is_some() {
                self.observatory_citizen = None;
                self.camp_inspector_open = false;
                self.wildlife_inspection = None;
                self.terrain_survey = None;
            }
            return true;
        }
        false
    }

    pub(crate) fn emit_observatory(&self, width: i32, height: i32, out: &mut [[f32; 16]]) -> usize {
        let Some(civ) = self.civilization.as_ref() else { return 0; };
        if let Some(cid) = self.observatory_citizen {
            let citizen = civ.inhabitants.iter().find(|c| c.id == cid);
            return observatory_panel::compose_citizen_observatory(width, height, civ, cid, citizen, out);
        }
        if let Some(sid) = self.observatory_settlement {
            return observatory_panel::compose_settlement_observatory(
                width, height, civ, sid, self.observatory_tab, out,
            );
        }
        0
    }

    pub(crate) fn emit_civilization_scene_v2(
        &self,
        width: i32,
        height: i32,
        quads: &mut [[f32; 16]],
        flags: &mut [i32],
    ) -> usize {
        let (Some(civ), Some(v)) = (self.civilization.as_ref(), self.viewport(width, height)) else {
            return 0;
        };
        let mut report = RenderBudgetReport::default();
        crate::titanheart_budget::emit_civilization_scene(
            civ, &v, width, height, self.render_profile, self.daylight(), quads, flags, &mut report,
        )
    }

    /// Safe `DMR1` fallback when a caller requests the legacy `1024`-quad
    /// `dm_world_toolbar` stream while multi-settlement Pantheon mode is active.
    pub(crate) fn emit_civilization_dmr1_fallback(
        &self,
        width: i32,
        height: i32,
        quads: &mut [[f32; 16]],
        flags: &mut [i32],
    ) -> usize {
        use crate::settlement_atlas::{SettlementSprite, texturing_uv};
        let (Some(civ), Some(v)) = (self.civilization.as_ref(), self.viewport(width, height)) else {
            return 0;
        };
        let cap = quads.len().min(flags.len());
        let mut used = 0usize;
        for s in civ.polis.iter() {
            if used >= cap { break; }
            let fx = ((i32::from(s.site.0) - i32::from(v.offset_x)) as f32 + 0.5)
                .mul_add(v.tile_pitch, v.origin_x);
            let fy = ((i32::from(s.site.1) - i32::from(v.offset_y)) as f32 + 0.85)
                .mul_add(v.tile_pitch, v.origin_y);
            let edge = (v.tile_pitch * 1.35).floor().max(2.0);
            let left = (fx - edge * 0.5).floor();
            let bottom = fy.floor();
            if left + edge <= 0.0 || left >= width as f32 || bottom <= 0.0 || bottom - edge >= height as f32 {
                continue;
            }
            let kind = match (s.population_count == 0, s.inventory.wood > 0) {
                (false, false) => SettlementSprite::Camp,
                (false, true) => SettlementSprite::CampWithTimber,
                (true, false) => SettlementSprite::EmptyCamp,
                (true, true) => SettlementSprite::EmptyCampWithTimber,
            };
            let [u0, v0, u1, v1] = texturing_uv(kind);
            quads[used] = [left, bottom - edge, left + edge, bottom, u0, v0, u1, v1, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
            flags[used] = 1;
            used += 1;
        }
        // Emit lightweight citizen pips (`flag = 0`) so DMR1 callers stay compliant.
        for c in &civ.inhabitants {
            if used >= cap { break; }
            let cx = ((i32::from(c.x) - i32::from(v.offset_x)) as f32 + 0.5)
                .mul_add(v.tile_pitch, v.origin_x);
            let cy = ((i32::from(c.y) - i32::from(v.offset_y)) as f32 + 0.5)
                .mul_add(v.tile_pitch, v.origin_y);
            let r = (v.tile_pitch * 0.22).clamp(1.5, 5.0);
            if cx + r <= 0.0 || cx - r >= width as f32 || cy + r <= 0.0 || cy - r >= height as f32 {
                continue;
            }
            let [cr, cg, cb] = civ.polis.get(c.settlement_id).map_or([240, 220, 170], |s| s.heraldry.primary_rgb);
            quads[used] = [
                cx - r, cy - r, cx + r, cy + r, 0.0, 0.0, 0.0, 0.0,
                cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 1.0,
                cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 1.0,
            ];
            flags[used] = 0;
            used += 1;
        }
        used
    }

    pub(crate) fn center_lab(&mut self) -> bool {
        let Some((x, y)) = self.region_origin() else { return false; };
        let half = REGION_SIDE / 2;
        self.camera.recenter(x + half, y + half)
    }

    pub(crate) fn region_origin(&self) -> Option<(u16, u16)> {
        self.surface.as_ref().map(SurfaceRegion::origin)
    }

    pub(crate) fn emit_wildlife(
        &self, width: i32, height: i32, quads: &mut [[f32;16]], flags: &mut [i32],
    ) -> usize {
        match (&self.wildlife, self.viewport(width, height)) {
            (Some(wildlife), Some(viewport)) => {
                let n = wildlife.emit(&viewport,width,height,quads,flags);
                if n < quads.len().min(flags.len())
                    && let Some(animal) = self.wildlife_inspection.and_then(|id| wildlife.current_by_id(id))
                    && let Some(q) = crate::fauna_quad::projected_focus(&viewport,width,height,animal.x,animal.y)
                {
                    quads[n] = q;
                    flags[n] = crate::fauna_quad::FAUNA_QUAD_FLAG;
                    n + 1
                } else {
                    n
                }
            }
            _ => 0,
        }
    }

    pub(crate) fn found_camp(&mut self, x: u16, y: u16) -> Option<()> {
        let seed = self.terrain_state.seed();
        if let Some(civ) = self.civilization.as_mut() {
            let region = self.surface.as_ref()?;
            let access = SingleRegionSurface::new(seed, region);
            let existing = civ
                .polis
                .iter()
                .find(|s| s.site == (x, y))
                .map(|s| (s.id, s.is_abandoned()));
            let sid = match existing {
                Some((id, true)) => {
                    civ.reoccupy_settlement(&access, id).ok()?;
                    id
                }
                Some((_, false)) => return None,
                None => civ.found_settlement(&access, x, y, 3).ok()?,
            };
            self.observatory_settlement = Some(sid);
            self.observatory_citizen = None;
            self.camp_inspector_open = false;
            self.terrain_survey = None;
            self.wildlife_inspection = None;
            return Some(());
        }
        if let Some(existing_camp) = &mut self.camp {
            let region = self.surface.as_ref()?;
            if existing_camp.site() == (x, y) {
                existing_camp.reoccupy(region).ok()?;
                self.camp_population_change = 0;
                self.camp_inspector_open = true;
                self.terrain_survey = None;
                self.wildlife_inspection = None;
                return Some(());
            }
            // Transactional upgrade to multi-settlement Pantheon mode: only commit
            // if founding the second settlement succeeds (failed taps keep DME3 intact).
            let mut candidate = CivilizationState::migrate_legacy_camp(seed, region, existing_camp);
            let access = SingleRegionSurface::new(seed, region);
            let new_sid = candidate.found_settlement(&access, x, y, 3).ok()?;
            self.camp = None;
            self.civilization = Some(candidate);
            self.camp_population_change = 0;
            self.camp_inspector_open = false;
            self.observatory_settlement = Some(new_sid);
            self.observatory_citizen = None;
            self.terrain_survey = None;
            self.wildlife_inspection = None;
            self.composited_daynight = !self.daynight_enabled;
            return Some(());
        } else if let Some(region) = &self.surface {
            self.camp = Some(Settlement::found(region, x, y).ok()?);
        } else {
            let revision = self.surface_revision.checked_add(1)?;
            let region = SurfaceRegion::new(&self.terrain_state, x, y)?;
            let camp = Settlement::found(&region, x, y).ok()?;
            let wildlife = crate::region_wildlife::RegionWildlife::new(self.terrain_state.seed(), &region)?;
            self.surface = Some(region);
            self.wildlife = Some(wildlife);
            self.camp = Some(camp);
            self.surface_revision = revision;
        }
        self.camp_population_change = 0;
        self.camp_inspector_open = true;
        self.terrain_survey = None;
        self.wildlife_inspection = None;
        Some(())
    }

    pub(crate) fn abandoned_camp_at(&self, x: u16, y: u16) -> bool {
        if let Some(civ) = self.civilization.as_ref() {
            return civ.polis.iter().any(|s| s.site == (x, y) && s.is_abandoned());
        }
        self.camp.as_ref().is_some_and(|camp| camp.site() == (x,y) && camp.population() == 0)
    }

    pub(crate) fn toggle_camp_inspector_at_tile(&mut self, x: u16, y: u16) -> bool {
        if self.camp.as_ref().is_some_and(|camp| camp.site() == (x, y)) {
            self.camp_inspector_open = !self.camp_inspector_open;
            if self.camp_inspector_open {
                self.wildlife_inspection = None;
                self.terrain_survey = None;
            }
            return true;
        }
        false
    }

    pub(crate) fn dismiss_camp_inspector_at_pixel(
        &mut self, width: i32, height: i32, x: f32, y: f32,
    ) -> bool {
        if self.camp_inspector_open && crate::camp_panel::contains(width, height, x, y) {
            self.camp_inspector_open = false;
            return true;
        }
        false
    }

    pub(crate) fn inspect_wildlife_at_tile(&mut self, x: u16, y: u16) -> bool {
        let candidate = self.wildlife.as_ref().and_then(|w| w.id_at_tile(x,y));
        let next = if candidate == self.wildlife_inspection { None } else { candidate };
        let changed = next != self.wildlife_inspection;
        self.wildlife_inspection = next;
        if next.is_some() {
            self.camp_inspector_open = false;
            self.terrain_survey = None;
        }
        changed
    }

    pub(crate) fn dismiss_wildlife_inspector_at_pixel(
        &mut self, width: i32, height: i32, x: f32, y: f32,
    ) -> bool {
        if self.wildlife_inspection.is_some() && crate::camp_panel::contains_wildlife(width, height, x, y) {
            self.wildlife_inspection = None;
            return true;
        }
        false
    }

    fn survey_has_room(&self, width: i32, height: i32) -> bool {
        use crate::{camp_panel, terrain_toolbar};
        if !camp_panel::survey_supported(width,height)
            || self.selected_tool != 0 || self.biome_brush.is_some()
            || self.camp_inspector_open || self.wildlife_inspection.is_some()
        { return false; }
        // Production foreground capacity. Allow all world sprites, the lab
        // rim, and six spare glints before offering this optional card.
        let fauna = self.wildlife.as_ref().map_or(0, |w| w.grid().animals().len());
        terrain_toolbar::quad_count(width,height,0,self.clock_state()) + fauna
            + 8 + 6 + camp_panel::MAX_SURVEY_QUADS <= 1024
    }

    pub(crate) fn survey_vacant_tile(&mut self, width: i32, height: i32, x: u16, y: u16) -> bool {
        if !self.survey_has_room(width,height) { return false; }
        let tile = Tile { x, y };
        if self.terrain_survey.is_some_and(|(previous,_)| previous == tile) {
            self.terrain_survey = None;
            return true;
        }
        // Lab surface layers can hide the underlying biome. Its base is the
        // activation data, not the cosmetic atlas or current standing water.
        let Some(biome) = self.surface.as_ref().and_then(|r| r.baseline_biome(x,y))
            .or_else(|| self.terrain_state.biome_at(x,y)) else { return false; };
        self.terrain_survey = Some((tile,biome));
        true
    }

    pub(crate) fn dismiss_survey_at_pixel(
        &mut self, width: i32, height: i32, x: f32, y: f32,
    ) -> bool {
        if self.terrain_survey.is_some() && self.survey_has_room(width,height)
            && crate::camp_panel::contains_survey(width,height,x,y)
        {
            self.terrain_survey = None;
            return true;
        }
        false
    }

    pub(crate) fn emit_terrain_survey(&self, width: i32, height: i32, out: &mut [[f32;16]]) -> usize {
        let Some((tile,biome)) = self.terrain_survey else { return 0; };
        // Live Lab height is the relative 0..255 terrain index, not meters.
        let sample=self.surface.as_ref().and_then(|lab| lab.tile(tile.x,tile.y));
        let water=sample.map(|cell|cell.water);
        let elevation=sample.and_then(|cell|u8::try_from(cell.elevation).ok());
        crate::camp_panel::compose_survey(width,height,tile.x,tile.y,biome,water,elevation,out)
    }

    pub(crate) fn wildlife_inspector_open(&self) -> bool { self.wildlife_inspection.is_some() }

    pub(crate) fn inspected_wildlife(&self) -> Option<(AnimalId, Option<demiurge_core::wildlife_grid::Animal>)> {
        let id = self.wildlife_inspection?;
        Some((id,self.wildlife.as_ref().and_then(|w| w.current_by_id(id))))
    }

    pub(crate) fn emit_wildlife_inspector(
        &self, width: i32, height: i32, out: &mut [[f32; 16]],
    ) -> usize {
        let Some((id, animal)) = self.inspected_wildlife() else { return 0; };
        let heat = animal.and_then(|a|
            crate::region_wildlife::heat_exposure(self.surface.as_ref()?, a.x, a.y));
        use crate::camp_panel::WildlifeFoodCue;
        let food = animal.and_then(|a| {
            let wildlife=self.wildlife.as_ref()?;
            match a.species {
                Species::Grazer => wildlife.forage_at_tile(a.x,a.y).map(WildlifeFoodCue::Forage),
                Species::Predator => wildlife.adjacent_prey_at_tile(self.surface.as_ref()?,a.x,a.y)
                    .map(WildlifeFoodCue::AdjacentPrey),
            }
        });
        crate::camp_panel::compose_wildlife(width, height, id, animal, heat, food, out)
    }

    pub(crate) fn camp_inspector_open(&self) -> bool { self.camp_inspector_open }

    pub(crate) fn emit_camp_inspector(
        &self, width: i32, height: i32, out: &mut [[f32; 16]],
    ) -> usize {
        if !self.camp_inspector_open { return 0; }
        let (Some(camp), Some(region)) = (&self.camp, &self.surface) else { return 0; };
        let placement = camp.condition(region);
        let status: &[u8] = match placement {
            CampCondition::Safe if camp.heat_holds_expansion(region) => b"HEAT HOLD",
            CampCondition::Safe => b"CAMP SAFE",
            CampCondition::Flooded => b"FLOODED",
            CampCondition::Fire => b"FIRE",
            CampCondition::Lava => b"LAVA",
            CampCondition::StoresEmpty => b"FOOD EMPTY",
            CampCondition::Empty => b"CAMP EMPTY",
            CampCondition::NoStocks => b"NO STOCKS",
            CampCondition::RouteCut => b"ROUTE CUT",
            CampCondition::Unavailable => return 0,
        };
        let ledger = camp.ledger();
        crate::camp_panel::compose_supply(width, height, camp.population(), camp.houses(),
            ledger.food.stored, ledger.wood.stored, status, Some(camp.supply_traces(region)), placement,
            camp.next_resident_food_requirement(),
            (placement == CampCondition::Empty).then(|| camp.founder_meals(region)).flatten(),
            self.camp_population_change, out)
    }

    pub(crate) fn emit_camp_routes(&self, width: i32, height: i32, out: &mut [[f32; 16]]) -> usize {
        if out.is_empty() || !self.camp_inspector_open { return 0; }
        let (Some(camp), Some(region), Some(viewport)) = (&self.camp, &self.surface, self.viewport(width,height))
            else { return 0; };
        crate::camp_routes::emit(&viewport, width, height, camp.supply_traces(region), out)
    }

    /// Render-only static glints for visible cells that are wetter than activation.
    /// No persistent state, new timing source, or per-frame heap allocation.
    pub(crate) fn emit_wet_glints(
        &self, width: i32, height: i32, quads: &mut [[f32; 16]], flags: &mut [i32],
    ) -> usize {
        const FLAG_PARTICLE: i32 = 1 << 12; // DMR1 untextured particle only
        const MAX_GLINTS: usize = 6;
        let cap = quads.len().min(flags.len()).min(MAX_GLINTS);
        if cap == 0 { return 0; }
        let (Some(region), Some(v)) = (&self.surface, self.viewport(width, height)) else { return 0; };
        if v.tile_pitch < 12. { return 0; } // Avoid distant subpixel speckle.
        let (sx, sy) = region.origin();
        let top = sy.max(v.offset_y);
        let left = sx.max(v.offset_x);
        let bottom = (sy + REGION_SIDE).min(v.offset_y + v.rows);
        let right = (sx + REGION_SIDE).min(v.offset_x + v.cols);
        let mut used = 0;
        for y in top..bottom {
            for x in left..right {
                let (Some(tile), Some(before)) = (region.tile(x, y), region.baseline_tile(x, y)) else { continue; };
                if tile.water.saturating_sub(before.water) < 12 { continue; }
                let pattern = (u32::from(x) * 13 + u32::from(y) * 7) % 3;
                let px = ((x - v.offset_x) as f32 + 0.26 + pattern as f32 * 0.21)
                    .mul_add(v.tile_pitch, v.origin_x);
                let py = ((y - v.offset_y) as f32 + 0.56)
                    .mul_add(v.tile_pitch, v.origin_y);
                let r = (v.tile_pitch * 0.10).clamp(1.5, 5.0);
                let bounds = (px-r, py-r*1.25, px+r, py+r*1.25);
                // Skip marginal/offscreen glints instead of distorting their UVs.
                if bounds.0 < 0. || bounds.1 < 0. || bounds.2 > width as f32 || bounds.3 > height as f32 {
                    continue;
                }
                quads[used] = [bounds.0,bounds.1,bounds.2,bounds.3,0.,0.,1.,1.,
                    0.54,0.96,1.,0.85,0.23,0.66,0.86,0.64];
                flags[used] = FLAG_PARTICLE;
                used += 1;
                if used == cap { return used; }
            }
        }
        used
    }

    pub(crate) fn emit_camp(
        &self, width: i32, height: i32, quads: &mut [[f32; 16]], flags: &mut [i32],
    ) -> usize {
        use crate::settlement_atlas::{SettlementSprite, texturing_uv};
        let (Some(camp), Some(v)) = (&self.camp, self.viewport(width, height)) else { return 0; };
        let (x, y) = camp.site();
        // All buildings are a single camp cluster. These offsets are decorative
        // and do not claim ownership of any additional simulation tile.
        let foot_x = ((i32::from(x) - i32::from(v.offset_x)) as f32 + 0.5)
            .mul_add(v.tile_pitch, v.origin_x);
        let foot_y = ((i32::from(y) - i32::from(v.offset_y)) as f32 + 0.85)
            .mul_add(v.tile_pitch, v.origin_y);
        let abandoned = camp.population() == 0;
        let camp_kind = match (abandoned, camp.ledger().wood.stored > 0) {
            (false, false) => SettlementSprite::Camp,
            (false, true) => SettlementSprite::CampWithTimber,
            (true, false) => SettlementSprite::EmptyCamp,
            (true, true) => SettlementSprite::EmptyCampWithTimber,
        };
        let (first_home, second_home) = if abandoned {
            (SettlementSprite::UnlitTimberShelter,SettlementSprite::UnlitRidgeCottage)
        } else {
            (SettlementSprite::TimberShelter,SettlementSprite::RidgeCottage)
        };
        let mut count = 0;
        for i in (0..=camp.houses()).rev() {
            if count == quads.len().min(flags.len()) { break; }
            let (dx, dy, size, kind): (f32, f32, f32, SettlementSprite) = match i {
                0 => (0.0, 0.0, 1.4, camp_kind),
                1 => (-0.9, -0.4, 1.2, first_home),
                2 => (0.9, -0.4, 1.2, second_home),
                _ => (0.0, -1.0, 1.2, first_home),
            };
            let edge = (v.tile_pitch * size).floor().max(1.0);
            let left = (dx.mul_add(v.tile_pitch, foot_x) - edge / 2.0).floor();
            let bottom = dy.mul_add(v.tile_pitch, foot_y).floor();
            if left + edge <= 0.0 || left >= width as f32 || bottom <= 0.0
                || bottom - edge >= height as f32 { continue; }
            let [u0, v0, u1, v1] = texturing_uv(kind);
            quads[count] = [left, bottom-edge, left+edge, bottom, u0, v0, u1, v1,
                1.,1.,1.,1.,1.,1.,1.,1.];
            flags[count] = 1;
            count += 1;
        }
        count
    }

    pub(crate) fn viewport(&self, width: i32, height: i32) -> Option<WorldViewport> {
        self.camera.viewport(width, height)
    }

    pub(crate) fn selected_tool(&self) -> u8 { self.selected_tool }

    pub(crate) fn biome_brush(&self) -> Option<Biome> { self.biome_brush }

    pub(crate) fn biome_brush_square(&self) -> bool { self.biome_brush_square }

    pub(crate) fn set_biome_brush_square(&mut self, square: bool) {
        self.biome_brush_square = square;
    }

    pub(crate) fn set_biome_brush(&mut self, biome: Biome) {
        self.water_mark = None;
        self.terrain_survey = None;
        self.biome_brush = Some(biome);
        self.selected_tool = 0; // No quick tool remains armed.
        self.camp_inspector_open = false;
        self.wildlife_inspection = None;
    }

    pub(crate) fn brush_crosses_lab(&self, center: Tile, brush: Brush) -> bool {
        self.surface.as_ref().is_some_and(|lab| {
            brush.tiles(center).is_ok_and(|mut tiles| tiles.any(|t| lab.contains(t.x, t.y)))
        })
    }

    pub(crate) fn paint_radius(&self) -> u8 { self.paint_radius }

    pub(crate) fn water_radius(&self) -> u8 { self.water_radius }

    pub(crate) fn cycle_water_radius(&mut self) {
        self.water_radius = (self.water_radius + 1) % (WATER_BRUSH_MAX_RADIUS + 1);
        self.water_mark = None;
    }

    pub(crate) fn cycle_paint_radius(&mut self) {
        self.paint_radius = (self.paint_radius + 1) % 3;
    }

    pub(crate) fn select_tool(&mut self, tool: u8) -> bool {
        if !crate::terrain_toolbar::is_selectable(tool)
            || (self.selected_tool == tool && self.biome_brush.is_none()) {
            return false;
        }
        self.water_mark = None;
        self.terrain_survey = None;
        self.selected_tool = tool;
        self.biome_brush = None;
        true
    }

    /// The first explicit step anchors a 32x32 experiment; later steps must
    /// address that same patch, and never relocates it.
    pub(crate) fn step_surface(&mut self, x: u16, y: u16) -> Option<()> {
        self.surface_revision.checked_add(1)?;
        if self.surface.is_none() {
            let region = SurfaceRegion::new(&self.terrain_state, x, y)?;
            let wildlife = crate::region_wildlife::RegionWildlife::new(self.terrain_state.seed(), &region)?;
            self.wildlife = Some(wildlife);
            self.surface = Some(region);
        }
        if !self.surface.as_ref()?.contains(x, y) { return None; }
        self.tick_lab()
    }

    pub(crate) fn clock_state(&self) -> Option<SimRate> {
        self.surface.as_ref().map(|_| self.clock.rate())
    }

    pub(crate) fn cycle_clock(&mut self) -> bool {
        let Some(rate) = self.clock_state() else { return false; };
        let next = match rate {
            SimRate::Paused => SimRate::X1,
            SimRate::X1 => SimRate::X2,
            SimRate::X2 => SimRate::X5,
            SimRate::X5 => SimRate::Fast,
            SimRate::Fast => SimRate::Paused,
        };
        self.select_clock_rate(next).is_some()
    }

    /// No simulation step or save mutation. A true rate change discards
    /// elapsed time; selecting the current rate preserves fractional progress.
    pub(crate) fn select_clock_rate(&mut self, rate: SimRate) -> Option<SimRate> {
        let current = self.clock_state()?;
        if current != rate {
            self.clock.set_rate(rate, 0);
            self.clock.reset_elapsed(); // First active pump supplies the clock origin.
        }
        Some(rate)
    }

    pub(crate) fn pause_clock(&mut self) { self.clock.reset_elapsed(); }

    pub(crate) fn pump_clock(&mut self, now_ns: u64) -> u8 {
        if self.surface.is_none() { return 0; }
        let due = self.clock.advance(now_ns);
        let mut ticks = 0;
        for _ in 0..due {
            if self.tick_lab().is_none() { break; }
            ticks += 1;
        }
        ticks
    }

    fn tick_lab(&mut self) -> Option<()> {
        let revision = self.surface_revision.checked_add(1)?;
        let seed = self.terrain_state.seed();
        let surface = self.surface.as_mut()?;
        surface.step(Weather::default())?;
        self.water_mark = None;
        if let Some(wildlife) = &mut self.wildlife { wildlife.step(surface)?; }
        self.camp_population_change = if let Some(civ) = &mut self.civilization {
            let report = civ.step(&SingleRegionSurface::new(seed, surface));
            (report.births as i32 - report.deaths as i32).clamp(-127, 127) as i8
        } else if let Some(camp) = &mut self.camp {
            let report = camp.step(surface).ok()?;
            // Actual reports are bounded by settlement capacity; growth and losses
            // cannot co-occur under the current rules (growth requires room and meals).
            report.births as i8 - report.deaths as i8
        } else { 0 };
        self.surface_revision = revision;
        Some(())
    }

    /// A first successful placement anchors an otherwise empty lab without
    /// advancing time. Existing experiments never move on an outside tap.
    pub(crate) fn spawn_wildlife(&mut self, x: u16, y: u16, species: Species)
        -> Result<AnimalId, SpawnError>
    {
        if let Some(surface) = &self.surface {
            return self.wildlife.as_mut().ok_or(SpawnError::OutOfBounds)?
                .spawn(surface, species, x, y);
        }
        let revision = self.surface_revision.checked_add(1).ok_or(SpawnError::IdExhausted)?;
        let region = SurfaceRegion::new(&self.terrain_state, x, y).ok_or(SpawnError::OutOfBounds)?;
        // Reject a non-habitable tap before allocating the actor/forage grid.
        if !region.tile(x,y).is_some_and(|c| c.water <= 4 && c.lava == 0 && !c.burning) {
            return Err(SpawnError::Impassable);
        }
        let mut wildlife = crate::region_wildlife::RegionWildlife::empty(self.terrain_state.seed(), &region)
            .ok_or(SpawnError::OutOfBounds)?;
        let id = wildlife.spawn(&region, species, x, y)?;
        self.wildlife = Some(wildlife);
        self.surface = Some(region);
        self.surface_revision = revision;
        Ok(id)
    }

    /// Some(false) means the active physical tile received no additional mass.
    /// None means this tile is not in the active experiment.
    pub(crate) fn inject_surface(&mut self, x: u16, y: u16, kind: SurfaceInput) -> Option<bool> {
        let revision = self.surface_revision.checked_add(1)?;
        let receipt = self.surface.as_mut()?.inject(x, y, kind, 64)?;
        let changed = receipt.accepted != 0;
        if changed { self.surface_revision = revision; }
        Some(changed)
    }

    /// The first effective Rain tap can start a paused, tick-zero Lab.
    /// It never moves or resets an already active Lab.
    pub(crate) fn rain_surface(&mut self, x: u16, y: u16) -> Option<bool> {
        const RAIN_PER_CELL: u16 = 32;
        self.water_mark = None;
        let revision = self.surface_revision.checked_add(1)?;
        if self.surface.is_none() {
            let mut region = SurfaceRegion::new(&self.terrain_state, x, y)?;
            let before = brush_before(&region, Tile { x, y }, self.water_radius, water_level)?;
            if region.rain_with_radius(x, y, RAIN_PER_CELL, self.water_radius)?.changed_cells == 0 {
                return Some(false);
            }
            let wildlife = crate::region_wildlife::RegionWildlife::empty(
                self.terrain_state.seed(), &region,
            )?;
            self.water_mark = BrushMark::changed(&region, before, water_level, RAIN_MARK);
            self.surface = Some(region);
            self.wildlife = Some(wildlife);
            self.surface_revision = revision;
            return Some(true);
        }
        let region = self.surface.as_mut()?;
        let before = brush_before(region, Tile { x, y }, self.water_radius, water_level)?;
        let changed = region.rain_with_radius(x, y, RAIN_PER_CELL, self.water_radius)?.changed_cells != 0;
        if changed {
            self.surface_revision = revision;
            self.water_mark = BrushMark::changed(region, before, water_level, RAIN_MARK);
        }
        Some(changed)
    }

    pub(crate) fn drain_surface(&mut self, x: u16, y: u16) -> Option<DrainReceipt> {
        self.water_mark = None;
        let revision = self.surface_revision.checked_add(1)?;
        let region = self.surface.as_mut()?;
        let before = brush_before(region, Tile { x, y }, self.water_radius, water_level)?;
        let receipt = region.drain_with_radius(x, y, self.water_radius)?;
        if receipt.changed_cells > 0 {
            self.surface_revision = revision;
            self.water_mark = BrushMark::changed(region, before, water_level, DRAIN_MARK);
        }
        Some(receipt)
    }

    pub(crate) fn quench_surface(&mut self, x: u16, y: u16) -> Option<bool> {
        self.water_mark = None;
        let revision = self.surface_revision.checked_add(1)?;
        let region = self.surface.as_mut()?;
        let before = brush_before(region, Tile { x, y }, self.water_radius, has_flame)?;
        let changed = region.quench_with_radius(x, y, self.water_radius)? != 0;
        if changed {
            self.surface_revision = revision;
            self.water_mark = BrushMark::changed(region, before, has_flame, QUENCH_MARK);
        }
        Some(changed)
    }

    pub(crate) fn water_mark_quad_budget(&self) -> usize {
        self.water_mark.as_ref().map_or(0, |mark| mark.cells.iter().flatten().count() * 4)
    }

    #[cfg(test)]
    pub(crate) fn has_water_mark(&self) -> bool {
        self.water_mark.is_some()
    }

    pub(crate) fn emit_water_mark(&self, width: i32, height: i32, out: &mut [[f32; 16]]) -> usize {
        let (Some(mark), Some(view)) = (&self.water_mark, self.viewport(width, height)) else { return 0; };
        let mut n = 0;
        let thickness = (view.tile_pitch * 0.08).clamp(1., 3.);
        let [r, g, b, a] = mark.color;
        for tile in mark.cells.iter().flatten().copied() {
            let x = f32::from(tile.x) - f32::from(view.offset_x);
            let y = f32::from(tile.y) - f32::from(view.offset_y);
            let left = x.mul_add(view.tile_pitch, view.origin_x).floor();
            let top = y.mul_add(view.tile_pitch, view.origin_y).floor();
            let right = (x + 1.).mul_add(view.tile_pitch, view.origin_x).floor();
            let bottom = (y + 1.).mul_add(view.tile_pitch, view.origin_y).floor();
            if right <= 0. || left >= width as f32 || bottom <= 0. || top >= height as f32
                || right - left <= 2. * thickness || bottom - top <= 2. * thickness
            { continue; }
            if out.len() - n < 4 { break; }
            for [l,t,rr,bb] in [
                [left,top,right,top+thickness], [left,bottom-thickness,right,bottom],
                [left,top+thickness,left+thickness,bottom-thickness],
                [right-thickness,top+thickness,right,bottom-thickness],
            ] {
                let (l, t) = (l.max(0.), t.max(0.));
                let (rr, bb) = (rr.min(width as f32), bb.min(height as f32));
                if l >= rr || t >= bb { continue; }
                out[n] = [l,t,rr,bb,0.,0.,0.,0.,r,g,b,a,r,g,b,a];
                n += 1;
            }
        }
        n
    }

    /// Meteor can anchor the first Lab, but never replaces an existing
    /// experiment. The new Lab starts at tick zero with no spawned wildlife.
    pub(crate) fn meteor_surface(&mut self, x: u16, y: u16) -> Option<MeteorReceipt> {
        let revision = self.surface_revision.checked_add(1)?;
        let receipt = if let Some(region) = &mut self.surface {
            region.meteor(x,y)?
        } else {
            let mut region = SurfaceRegion::new(&self.terrain_state,x,y)?;
            let wildlife = crate::region_wildlife::RegionWildlife::empty(self.terrain_state.seed(), &region)?;
            let receipt = region.meteor(x,y)?;
            if !receipt.changed() { return Some(receipt); }
            self.surface = Some(region);
            self.wildlife = Some(wildlife);
            receipt
        };
        if receipt.changed() { self.surface_revision = revision; }
        Some(receipt)
    }

    pub fn paint(&mut self, tile: Tile, brush: Brush, biome: Biome) -> Result<EditReceipt, EditError> {
        let cells = brush.tiles(tile).map_err(|_| EditError::OutOfBounds)?;
        let receipt = self.terrain_state.paint(cells.map(|t| (t.x, t.y)), biome)?;
        if receipt.changed != 0 { self.terrain_survey = None; }
        Ok(receipt)
    }

    pub fn frame(&mut self, width: i32, height: i32) -> Option<WorldFrame<'_>> {
        let viewport = self.camera.viewport(width, height)?;
        self.frame_for_viewport(viewport)
    }

    fn frame_for_viewport(&mut self, viewport: WorldViewport) -> Option<WorldFrame<'_>> {
        let key = Window::from_viewport(&viewport);
        let count = key.count()?;
        let edit_revision = self.terrain_state.revision();
        let base_dirty = self.window != Some(key) || self.composited_edit_revision != edit_revision;
        let light_dirty = self.composited_daynight != self.daynight_enabled
            || (self.daynight_enabled && self.composited_surface_revision != self.surface_revision)
            || (self.daynight_enabled && base_dirty);
        let dirty = base_dirty || self.composited_surface_revision != self.surface_revision || light_dirty;
        let next_revision = if dirty { self.data_revision.checked_add(1)? } else { self.data_revision };
        if base_dirty {
            if self.terrain_state.edit_count() == 0 {
                if !climate_view::project(
                    self.terrain_state.seed(), key.x, key.y, key.cols, key.rows,
                    &mut self.base_terrain[..count],
                ) {
                    return None;
                }
            } else {
                for (i, slot) in self.base_terrain[..count].iter_mut().enumerate() {
                    let x = key.x + (i % usize::from(key.cols)) as u16;
                    let y = key.y + (i / usize::from(key.cols)) as u16;
                    *slot = climate_view::atlas_id(self.terrain_state.biome_at(x, y)?);
                }
            }
            self.window = Some(key);
            self.composited_edit_revision = edit_revision;
        }
        if dirty {
            self.terrain[..count].copy_from_slice(&self.base_terrain[..count]);
            if let Some(surface) = &self.surface {
                for (i, slot) in self.terrain[..count].iter_mut().enumerate() {
                    let x = key.x + (i % usize::from(key.cols)) as u16;
                    let y = key.y + (i / usize::from(key.cols)) as u16;
                    if let (Some(base), Some(now)) = (surface.baseline_tile(x,y), surface.tile(x,y))
                        && let Some(id) = crate::surface_overlay::visible_tile(base, now)
                    {
                        *slot = id;
                    }
                }
            }
            // Read the same post-Lab material when a shore/depth/fault neighbour is just
            // outside the viewport; pan/zoom boundaries must not change style.
            let terrain_state = &self.terrain_state;
            let surface = self.surface.as_ref();
            crate::shoreline_atlas::decorate(terrain_state.seed(),key.x,key.y,key.cols,key.rows,
                &mut self.terrain[..count], |x,y| {
                    if let Some(region)=surface {
                        if let (Some(base),Some(now))=(region.baseline_tile(x,y),region.tile(x,y)) {
                            if let Some(id)=crate::surface_overlay::visible_tile(base,now) {
                                return Some(id);
                            }
                        }
                    }
                    terrain_state.biome_at(x,y).map(climate_view::atlas_id)
                });
            crate::terrain_atlas::apply_terrain_display_variants(
                self.terrain_state.seed(), key.x, key.y, key.cols, &mut self.terrain[..count],
            );
            if self.daynight_enabled {
                let tick = self
                    .civilization
                    .as_ref()
                    .map(|c| c.tick)
                    .or_else(|| self.surface.as_ref().map(SurfaceRegion::tick_count))
                    .unwrap_or(0);
                let dl = crate::lumen_lighting::daylight_for_tick(tick, true);
                crate::lumen_lighting::compute_window_lights(
                    key.x,
                    key.y,
                    key.cols,
                    key.rows,
                    dl,
                    self.surface.as_ref(),
                    self.civilization.as_ref(),
                    &mut self.light[..count],
                );
            } else {
                self.light[..count].fill(FULL_LIGHT);
            }
            self.composited_daynight = self.daynight_enabled;
            self.composited_surface_revision = self.surface_revision;
            self.data_revision = next_revision;
        }
        Some(WorldFrame {
            viewport,
            terrain_ids: &self.terrain[..count],
            light_levels: &self.light[..count],
            data_revision: self.data_revision,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport(x: u16, y: u16, cols: u16, rows: u16, ox: f32, oy: f32) -> WorldViewport {
        WorldViewport {
            offset_x: x,
            offset_y: y,
            cols,
            rows,
            origin_x: ox,
            origin_y: oy,
            tile_pitch: 12.0,
        }
    }

    #[test]
    fn native_ignite_and_step_reroute_timber_and_reload_exactly() {
        use crate::{terrain_toolbar as tb, world_ffi as ffi};
        use demiurge_core::settlement::CampSupply;
        const W:i32 = 588;
        const H:i32 = 1174;
        let mut world = WorldView::default();
        let (x,y) = (264,264);
        world.terrain_state.paint((y-4..=y+4)
            .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx,yy))),Biome::Sand).unwrap();
        world.terrain_state.paint([(x,y-1),(x+2,y),(x+2,y+1),(x+2,y+2)],Biome::Forest).unwrap();
        world.terrain_state.paint([(x,y-2)],Biome::Grass).unwrap();
        let select = |world:&mut WorldView, tool| {
            let (px,py) = (0..H).rev().step_by(4).find_map(|py| (0..W).step_by(4).find_map(|px| {
                let p=(px as f32,py as f32);
                (tb::hit(W,H,p.0,p.1) == Some(Some(tool))).then_some(p)
            })).unwrap();
            assert_eq!(unsafe { ffi::dm_world_tap(world,W,H,px,py) },2);
        };
        let tap = |world:&mut WorldView, x:u16,y:u16| {
            let v=world.viewport(W,H).unwrap();
            let px=v.origin_x+(f32::from(x-v.offset_x)+0.5)*v.tile_pitch;
            let py=v.origin_y+(f32::from(y-v.offset_y)+0.5)*v.tile_pitch;
            assert_eq!(crate::world_pick::pick_world_tile(&v,W,H,px,py),Some((x,y)));
            unsafe { ffi::dm_world_tap(world,W,H,px,py) }
        };
        let packet_wood = |world:&WorldView| {
            let mut quads=[[0f32;16];1024];
            let mut flags=[0;1024];
            let n=unsafe { ffi::dm_world_toolbar(world,W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) } as usize;
            assert!((1..=1024).contains(&n));
            let wood=quads[..n].iter().filter(|q| q[8..12] == crate::camp_routes::WOOD
                // Exclude the screen-space HUD caption.
                && q[1] > (H/3) as f32 && q[3] < (2*H/3) as f32).copied().collect::<Vec<_>>();
            assert!(!wood.is_empty());
            wood
        };
        let path = |world:&WorldView| {
            let CampSupply::Open(route)=world.camp.as_ref().unwrap()
                .supply_traces(world.surface.as_ref().unwrap()).wood else { panic!("missing timber route"); };
            route.points().to_vec()
        };

        select(&mut world,tb::TOOL_CAMP);
        assert_eq!(tap(&mut world,x,y),3);
        assert_eq!(path(&world),[(x,y),(x,y-1)]);
        let dry_packet = packet_wood(&world);
        select(&mut world,tb::TOOL_IGNITE);
        assert_eq!(tap(&mut world,x+2,y+2),3);
        assert_eq!(path(&world),[(x,y),(x+1,y),(x+2,y),(x+2,y+1)]);
        let ignited = world.snapshot_edits().unwrap();
        let mut reopened=WorldView::default();
        assert_eq!(unsafe { ffi::dm_world_restore(&mut reopened,ignited.as_ptr(),ignited.len() as i32) },1);
        assert_eq!(reopened.snapshot_edits().unwrap(),ignited);
        select(&mut world,tb::TOOL_STEP);
        select(&mut reopened,tb::TOOL_STEP);
        assert_eq!(tap(&mut world,x,y),3);
        assert_eq!(tap(&mut reopened,x,y),3);
        let lab=world.surface.as_ref().unwrap();
        assert!(lab.tile(x+2,y+1).unwrap().burning);
        assert!(!lab.tile(x+2,y).unwrap().burning);
        let saved=world.snapshot_edits().unwrap();
        assert_eq!(path(&world),[(x,y),(x+1,y),(x+2,y)]);
        assert_eq!(path(&world),path(&reopened));
        assert_ne!(packet_wood(&world),dry_packet);
        assert_eq!(world.snapshot_edits().unwrap(),saved);
        assert_eq!(reopened.snapshot_edits().unwrap(),saved);
        let ledger=world.camp.as_ref().unwrap().ledger().wood;
        assert_eq!(ledger.harvested,4);
        assert!(ledger.balanced());
    }

    #[test]
    fn native_timber_pile_appears_on_harvest_and_clears_when_spent() {
        use crate::settlement_atlas::{SettlementSprite, texturing_uv};
        use demiurge_core::settlement::WOOD_PER_HOUSE;
        let mut world = WorldView::default();
        let (x, y) = (264, 264);
        world.terrain_state.paint((y-4..=y+4)
            .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx, yy))), Biome::Forest).unwrap();
        world.found_camp(x,y).unwrap();
        let verify = |world: &WorldView, expected_stored| {
            assert_eq!(world.camp.as_ref().unwrap().ledger().wood.stored, expected_stored);
            let saved = world.snapshot_edits();
            for (w,h) in [(288,640),(1076,1635),(2076,2152)] {
                let mut q = [[0f32; 16]; 1024];
                let mut flags = [0; 1024];
                let n = unsafe { crate::world_ffi::dm_world_toolbar(world,w,h,q.as_mut_ptr().cast(),
                    flags.as_mut_ptr(),1024) } as usize;
                assert!((1..=1024).contains(&n));
                for (kind, expected) in [(SettlementSprite::Camp,expected_stored == 0),
                    (SettlementSprite::CampWithTimber,expected_stored > 0)] {
                    let uv = texturing_uv(kind);
                    let selected = q[..n].iter().zip(&flags).filter(|(quad,flag)|
                        **flag == 1 && quad[4..8] == uv).collect::<Vec<_>>();
                    assert_eq!(selected.len(),usize::from(expected));
                    for (r,_) in selected {
                        assert!(r[0] >= 0. && r[1] >= 0. && r[2] <= w as f32 && r[3] <= h as f32);
                    }
                }
            }
            assert_eq!(world.snapshot_edits(),saved);
        };
        verify(&world,0);
        world.step_surface(x,y).unwrap();
        verify(&world,4);
        world.step_surface(x,y).unwrap();
        verify(&world,8);
        world.step_surface(x,y).unwrap();
        let camp = world.camp.as_ref().unwrap();
        assert_eq!(camp.houses(),1);
        assert_eq!(camp.ledger().wood.used,WOOD_PER_HOUSE);
        verify(&world,0);
    }

    #[test]
    fn actual_second_home_uses_distinct_native_art_after_construction() {
        use crate::settlement_atlas::{texturing_uv, SettlementSprite};
        use demiurge_core::settlement::WOOD_PER_HOUSE;
        let mut world = WorldView::default();
        let (x, y) = (264, 264);
        world.terrain_state.paint((y-4..=y+4)
            .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx, yy))), Biome::Forest).unwrap();
        world.found_camp(x, y).unwrap();
        let verify = |world: &WorldView, expected_homes: usize| {
            let saved = world.snapshot_edits();
            for (w, h) in [(288, 640), (1076, 1635), (2076, 2152)] {
                let mut quads = [[0f32; 16]; 1024];
                let mut flags = [0; 1024];
                let n = unsafe {
                    crate::world_ffi::dm_world_toolbar(world, w, h,
                        quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 1024)
                } as usize;
                assert!((1..=1024).contains(&n));
                assert!(quads[..n].iter().any(|q| q[8..12] == [0.67,0.53,0.31,1.0]),
                    "{w}x{h}: the camp panel is present alongside buildings and tools");
                let camp_kind = if world.camp.as_ref().unwrap().ledger().wood.stored > 0 {
                    SettlementSprite::CampWithTimber
                } else {
                    SettlementSprite::Camp
                };
                let sprites = [camp_kind, SettlementSprite::TimberShelter,
                    SettlementSprite::RidgeCottage].map(texturing_uv);
                for (i, uv) in sprites.into_iter().enumerate() {
                    let matches = quads[..n].iter().zip(&flags).filter(|(quad, flag)|
                        **flag == 1 && quad[4..8] == uv).collect::<Vec<_>>();
                    assert_eq!(matches.len(), usize::from(i <= expected_homes));
                    for (q, _) in matches {
                        assert!(q[0] >= 0. && q[1] >= 0. && q[2] <= w as f32 && q[3] <= h as f32);
                        assert!(q[0] < q[2] && q[1] < q[3]);
                    }
                }
            }
            assert_eq!(world.snapshot_edits(), saved);
        };
        verify(&world, 0);
        let mut checked_first = false;
        for _ in 0..64 {
            world.step_surface(x, y).unwrap();
            let camp = world.camp.as_ref().unwrap();
            match camp.houses() {
                1 if !checked_first => { verify(&world, 1); checked_first = true; }
                2 => {
                    assert!(checked_first);
                    assert_eq!(camp.ledger().wood.used, 2 * WOOD_PER_HOUSE);
                    verify(&world, 2);
                    return;
                }
                _ => {}
            }
        }
        panic!("the fertile, reachable camp did not construct a second shelter");
    }

    #[test]
    fn actual_camp_harvest_reduces_native_panel_timber_deficit_without_saving() {
        use demiurge_core::settlement::WOOD_PER_HOUSE;
        let mut world = WorldView::default();
        let (x,y) = (264,264);
        world.terrain_state.paint((y-4..=y+4)
            .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx,yy))), Biome::Forest).unwrap();
        world.found_camp(x,y).unwrap();
        let render_digits = |world: &WorldView| {
            let mut quads = [[0f32;16]; 1024];
            let mut flags = [0; 1024];
            let n = unsafe { crate::world_ffi::dm_world_toolbar(world, 320, 640,
                quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 1024) };
            assert!((1..=1024).contains(&n));
            let n = n as usize;
            let camp = quads[..n].iter().find(|q| q[8..12] == [0.67,0.53,0.31,1.]).unwrap();
            let panel_scale = (camp[2] - camp[0]) / 88.;
            let row = camp[1] + 35. * panel_scale;
            let timber = quads[..n].iter().filter(|q| q[0] >= camp[0] + 77.*panel_scale
                && q[1] >= row && q[3] < camp[3] && q[8..12] == [1.,0.94,0.79,1.])
                .copied().collect::<Vec<_>>();
            assert!(!timber.is_empty());
            timber
        };
        let before = world.snapshot_edits();
        let deficit12 = render_digits(&world);
        assert_eq!(world.snapshot_edits(), before);
        assert_eq!(world.camp.as_ref().unwrap().ledger().wood.stored, 0);

        world.step_surface(x,y).unwrap();
        let after = world.snapshot_edits();
        let still_needed = WOOD_PER_HOUSE - world.camp.as_ref().unwrap().ledger().wood.stored;
        assert_eq!(still_needed, 8);
        assert_ne!(render_digits(&world), deficit12);
        assert_eq!(world.snapshot_edits(), after);
    }

    #[test]
    fn prepared_shallow_flood_native_drain_shows_rations_and_exact_tile_feedback() {
        use crate::{terrain_toolbar as tb, world_ffi as ffi};
        use demiurge_core::settlement::CampSupply;
        const W:i32 = 588;
        const H:i32 = 1174;
        let mut world=WorldView::default();
        let (x,y)=(264,264);
        world.terrain_state.paint((y-4..=y+4)
            .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx,yy))),Biome::Sand).unwrap();
        world.terrain_state.paint([(x+1,y)],Biome::Forest).unwrap();
        world.terrain_state.paint([(x+2,y)],Biome::Grass).unwrap();
        world.found_camp(x,y).unwrap();
        for _ in 0..3 { world.step_surface(x,y).unwrap(); }
        assert_eq!(world.camp.as_ref().unwrap().houses(),1);
        // Prepared shallow-flood QA world. This is deliberately below the
        // ordinary native Rain button's 32 units; the scenario starts here.
        world.surface.as_mut().unwrap().rain(x,y,6).unwrap();
        let traces=|world:&WorldView| world.camp.as_ref().unwrap().supply_traces(world.surface.as_ref().unwrap());
        assert!(!matches!(traces(&world).food,CampSupply::Open(_)));
        let packet=|world:&WorldView| {
            let mut q=[[0f32;16];1024];
            let mut flags=[0;1024];
            let n=unsafe { ffi::dm_world_toolbar(world,W,H,q.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) } as usize;
            let panel=q[..n].iter().find(|q|q[8..12]==[0.67,0.53,0.31,1.]).unwrap();
            let scale=(panel[2]-panel[0])/88.;
            let quads=q[..n].iter().filter(|q| q[1]>=panel[1]+27.*scale
                && q[3]<=panel[1]+32.*scale && q[0]>=panel[0] && q[2]<=panel[2]
                && q[8..12]==[1.,0.67,0.48,1.]).copied().collect::<Vec<_>>();
            let marks=q[..n].iter().zip(flags).filter_map(|(q,flag)| {
                (q[8..12] == DRAIN_MARK).then(|| {
                    assert_eq!(flag,0);
                    *q
                })
            }).collect::<Vec<_>>();
            assert!(!quads.is_empty());
            (quads,marks)
        };
        let terrain=|world:&mut WorldView| {
            let v=world.viewport(W,H).unwrap();
            let mut frame=core::mem::MaybeUninit::<ffi::DmWorldPacket>::uninit();
            assert_eq!(unsafe { ffi::dm_world_frame(world,W,H,frame.as_mut_ptr()) },1);
            let frame=unsafe { frame.assume_init() };
            let ids=unsafe { core::slice::from_raw_parts(frame.terrain,(frame.cols*frame.rows) as usize) };
            let tile=|x| ids[usize::from(y-v.offset_y)*frame.cols as usize+usize::from(x-v.offset_x)];
            (tile(x),tile(x+1),tile(x+2))
        };
        let before=terrain(&mut world);
        let sealed=world.snapshot_edits();
        let (sealed_footer,sealed_marks)=packet(&world);
        assert!(sealed_marks.is_empty());
        assert_eq!(world.snapshot_edits(),sealed);

        let select=|world:&mut WorldView, tool| {
            let (px,py)=(0..H).rev().step_by(4).find_map(|py| (0..W).step_by(4).find_map(|px| {
                let p=(px as f32,py as f32);
                (tb::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
            })).unwrap();
            assert_eq!(unsafe {ffi::dm_world_tap(world,W,H,px,py)},2);
        };
        let tap=|world:&mut WorldView, x:u16, y:u16| {
            let v=world.viewport(W,H).unwrap();
            let px=v.origin_x+(f32::from(x-v.offset_x)+0.5)*v.tile_pitch;
            let py=v.origin_y+(f32::from(y-v.offset_y)+0.5)*v.tile_pitch;
            unsafe {ffi::dm_world_tap(world,W,H,px,py)}
        };
        select(&mut world,tb::TOOL_DRAIN);
        assert_eq!(tap(&mut world,x+2,y),3);
        let lab=world.surface.as_ref().unwrap();
        assert_eq!(lab.tile(x,y).unwrap().water,6);
        assert!(matches!(traces(&world).food,CampSupply::Open(_)));
        assert_eq!(traces(&world).wood,CampSupply::SiteUnsafe);
        let open=world.snapshot_edits().unwrap();
        let after=terrain(&mut world);
        assert_eq!(after.0,before.0,"camp anchor terrain stays flooded");
        assert_ne!(after.1,before.1,"the east exit is drained");
        assert_eq!(after.2,before.2,"dry brush-center neighbor is untouched");

        let (open_footer,marks)=packet(&world);
        assert_ne!(open_footer,sealed_footer);
        assert_eq!(marks.len(),4,"all four sides of just the changed exit");
        let v=world.viewport(W,H).unwrap();
        let left=f32::from(x+1-v.offset_x).mul_add(v.tile_pitch,v.origin_x).floor();
        let right=f32::from(x+2-v.offset_x).mul_add(v.tile_pitch,v.origin_x).floor();
        let top=f32::from(y-v.offset_y).mul_add(v.tile_pitch,v.origin_y).floor();
        let bottom=f32::from(y+1-v.offset_y).mul_add(v.tile_pitch,v.origin_y).floor();
        assert!(marks.iter().all(|q|q[0]>=left && q[2]<=right && q[1]>=top && q[3]<=bottom));
        assert_eq!(world.snapshot_edits().as_deref(),Some(open.as_slice()));

        let mut reopened=WorldView::default();
        assert_eq!(unsafe { ffi::dm_world_restore(&mut reopened,open.as_ptr(),open.len() as i32) },1);
        assert_eq!(reopened.snapshot_edits().as_deref(),Some(open.as_slice()));
        assert_eq!(tap(&mut reopened,x,y),2);
        assert!(packet(&reopened).1.is_empty());
        assert_eq!(traces(&world),traces(&reopened));
        select(&mut world,tb::TOOL_STEP);
        assert_eq!(packet(&world),(open_footer,Vec::new()));
        select(&mut reopened,tb::TOOL_STEP);
        assert_eq!(tap(&mut world,x,y),3);
        assert_eq!(tap(&mut reopened,x,y),3);
        assert_eq!(world.snapshot_edits(),reopened.snapshot_edits());
        assert!(packet(&world).1.is_empty());

        // Return to the validated pre-Step checkpoint for the deep-water control.
        assert_eq!(unsafe { ffi::dm_world_restore(&mut world,open.as_ptr(),open.len() as i32) },1);
        assert_eq!(tap(&mut world,x,y),2);
        world.surface.as_mut().unwrap().inject(x,y,SurfaceInput::Water,12).unwrap();
        assert_eq!(traces(&world).food,CampSupply::SiteUnsafe);
        assert_eq!(packet(&world),(sealed_footer,Vec::new()));
    }

    #[test]
    fn real_camp_site_status_changes_on_rain_without_inventing_wood_or_mutating_save() {
        let mut world = WorldView::default();
        let (x,y) = (264,264);
        world.terrain_state.paint((y-4..=y+4)
            .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx,yy))), Biome::Forest).unwrap();
        world.found_camp(x,y).unwrap();
        let site_color = |world: &WorldView| {
            let mut quads = [[0f32;16]; 1024];
            let mut flags = [0; 1024];
            let n = unsafe { crate::world_ffi::dm_world_toolbar(world, 320, 640,
                quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 1024) } as usize;
            assert!((1..=1024).contains(&n));
            let camp = quads[..n].iter().find(|q| q[8..12] == [0.67,0.53,0.31,1.]).unwrap();
            let scale = (camp[2] - camp[0]) / 88.;
            let glyph = quads[..n].iter().find(|q|
                q[0] >= camp[0] + 4.*scale && q[1] >= camp[1] + 42.*scale
                && q[3] <= camp[1] + 47.*scale && q[2] <= camp[0] + 41.*scale).unwrap();
            [glyph[8], glyph[9], glyph[10], glyph[11]]
        };
        let before = world.snapshot_edits();
        assert_eq!(site_color(&world), [0.49,0.91,0.73,1.]);
        assert_eq!(world.snapshot_edits(), before);
        let ledger = world.camp.as_ref().unwrap().ledger();
        world.surface.as_mut().unwrap().rain(x,y,64).unwrap();
        let wet = world.snapshot_edits();
        assert_ne!(before, wet);
        assert_eq!(world.camp.as_ref().unwrap().ledger(), ledger);
        assert_eq!(world.surface.as_ref().unwrap().tick_count(), 0);
        assert_eq!(site_color(&world), [1.,0.67,0.48,1.]);
        assert_eq!(world.snapshot_edits(), wet);
    }

    #[test]
    fn native_growth_food_footnote_corresponds_to_current_stock_even_when_flooded() {
        fn scenario(fertile: bool) -> WorldView {
            let mut world = WorldView::default();
            let (x,y) = (264,264);
            let terrain = if fertile { Biome::Forest } else { Biome::Sand };
            world.terrain_state.paint((y-4..=y+4)
                .flat_map(|yy| (x-4..=x+4).map(move |xx| (xx,yy))), terrain).unwrap();
            world.terrain_state.paint([(x+1,y)], Biome::Forest).unwrap();
            world.found_camp(x,y).unwrap();
            for _ in 0..4 { world.step_surface(x,y).unwrap(); }
            if !fertile { world.surface.as_mut().unwrap().rain(x,y,64).unwrap(); }
            world
        }
        for (fertile, color) in [(false,[1.,0.67,0.48,1.]), (true,[0.49,0.91,0.73,1.])] {
            let world = scenario(fertile);
            let camp = world.camp.as_ref().unwrap();
            let need = camp.next_resident_food_requirement().unwrap();
            let gap = need.saturating_sub(camp.ledger().food.stored);
            assert_eq!(gap, if fertile { 0 } else { 5 });
            let saved = world.snapshot_edits();
            for (width,height) in [(288,220),(320,640),(2076,2152)] {
                let mut quads = [[0f32;16]; 1024];
                let mut flags = [0; 1024];
                let n = unsafe { crate::world_ffi::dm_world_toolbar(&world, width, height,
                    quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 1024) } as usize;
                assert!((1..=1024).contains(&n));
                let panel = quads[..n].iter().find(|q| q[8..12] == [0.67,0.53,0.31,1.]).unwrap();
                let scale = (panel[2] - panel[0]) / 88.;
                let footer = |q: &&[f32;16]| q[0] >= panel[0] + 44.*scale && q[1] >= panel[1] + 42.*scale
                    && q[2] < panel[2] && q[3] <= panel[1] + 47.*scale;
                assert!(quads[..n].iter().filter(footer).any(|q| q[8..12] == color));
                assert_eq!(quads[..n].iter().filter(footer).any(|q| q[8..12] == [1.,0.94,0.79,1.]), gap > 0);
            }
            assert_eq!(world.snapshot_edits(), saved);
        }
    }

    #[test]
    fn camp_route_quads_follow_world_tiles_and_disappear_on_live_cut_or_close() {
        let mut world = WorldView::default();
        let (x,y) = (264,264);
        world.terrain_state.paint((y-4..=y+4).flat_map(|yy| (x-4..=x+4).map(move |xx| (xx,yy))), Biome::Sand).unwrap();
        world.terrain_state.paint([(x+2,y)],Biome::Forest).unwrap();
        assert_eq!(world.found_camp(x,y),Some(()));
        let saved = world.snapshot_edits();
        let mut before = [[0.;16]; crate::camp_routes::MAX_QUADS];
        let n = world.emit_camp_routes(800, 800, &mut before);
        assert_eq!(n, 8); // 2 steps and a two-quad endpoint for each resource
        assert!(before[..n].iter().any(|q| q[8..12] == crate::camp_routes::FOOD));
        assert!(before[..n].iter().any(|q| q[8..12] == crate::camp_routes::WOOD));
        assert!(before[..n].iter().all(|q| q[4..8] == [0.;4]));
        assert_ne!(before[0][1],before[4][1]); // Both suppliers exist in the same tile, lanes differ.
        let mut next = [[0.;16]; crate::camp_routes::MAX_QUADS];
        world.pan(-10., 6., 800, 800).unwrap();
        assert_eq!(world.emit_camp_routes(800,800,&mut next),n);
        for i in 0..n {
            assert!((next[i][0] - before[i][0] + 10.).abs() < 0.01);
            assert!((next[i][1] - before[i][1] - 6.).abs() < 0.01);
        }
        assert!(world.toggle_camp_inspector_at_tile(x,y));
        assert_eq!(world.emit_camp_routes(800,800,&mut next),0);
        assert!(world.toggle_camp_inspector_at_tile(x,y));
        assert_eq!(world.snapshot_edits(), saved);
        let region = world.surface.as_mut().unwrap();
        for (xx,yy) in [(x-1,y),(x+1,y),(x,y-1),(x,y+1)] {
            region.inject(xx,yy,SurfaceInput::Water,40).unwrap();
        }
        assert_eq!(world.emit_camp_routes(800,800,&mut next),0);
        assert_eq!(world.surface.as_ref().unwrap().tick_count(),0);
    }

    #[test]
    fn local_step_and_mass_injection_refresh_pixels_and_checkpoint() {
        let mut world = WorldView::default();
        let anchor = (250, 250);
        let v = viewport(220, 220, 64, 64, 0.0, 0.0);
        let saved = world.snapshot_edits();
        let before = world.frame_for_viewport(v).unwrap().data_revision;
        assert_eq!(world.step_surface(anchor.0, anchor.1), Some(()));
        assert_eq!(world.step_surface(20,20), None);
        assert_eq!(world.inject_surface(20,20,SurfaceInput::Lava), None);
        assert_eq!(world.inject_surface(anchor.0,anchor.1,SurfaceInput::Lava), Some(true));
        let after = world.frame_for_viewport(v).unwrap();
        assert!(after.data_revision > before);
        assert_eq!(after.terrain_ids[30 * 64 + 30], climate_view::atlas_id(Biome::Lava));
        assert_ne!(world.snapshot_edits(), saved);
    }

    #[test]
    fn reopening_a_remote_lab_recenters_default_zoom_on_the_patch() {
        let mut world = WorldView::default();
        assert_eq!(world.step_surface(500, 12), Some(()));
        let saved = world.snapshot_edits().unwrap();
        let mut reopened = WorldView::default();
        assert!(reopened.restore_edits(&saved));
        assert_eq!(reopened.region_origin(), Some((480, 0)));
        let v = reopened.viewport(800, 800).unwrap();
        assert_eq!(v.tile_pitch, 10.0);
        assert!(v.offset_x <= 480 && u32::from(v.offset_x + v.cols) >= 512);
        assert!(v.offset_y == 0 && v.rows >= REGION_SIDE);
        assert_eq!(crate::world_pick::pick_world_tile(&v, 800, 800, 400., 400.), Some((496, 16)));
    }

    #[test]
    fn intentional_spawn_anchors_only_on_success_and_does_not_advance() {
        let mut world = WorldView::default();
        let (x,y) = (256,256);
        world.terrain_state.paint([(x,y)], Biome::DeepOcean).unwrap();
        let saved = world.snapshot_edits();
        assert_eq!(world.spawn_wildlife(x,y,Species::Grazer),Err(SpawnError::Impassable));
        assert_eq!(world.spawn_wildlife(WORLD_SIDE,y,Species::Predator),Err(SpawnError::OutOfBounds));
        assert!(world.region_origin().is_none());
        assert_eq!(world.snapshot_edits(),saved);
        world.terrain_state.paint([(x,y),(x+1,y),(x+2,y)], Biome::Forest).unwrap();
        let saved = world.snapshot_edits();
        assert_eq!(world.spawn_wildlife(x,y,Species::Grazer),Ok(AnimalId(1)));
        assert_eq!(world.region_origin(),Some((x,y)));
        assert_eq!(world.spawn_wildlife(x,y,Species::Predator),Err(SpawnError::Occupied));
        assert_eq!(world.spawn_wildlife(x-1,y,Species::Predator),Err(SpawnError::OutOfBounds));
        assert_eq!(world.inject_surface(x+2,y,SurfaceInput::Water),Some(true));
        assert_eq!(world.spawn_wildlife(x+2,y,Species::Predator),Err(SpawnError::Impassable));
        assert_eq!(world.spawn_wildlife(x+1,y,Species::Predator),Ok(AnimalId(2)));
        assert_eq!(world.surface.as_ref().unwrap().tick_count(),0);
        assert_ne!(world.snapshot_edits(),saved);
        let mut quads = [[0.;16];3];
        let mut flags = [0;3];
        assert_eq!(world.emit_wildlife(800, 600, &mut quads, &mut flags),2);
        assert_ne!(quads[0][4..8],quads[1][4..8]);
    }

    #[test]
    fn painted_tile_refreshes_cached_window_without_camera_motion() {
        use demiurge_core::brush_mask::BrushMode;
        let mut world = WorldView::default();
        let v = viewport(240, 240, 5, 5, 0.0, 0.0);
        let before = world.frame_for_viewport(v).unwrap();
        let initial = before.terrain_ids.to_vec();
        let revision = before.data_revision;
        let tool = Brush::new(BrushMode::Single, 0).unwrap();
        let paint = if initial[12] == climate_view::atlas_id(Biome::Lava) {
            Biome::Grass
        } else {
            Biome::Lava
        };
        let tile = Tile { x: 242, y: 242 };
        let receipt = world.paint(tile, tool, paint).unwrap();
        assert_eq!(receipt.changed, 1);
        let after = world.frame_for_viewport(v).unwrap();
        assert!(after.data_revision > revision);
        assert_eq!(after.terrain_ids[12], climate_view::atlas_id(paint));
        assert_eq!(after.terrain_ids.iter().zip(initial).filter(|(a,b)| **a != *b).count(), 1);
        let after_revision = after.data_revision;
        assert_eq!(world.paint(tile, tool, paint).unwrap().changed, 0);
        assert_eq!(world.frame_for_viewport(v).unwrap().data_revision, after_revision);
    }

    #[test]
    fn shore_style_uses_authority_at_viewport_edge_and_preserves_water_and_saves() {
        let mut world=WorldView::new(4507);
        // Build a known shallow edge with a dry inland control and deep water
        // along a different edge. Only dry sand receives a display alias.
        let (x,y)=(246,248);
        world.terrain_state.paint([(x,y),(x+1,y),(x,y+1),(x+1,y+1)],Biome::Sand).unwrap();
        world.terrain_state.paint([(x,y-1)],Biome::Shallows).unwrap();
        world.terrain_state.paint([(x-1,y)],Biome::DeepOcean).unwrap();
        let saved=world.snapshot_edits().unwrap();
        let p1=viewport(x,y,1,1,0.,0.);
        let p2=viewport(x-1,y-1,3,3,-5.,-2.);
        let edge=world.frame_for_viewport(p1).unwrap().terrain_ids[0];
        assert!(crate::shoreline_atlas::is_shore(edge));
        let big=world.frame_for_viewport(p2).unwrap().terrain_ids;
        assert_eq!(edge,big[4]);
        assert_eq!(big[1],crate::shoreline_atlas::SHALLOW_ID);
        assert_eq!(big[3],climate_view::atlas_id(Biome::DeepOcean));
        assert_eq!(world.snapshot_edits().unwrap(),saved);
        assert_eq!(world.terrain_state.biome_at(x,y),Some(Biome::Sand));
        let mut reopened=WorldView::new(9);
        assert!(reopened.restore_edits(&saved));
        assert_eq!(reopened.frame_for_viewport(p1).unwrap().terrain_ids,[edge]);
    }

    #[test]
    fn shelf_follows_post_drain_depth_and_replays_in_a_smaller_view() {
        use crate::shoreline_atlas::{SHELF_FIRST_ID,SHALLOW_ID};
        let mut world=WorldView::new(4507);
        let (x,y)=(244,244);
        world.terrain_state.paint((y-2..=y+2).flat_map(|yy|(x-2..=x+3).map(move |xx|(xx,yy))),Biome::Grass).unwrap();
        world.terrain_state.paint([(x,y)],Biome::Shallows).unwrap();
        assert_eq!(world.rain_surface(x+1,y),Some(true));
        for _ in 0..2 { assert_eq!(world.inject_surface(x+1,y,SurfaceInput::Water),Some(true)); }
        let big=viewport(x-1,y-1,5,3,-3.,-2.);
        let crop=viewport(x,y,1,1,0.,0.);
        let before=world.snapshot_edits().unwrap();
        let flood=world.frame_for_viewport(big).unwrap().terrain_ids.to_vec();
        assert_eq!((flood[6],flood[7]),(SHELF_FIRST_ID+1,32));
        assert_eq!(world.frame_for_viewport(crop).unwrap().terrain_ids,[flood[6]]);
        assert_eq!(world.snapshot_edits().unwrap(),before);
        assert!(world.drain_surface(x+1,y).unwrap().removed>0);
        let drained=world.snapshot_edits().unwrap();
        let wide=world.frame_for_viewport(big).unwrap().terrain_ids.to_vec();
        assert_eq!(wide[6],SHALLOW_ID);
        assert_ne!(wide[7],32);
        assert_eq!(world.frame_for_viewport(crop).unwrap().terrain_ids,[SHALLOW_ID]);
        assert_eq!(world.snapshot_edits().unwrap(),drained);
        assert_eq!(world.terrain_state.biome_at(x,y),Some(Biome::Shallows));
        let mut reopened=WorldView::new(9);
        assert!(reopened.restore_edits(&drained));
        assert_eq!(reopened.frame_for_viewport(crop).unwrap().terrain_ids,[SHALLOW_ID]);
    }

    #[test]
    fn live_forest_sapling_marks_do_not_survive_flood_override() {
        use crate::terrain_atlas::FOREST_SAPLING_IDS;
        let mut world=WorldView::new(4507);
        world.terrain_state.paint((241..253)
            .flat_map(|y| (241..253).map(move |x| (x,y))),Biome::Forest).unwrap();
        let v=viewport(241,241,12,12,0.,0.);
        let ids=world.frame_for_viewport(v).unwrap().terrain_ids.to_vec();
        let saved=world.snapshot_edits().unwrap();
        let i=ids.iter().position(|id|FOREST_SAPLING_IDS.contains(id)).unwrap();
        let (x,y)=(241+(i%12) as u16,241+(i/12) as u16);
        assert_eq!(world.terrain_state.biome_at(x,y),Some(Biome::Forest));
        let mut reopen=WorldView::new(1);
        assert!(reopen.restore_edits(&saved));
        assert_eq!(reopen.frame_for_viewport(v).unwrap().terrain_ids[i],ids[i]);
        assert_eq!(world.step_surface(x,y),Some(()));
        assert_eq!(world.inject_surface(x,y,SurfaceInput::Water),Some(true));
        assert_eq!(world.frame_for_viewport(v).unwrap().terrain_ids[i],33);
        assert_eq!(world.terrain_state.biome_at(x,y),Some(Biome::Forest));
    }

    #[test]
    fn forest_display_choice_survives_camera_overlap_and_semantic_save() {
        use crate::terrain_atlas::FOREST_DISPLAY_IDS;
        use std::collections::BTreeSet;

        let mut world = WorldView::new(4507);
        world.terrain_state.paint((241..257)
            .flat_map(|y| (241..257).map(move |x| (x,y))), Biome::Forest).unwrap();
        world.terrain_state.paint([(245,245)], Biome::Lava).unwrap();
        world.terrain_state.paint([(246,245)], Biome::DeepOcean).unwrap();
        let saved = world.snapshot_edits().unwrap();
        let v1 = viewport(241,241,14,14,0.,0.);
        let v2 = viewport(242,243,15,12,-7.,-4.);
        let a = world.frame_for_viewport(v1).unwrap().terrain_ids.to_vec();
        let b = world.frame_for_viewport(v2).unwrap().terrain_ids.to_vec();
        assert_eq!(world.snapshot_edits().unwrap(),saved);
        assert_eq!(a[4*14+4],climate_view::atlas_id(Biome::Lava));
        assert_eq!(a[4*14+5],climate_view::atlas_id(Biome::DeepOcean));
        let found: BTreeSet<_> = a.iter().copied().filter(|id|FOREST_DISPLAY_IDS.contains(id)).collect();
        assert_eq!(found.len(),4);
        for row in 0..12 {
            assert_eq!(&a[(row+2)*14+1..(row+3)*14], &b[row*15..row*15+13]);
        }
        let mut reopened = WorldView::new(9);
        assert!(reopened.restore_edits(&saved));
        assert_eq!(reopened.terrain_state.biome_at(246,246),Some(Biome::Forest));
        assert_eq!(reopened.frame_for_viewport(v1).unwrap().terrain_ids,a);
        assert_eq!(reopened.snapshot_edits().unwrap(),saved);
    }

    #[test]
    fn same_window_reuses_payload_while_pixels_change() {
        let mut view = WorldView::default();
        let a = view
            .frame_for_viewport(viewport(128, 173, 12, 8, -5.0, -3.0))
            .unwrap();
        let before = (
            a.terrain_ids.as_ptr(),
            a.light_levels.as_ptr(),
            a.data_revision,
            a.terrain_ids.to_vec(),
        );
        assert_eq!(a.viewport.origin_x, -5.0);
        let b = view
            .frame_for_viewport(viewport(128, 173, 12, 8, -4.5, -3.0))
            .unwrap();
        assert_eq!(b.viewport.origin_x, -4.5);
        assert_eq!(b.data_revision, before.2);
        assert_eq!(b.terrain_ids, before.3);
        assert_eq!(b.terrain_ids.as_ptr(), before.0);
        assert_eq!(b.light_levels.as_ptr(), before.1);
        assert!(b.light_levels.iter().all(|&x| x == FULL_LIGHT));
    }

    #[test]
    fn moved_origin_same_shape_advances_revision_and_refills_from_world_coordinates() {
        let mut view = WorldView::default();
        let a = view
            .frame_for_viewport(viewport(128, 173, 12, 8, -5.0, -3.0))
            .unwrap();
        let before = (a.data_revision, a.terrain_ids.to_vec());
        let b = view
            .frame_for_viewport(viewport(129, 173, 12, 8, -5.0, -3.0))
            .unwrap();
        assert_eq!(b.data_revision, before.0 + 1);
        for row in 0..8 {
            assert_eq!(
                &before.1[row * 12 + 1..row * 12 + 12],
                &b.terrain_ids[row * 12..row * 12 + 11]
            );
        }
        let mut expected = [0; 96];
        assert!(climate_view::project(4507, 129, 173, 12, 8, &mut expected));
        for (&actual, semantic) in b.terrain_ids.iter().zip(expected) {
            if semantic == crate::terrain_atlas::FOREST_BASE_ID {
                assert!(crate::terrain_atlas::FOREST_DISPLAY_IDS.contains(&crate::terrain_atlas::forest_canopy_display_id(actual)));
            } else if semantic == crate::terrain_atlas::HILLS_BASE_ID {
                assert!(actual==semantic || crate::terrain_atlas::HILL_VARIANT_IDS.contains(&actual));
            } else if semantic == crate::shoreline_atlas::SAND_ID {
                assert!(actual==semantic || crate::shoreline_atlas::is_shore(actual));
            } else {
                assert_eq!(actual,semantic);
            }
        }
    }

    #[test]
    fn same_cell_count_new_shape_advances_revision_and_bad_window_keeps_data() {
        let mut view = WorldView::default();
        let a = view
            .frame_for_viewport(viewport(10, 20, 8, 12, -1.0, -2.0))
            .unwrap();
        let first = a.data_revision;
        let b = view
            .frame_for_viewport(viewport(10, 20, 12, 8, -1.0, -2.0))
            .unwrap();
        assert_eq!(b.data_revision, first + 1);
        let expected = (b.data_revision, b.terrain_ids.to_vec());
        assert!(view.frame_for_viewport(viewport(511, 20, 12, 8, 0., 0.)).is_none());
        assert!(view.frame_for_viewport(viewport(0, 0, 0, 0, 0., 0.)).is_none());
        let restored = view.frame_for_viewport(viewport(10, 20, 12, 8, -1.0, -2.0)).unwrap();
        assert_eq!(restored.data_revision, expected.0);
        assert_eq!(restored.terrain_ids, expected.1);
    }

    #[test]
    fn public_camera_and_seed_are_reproducible() {
        let mut a = WorldView::default();
        let mut b = WorldView::new(DEFAULT_WORLD_SEED);
        assert!(a.frame(0, 720).is_none());
        let f = a.frame(1080, 720).unwrap();
        let g = b.frame(1080, 720).unwrap();
        assert_eq!(f.data_revision, 1);
        assert_eq!(f.terrain_ids, g.terrain_ids);
        assert_eq!(f.terrain_ids.len(), f.light_levels.len());
        assert!(f.terrain_ids.len() <= MAX_CELLS);
        a.pan(10.0, 3.0, 1080, 720).unwrap();
        a.zoom_at(1.2, 630.0, 390.0, 1080, 720).unwrap();
        b.pan(10.0, 3.0, 1080, 720).unwrap();
        b.zoom_at(1.2, 630.0, 390.0, 1080, 720).unwrap();
        let f = a.frame(1080, 720).unwrap();
        let g = b.frame(1080, 720).unwrap();
        assert_eq!(f.viewport.origin_x, g.viewport.origin_x);
        assert_eq!(f.viewport.origin_y, g.viewport.origin_y);
        assert_eq!(f.viewport.tile_pitch, g.viewport.tile_pitch);
        assert_eq!(f.terrain_ids, g.terrain_ids);
    }
}
