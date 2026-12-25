//! Main-looper ABI. EIDOLITH copies the packet during the same native call.
use crate::{ATLAS_BYTES, terrain_atlas::compose_terrain_atlas, world_frame::WorldView};

#[repr(C)]
pub struct DmWorldPacket {
    pub terrain: *const i16,
    pub lights: *const u8,
    pub revision: u64,
    pub cols: i32,
    pub rows: i32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub pitch: f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn dm_world_create() -> *mut WorldView {
    Box::into_raw(Box::new(WorldView::default()))
}

/// # Safety
/// The caller must pass null or the exact live pointer returned by create,
/// once, with no other accesses or outstanding packet consumers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_destroy(view: *mut WorldView) {
    if !view.is_null() {
        drop(unsafe { Box::from_raw(view) });
    }
}

/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_pan(
    view: *mut WorldView, dx: f32, dy: f32, width: i32, height: i32,
) -> i32 {
    unsafe { view.as_mut() }.is_some_and(|v| v.pan(dx, dy, width, height).is_some()) as i32
}

/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_zoom(
    view: *mut WorldView, factor: f32, x: f32, y: f32, width: i32, height: i32,
) -> i32 {
    unsafe { view.as_mut() }.is_some_and(|v| v.zoom_at(factor, x, y, width, height).is_some()) as i32
}

/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
/// Output must point to disjoint writable packet storage. Consume the two
/// returned borrowed ranges before making any other call on view; never
/// free the pointers or hand them directly to an asynchronous worker.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_frame(
    view: *mut WorldView, width: i32, height: i32, out: *mut DmWorldPacket,
) -> i32 {
    if out.is_null() { return 0; }
    let Some(frame) = (unsafe { view.as_mut() }).and_then(|v| v.frame(width, height)) else {
        return 0;
    };
    let v = frame.viewport;
    unsafe { out.write(DmWorldPacket {
        terrain: frame.terrain_ids.as_ptr(), lights: frame.light_levels.as_ptr(),
        revision: frame.data_revision, cols: i32::from(v.cols), rows: i32::from(v.rows),
        origin_x: v.origin_x, origin_y: v.origin_y, pitch: v.tile_pitch,
    }) };
    1
}

/// # Safety
/// At the exact input byte length, non-null out must be writable,
/// exclusively borrowed and contain initialized bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_world_atlas(out: *mut u8, len: i32) -> i32 {
    if out.is_null() || len != ATLAS_BYTES as i32 { return 0; }
    let bytes = unsafe { core::slice::from_raw_parts_mut(out, ATLAS_BYTES) };
    bytes.fill(0);
    compose_terrain_atlas(bytes) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    #[test]
    fn packet_can_be_copied_at_boundary_and_reissued() {
        unsafe {
            let view = dm_world_create();
            let mut out = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(view, 588, 1174, out.as_mut_ptr()), 1);
            let first = out.assume_init();
            let n = (first.cols * first.rows) as usize;
            assert!((1..=16384).contains(&n));
            let ids = core::slice::from_raw_parts(first.terrain, n);
            assert!(ids.iter().all(|id| (32..=40).contains(id)));
            assert!(ids.iter().any(|id| *id != ids[0]), "initial camera must show distinct biomes");
            assert!(core::slice::from_raw_parts(first.lights, n).iter().all(|x| *x == 15));
            let mut out = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_pan(view, -100.0, 0.0, 588, 1174), 1);
            assert_eq!(dm_world_frame(view, 588, 1174, out.as_mut_ptr()), 1);
            assert!(out.assume_init().revision > first.revision);
            assert_eq!(dm_world_frame(view, -1, 1174, core::ptr::null_mut()), 0);
            dm_world_destroy(view);
        }
    }
}
