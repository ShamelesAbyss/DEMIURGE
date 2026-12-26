//! Bounded, reusable EIDOLITH render packets for the seeded terrain view.
//!
//! The world tile window and its pixel projection are independent. Changing
//! only the latter does not require refilling or reuploading the tile arrays.
use crate::{
    climate_view::{self, MAX_VIEW_SIDE},
    world_camera::{WORLD_SIDE, WorldCamera, WorldViewport},
};

use demiurge_core::{
    biome_field::Biome,
    brush_mask::{Brush, Tile},
    terrain_edits::{EditError, EditReceipt, TerrainEdits},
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

/// A seeded terrain with bounded player edits and a mutable camera, with
/// preallocated host buffers. Construct outside the frame hot path.
pub struct WorldView {
    terrain_state: TerrainEdits,
    composited_edit_revision: u64,
    camera: WorldCamera,
    selected_tool: u8,
    window: Option<Window>,
    terrain: Box<[i16]>,
    light: Box<[u8]>,
    data_revision: u64,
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
            camera: WorldCamera::default(),
            selected_tool: 0,
            window: None,
            terrain: vec![0; MAX_CELLS].into_boxed_slice(),
            light: vec![FULL_LIGHT; MAX_CELLS].into_boxed_slice(),
            data_revision: 0,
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

    pub(crate) fn snapshot_edits(&self) -> Vec<u8> { self.terrain_state.snapshot() }

    pub(crate) fn restore_edits(&mut self, snapshot: &[u8]) -> bool {
        let Ok(validated) = TerrainEdits::from_snapshot(snapshot) else { return false; };
        self.terrain_state = validated;
        self.window = None; // even equivalent revision numbers can describe different cells
        true
    }

    pub(crate) fn viewport(&self, width: i32, height: i32) -> Option<WorldViewport> {
        self.camera.viewport(width, height)
    }

    pub(crate) fn selected_tool(&self) -> u8 { self.selected_tool }

    pub(crate) fn select_tool(&mut self, tool: u8) -> bool {
        if tool > 3 || self.selected_tool == tool { return false; }
        self.selected_tool = tool;
        true
    }

    pub fn paint(&mut self, tile: Tile, brush: Brush, biome: Biome) -> Result<EditReceipt, EditError> {
        let cells = brush.tiles(tile).map_err(|_| EditError::OutOfBounds)?;
        self.terrain_state.paint(cells.map(|t| (t.x, t.y)), biome)
    }

    pub fn frame(&mut self, width: i32, height: i32) -> Option<WorldFrame<'_>> {
        let viewport = self.camera.viewport(width, height)?;
        self.frame_for_viewport(viewport)
    }

    fn frame_for_viewport(&mut self, viewport: WorldViewport) -> Option<WorldFrame<'_>> {
        let key = Window::from_viewport(&viewport);
        let count = key.count()?;
        let edit_revision = self.terrain_state.revision();
        if self.window != Some(key) || self.composited_edit_revision != edit_revision {
            let next_revision = self.data_revision.checked_add(1)?;
            if self.terrain_state.edit_count() == 0 {
                if !climate_view::project(
                    self.terrain_state.seed(), key.x, key.y, key.cols, key.rows,
                    &mut self.terrain[..count],
                ) {
                    return None;
                }
            } else {
                for (i, slot) in self.terrain[..count].iter_mut().enumerate() {
                    let x = key.x + (i % usize::from(key.cols)) as u16;
                    let y = key.y + (i / usize::from(key.cols)) as u16;
                    *slot = climate_view::atlas_id(self.terrain_state.biome_at(x, y)?);
                }
            }
            self.window = Some(key);
            self.composited_edit_revision = edit_revision;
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
        assert_eq!(b.terrain_ids, expected);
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
