//! Main-looper ABI. EIDOLITH copies the packet during the same native call.
use crate::{
    ATLAS_BYTES, terrain_atlas::compose_terrain_atlas, terrain_toolbar,
    world_frame::{PreparedRestore, WorldView}, world_pick::pick_world_tile,
};
use demiurge_core::{biome_field::Biome, brush_mask::{Brush, BrushMode, Tile}, surface_region::SurfaceInput, wildlife_grid::Species};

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
    i32::from(compose_terrain_atlas(bytes) && crate::surface_overlay::compose(bytes) && crate::fauna_atlas::compose_fauna_atlas(bytes)
        && crate::settlement_atlas::compose_settlement_atlas(bytes) && crate::shoreline_atlas::compose(bytes))
}

const EDITOR_BIOMES: [Biome;9] = [
    Biome::DeepOcean, Biome::Shallows, Biome::Sand, Biome::Grass, Biome::Forest,
    Biome::Hills, Biome::Mountain, Biome::Snow, Biome::Lava,
];

/// Read current palette selection with request -1, or select an explicit 0–8.
/// Returns -1 when no palette brush is selected, or -2 for an invalid request.
/// This is presentation/input mode only; it does not edit a checkpoint.
///
/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_biome_brush(view: *mut WorldView, request: i32) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return -2; };
    if request == -1 {
        return world.biome_brush().and_then(|b| EDITOR_BIOMES.iter().position(|&v| b == v))
            .map_or(-1, |id| id as i32);
    }
    let Some(&biome) = usize::try_from(request).ok().and_then(|id| EDITOR_BIOMES.get(id)) else {
        return -2;
    };
    world.set_biome_brush(biome);
    request
}

/// Read (-1) or set the session-only biome palette footprint (0 circle, 1 square).
/// Returns -2 for unsupported requests or a null host, without changing selection.
///
/// # Safety
/// Non-null view must be a live exclusive pointer from dm_world_create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_biome_brush_shape(view: *mut WorldView, request: i32) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return -2; };
    match request {
        -1 => i32::from(world.biome_brush_square()),
        0 | 1 => {
            world.set_biome_brush_square(request == 1);
            request
        }
        _ => -2,
    }
}

/// Query (false) or center the camera on the active Lab (true).
///
/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_center_lab(view: *mut WorldView, apply: i32) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return 0; };
    i32::from(match apply {
        0 => world.region_origin().is_some(),
        1 => world.center_lab(),
        _ => false,
    })
}

fn map_brush(radius: u8) -> Brush {
    let mode = if radius == 0 { BrushMode::Single } else { BrushMode::Circle };
    Brush::new(mode, radius).expect("bounded paint radius")
}

/// Returns 1 for a biome edit, 2 for a tool, paint radius or inspector change, 3 for an
/// experiment edit/step/spawn, 4 for a time-mode change, 5 to open the backup picker, -1 when stepping
/// outside the active patch, -2 when a spawn cannot be placed, -3 when
/// changing time without an active patch, -4 for an out-of-lab weather
/// tap, -5 when a camp cannot be founded, -6 for a dry Drain tap,
/// -7 for Drain at the before-first-Step activation water floor, -8 when
/// the Rain footprint accepts no more water, -9 for no ignition, 6 for
/// a Meteor strike, -10 for a Meteor outside the Lab, -11 for a Meteor
/// without capacity or new fuel, -13 when a palette stroke overlaps the
/// active Lab, 7 to announce Quench selection, -14 for Quench on a fire-free target, or 0 for other no-ops.
///
/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
/// Pass physical coordinates for the same camera as the fresh proven frame.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_tap(
    view: *mut WorldView, width: i32, height: i32, x: f32, y: f32,
) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return 0; };
    let visible_tool = if world.biome_brush().is_some() { terrain_toolbar::NO_QUICK_TOOL }
        else { world.selected_tool() };
    if terrain_toolbar::hit_radius_chip(width, height, visible_tool, x, y) {
        if terrain_toolbar::is_surface_radius_tool(visible_tool) {
            world.cycle_water_radius();
        } else {
            world.cycle_paint_radius();
        }
        return 2;
    }
    if let Some(tool) = terrain_toolbar::hit(width, height, x, y) {
        if tool == Some(terrain_toolbar::ACTION_BACKUP) { return 5; }
        if tool == Some(terrain_toolbar::ACTION_TIME) {
            return if world.cycle_clock() { 4 } else { -3 };
        }
        return if tool.is_some_and(|t| world.select_tool(t)) {
            if tool == Some(terrain_toolbar::TOOL_QUENCH) { 7 } else { 2 }
        } else { 0 };
    }
    // The guide isn't a target: never strike through the on-screen prompt.
    if visible_tool == terrain_toolbar::TOOL_METEOR
        && terrain_toolbar::hit_meteor_guide(width, height, world.region_origin().is_some(), x, y)
    { return 0; }
    if world.hit_observatory_at_pixel(width, height, x, y)
        || world.dismiss_camp_inspector_at_pixel(width, height, x, y)
        || world.dismiss_wildlife_inspector_at_pixel(width, height, x, y)
        || world.dismiss_survey_at_pixel(width,height,x,y) { return 2; }
    let tool = world.selected_tool();
    let Some((x, y)) = world.viewport(width, height)
        .and_then(|v| pick_world_tile(&v, width, height, x, y)) else { return 0; };
    if let Some(biome) = world.biome_brush() {
        let center = Tile { x, y };
        let radius = world.paint_radius();
        let brush = if world.biome_brush_square() {
            Brush::new(BrushMode::Square, radius).expect("bounded paint radius")
        } else {
            map_brush(radius)
        };
        if world.brush_crosses_lab(center, brush) { return -13; }
        return i32::from(world.paint(center, brush, biome).is_ok_and(|receipt| receipt.changed != 0));
    }
    if tool == terrain_toolbar::TOOL_CAMP && world.abandoned_camp_at(x, y) {
        return if world.found_camp(x, y).is_some() { 3 } else { -5 };
    }
    if matches!(tool, 0 | terrain_toolbar::TOOL_CAMP)
        && world.toggle_camp_inspector_at_tile(x, y) { return 2; }
    if tool == 0 {
        if world.inspect_civilization_at_tile(x, y) { return 2; }
        // A blank tile may already dismiss wildlife; never consume that
        // established gesture by opening a new panel on the same tap.
        if world.inspect_wildlife_at_tile(x,y) { return 2; }
        return i32::from(world.survey_vacant_tile(width,height,x,y)) * 2;
    }
    if tool == terrain_toolbar::TOOL_STEP {
        return if world.step_surface(x, y).is_some() { 3 } else { -1 };
    }
    if matches!(tool, terrain_toolbar::TOOL_GRAZER | terrain_toolbar::TOOL_PROWLER) {
        let species = if tool == terrain_toolbar::TOOL_GRAZER { Species::Grazer } else { Species::Predator };
        return if world.spawn_wildlife(x, y, species).is_ok() { 3 } else { -2 };
    }
    if tool == terrain_toolbar::TOOL_CAMP {
        return if world.found_camp(x, y).is_some() { 3 } else { -5 };
    }
    if tool == terrain_toolbar::TOOL_METEOR {
        return match world.meteor_surface(x,y) {
            Some(receipt) if receipt.changed() => 6,
            Some(_) => -11,
            None => -10,
        };
    }
    if tool == terrain_toolbar::TOOL_DRAIN {
        return match world.drain_surface(x, y) {
            Some(receipt) if receipt.removed > 0 => 3,
            Some(receipt) if receipt.held_by_activation => -7,
            Some(_) => -6,
            None => -4,
        };
    }
    let weather_change = match tool {
        terrain_toolbar::TOOL_RAIN => Some((world.rain_surface(x, y), -8)),
        terrain_toolbar::TOOL_IGNITE => Some((world.inject_surface(x, y, SurfaceInput::Ignite), -9)),
        terrain_toolbar::TOOL_QUENCH => Some((world.quench_surface(x,y), -14)),
        _ => None,
    };
    if let Some((changed, no_effect)) = weather_change {
        return match changed {
            Some(true) => 3,
            Some(false) => no_effect,
            None => -4,
        };
    }
    let (biome, fluid) = match tool {
        1 => (Biome::DeepOcean, Some(SurfaceInput::Water)),
        2 => (Biome::Forest, None),
        3 => (Biome::Lava, Some(SurfaceInput::Lava)),
        _ => return 0,
    };
    if let Some(fluid) = fluid
        && let Some(changed) = world.inject_surface(x, y, fluid)
    {
        return if changed { 3 } else { 0 };
    }
    let brush = map_brush(world.paint_radius());
    i32::from(world.paint(Tile { x, y }, brush, biome).is_ok_and(|result| result.changed != 0))
}

/// # Safety
/// Non-null view must be a live readable pointer from create. Output must
/// be initialized writable storage of quads * 16 floats, and flags must
/// be initialized storage of quads i32s. Both must be disjoint from view
/// and each other.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_toolbar(
    view: *const WorldView, width: i32, height: i32, out: *mut f32, flags: *mut i32, quads: i32,
) -> i32 {
    if out.is_null() || flags.is_null() || !(1..=1024).contains(&quads) { return 0; }
    let Some(world) = (unsafe { view.as_ref() }) else { return 0; };
    let quads = unsafe { core::slice::from_raw_parts_mut(out.cast::<[f32;16]>(), quads as usize) };
    let flags = unsafe { core::slice::from_raw_parts_mut(flags, quads.len()) };
    flags.fill(0);
    let selected_biome = world.biome_brush();
    let tool = if selected_biome.is_some() { terrain_toolbar::NO_QUICK_TOOL } else { world.selected_tool() };
    let rate = world.clock_state();
    let radius = if terrain_toolbar::is_surface_radius_tool(tool) {
        world.water_radius()
    } else {
        world.paint_radius()
    };
    let meteor_aim = tool == terrain_toolbar::TOOL_METEOR;
    let active_lab = world.region_origin().is_some();
    let guide_budget = if meteor_aim {
        terrain_toolbar::compose_meteor_guide(width, height, active_lab, None)
    } else { 0 };
    let toolbar_budget = guide_budget + terrain_toolbar::quad_count(width, height, tool, rate)
        + terrain_toolbar::radius_chip_quads(width, height, tool, radius, selected_biome);
    // Stage the actual inspector in the tail of the caller's fixed buffer.
    // Its worst-case size is not an entitlement: reserve the camp sprites
    // and lab border before spending room on an optional inspector.
    let inspector_limit = if world.observatory_open() { crate::observatory_panel::MAX_OBSERVATORY_QUADS }
        else if world.camp_inspector_open() { crate::camp_panel::MAX_QUADS }
        else if world.wildlife_inspector_open() { crate::camp_panel::MAX_WILDLIFE_QUADS }
        else { 0 };
    let inspector_room = inspector_limit.min(quads.len().saturating_sub(toolbar_budget + 8));
    let stage = quads.len() - inspector_room;
    let inspector_budget = if inspector_room == 0 { 0 }
        else if world.observatory_open() { world.emit_observatory(width, height, &mut quads[stage..]) }
        else if world.camp_inspector_open() { world.emit_camp_inspector(width, height, &mut quads[stage..]) }
        else { world.emit_wildlife_inspector(width, height, &mut quads[stage..]) };
    let world_out_end = quads.len() - inspector_budget;
    if inspector_budget != 0 {
        quads.copy_within(stage..stage+inspector_budget, world_out_end);
    }
    let world_budget = quads.len().saturating_sub(toolbar_budget + inspector_budget + 8);
    let route_budget = if world.camp_inspector_open() && world_budget >= crate::camp_routes::MAX_QUADS {
        crate::camp_routes::MAX_QUADS
    } else { 0 };
    let marker_count = world.water_mark_quad_budget();
    let marker_budget = if marker_count <= world_budget - route_budget {
        marker_count
    } else { 0 };
    let fauna_cap = world_budget - route_budget - marker_budget;
    let mut used = world.emit_wildlife(width, height, &mut quads[..fauna_cap], &mut flags[..fauna_cap]);
    if world.civilization().is_some() {
        let civ_end = quads.len().saturating_sub(toolbar_budget + inspector_budget + 4 + marker_budget);
        if civ_end > used {
            used += world.emit_civilization_dmr1_fallback(width, height, &mut quads[used..civ_end], &mut flags[used..civ_end]);
        }
    } else {
        let camp_end = (used + 4).min(quads.len().saturating_sub(toolbar_budget + inspector_budget + 4 + route_budget + marker_budget));
        if camp_end > used {
            used += world.emit_camp(width, height, &mut quads[used..camp_end], &mut flags[used..camp_end]);
        }
        if route_budget > 0 {
            used += world.emit_camp_routes(width,height,&mut quads[used..used+route_budget]);
        }
    }
    // Draw the physical patch border behind the toolbar and in front of fauna.
    if world_out_end - used >= 4
        && let Some((x, y)) = world.region_origin()
        && let Some(v) = world.viewport(width, height)
    {
        let side = demiurge_core::surface_region::REGION_SIDE;
        let px = |x: u16| (i32::from(x) - i32::from(v.offset_x)) as f32;
        let py = |y: u16| (i32::from(y) - i32::from(v.offset_y)) as f32;
        let x0 = px(x).mul_add(v.tile_pitch, v.origin_x).floor();
        let x1 = px(x + side).mul_add(v.tile_pitch, v.origin_x).floor();
        let y0 = py(y).mul_add(v.tile_pitch, v.origin_y).floor();
        let y1 = py(y + side).mul_add(v.tile_pitch, v.origin_y).floor();
        let w = width as f32;
        let h = height as f32;
        let mut box_quad = |l: f32, t: f32, r: f32, b: f32| {
            let l = l.clamp(0.0, w); let r = r.clamp(0.0, w);
            let t = t.clamp(0.0, h); let b = b.clamp(0.0, h);
            if l >= r || t >= b { return; }
            quads[used] = [l,t,r,b,0.,0.,0.,0.,0.98,0.69,0.27,0.93,0.98,0.69,0.27,0.93];
            used += 1;
        };
        box_quad(x0-1.0,y0,x0+1.0,y1);
        box_quad(x1-1.0,y0,x1+1.0,y1);
        box_quad(x0,y0-1.0,x1,y0+1.0);
        box_quad(x0,y1-1.0,x1,y1+1.0);
    }
    if marker_budget > 0 {
        used += world.emit_water_mark(width, height, &mut quads[used..used+marker_budget]);
    }
    // Glints may use only spare slots, after the Lab border and before the HUD.
    let glint_end = quads.len().saturating_sub(toolbar_budget + inspector_budget);
    if glint_end > used {
        used += world.emit_wet_glints(width, height, &mut quads[used..glint_end], &mut flags[used..glint_end]);
    }
    used += terrain_toolbar::compose(width, height, tool, rate, &mut quads[used..world_out_end]);
    used += terrain_toolbar::compose_radius_chip(width, height, tool, radius, selected_biome, &mut quads[used..world_out_end]);
    if guide_budget != 0 {
        used += terrain_toolbar::compose_meteor_guide(width, height, active_lab, Some(&mut quads[used..world_out_end]));
    }
    if inspector_budget != 0 {
        quads.copy_within(world_out_end.., used);
        used += inspector_budget;
    }
    // A survey can use only leftover solid slots, never displace world
    // sprites, the toolbar, or an existing camp/animal card.
    if inspector_budget == 0 && !world.observatory_open() && !world.camp_inspector_open() && !world.wildlife_inspector_open() {
        used += world.emit_terrain_survey(width,height,&mut quads[used..]);
    }
    used as i32
}

/// Synthesizes the 512×512×4 Aurelia procedural civilization atlas (`u_surveyor_atlas`).
///
/// # Safety
/// If `len` equals `512 * 512 * 4` and `out` is non-null, `out` must be writable
/// initialized storage of that exact byte length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_make_civilization_atlas(out: *mut u8, len: i32) -> i32 {
    if out.is_null() || len != crate::aurelia_atlas::CIV_ATLAS_BYTES as i32 {
        return 0;
    }
    let bytes = unsafe { core::slice::from_raw_parts_mut(out, crate::aurelia_atlas::CIV_ATLAS_BYTES) };
    i32::from(crate::aurelia_atlas::compose_civilization_atlas(bytes))
}

/// View-only settings: low two bits are graphics profile; bit 2 enables day/night.
///
/// # Safety
/// Non-null view must be a live view from create and not concurrently accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_visual_settings(view: *const WorldView) -> i32 {
    (unsafe { view.as_ref() }).map_or(-1, |world| {
        i32::from(world.render_profile() as u8) | (i32::from(world.daynight_enabled()) << 2)
    })
}

/// Emits ASCII records (ID, tab, label, newline) as a bounded NUL-terminated string.
/// Returns 0 for absent civilizations or insufficient space, without partial output.
///
/// # Safety
/// Non-null view must be a live view. Non-null out must be disjoint and writable for cap bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_settlement_list(view: *const WorldView, out: *mut u8, cap: i32) -> i32 {
    use std::fmt::Write;
    let Some(world) = (unsafe { view.as_ref() }) else { return 0; };
    if out.is_null() || cap<=0 { return 0; }
    let mut text=String::new();
    if let Some(civ) = world.civilization() {
        for s in civ.polis.iter() {
            let name=if s.name.is_empty() { "SETTLEMENT" } else { s.name.as_str() };
            let _=writeln!(&mut text,"{}\t{} - Population {} - ({}, {})",
                s.id.0,name,s.population_count,s.site.0,s.site.1);
        }
    } else if let Some(((x,y),count))=world.legacy_camp_finder_row() {
        let _=writeln!(&mut text,"0\tCAMP - Population {count} - ({x}, {y})");
    }
    if text.is_empty() || text.len()>=cap as usize { return 0; }
    unsafe {
        core::ptr::copy_nonoverlapping(text.as_ptr(),out,text.len());
        out.add(text.len()).write(0);
    }
    text.len() as i32
}

/// Centers the camera and opens a current settlement's Observatory, without simulation edits.
///
/// # Safety
/// Non-null view must be a live, exclusively accessed view from create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_focus_settlement(view: *mut WorldView, id: u32) -> i32 {
    (unsafe { view.as_mut() }).map_or(0, |v| i32::from(v.focus_settlement(
        demiurge_core::civilization::ids::SettlementId(id))))
}

/// Selects an AEGIS-aligned rendering profile (`0` Efficiency .. `3` Overdrive).
///
/// # Safety
/// Non-null `view` must be a live, exclusively accessed pointer from `dm_world_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_set_render_profile(view: *mut WorldView, profile: i32) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return 0; };
    let Ok(raw) = u8::try_from(profile) else { return 0; };
    let Some(p) = crate::titanheart_budget::RenderProfile::from_u8(raw) else { return 0; };
    world.set_render_profile(p);
    1
}

/// Toggles dynamic day/night & localized settlement window lighting (`0` or `1`).
///
/// # Safety
/// Non-null `view` must be a live, exclusively accessed pointer from `dm_world_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_set_daynight(view: *mut WorldView, enabled: i32) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return 0; };
    if enabled != 0 && enabled != 1 { return 0; }
    world.set_daynight_enabled(enabled == 1);
    1
}

/// Explicitly upgrades a legacy single-camp or empty Lab world into `DME4`
/// multi-settlement Pantheon civilization mode.
///
/// # Safety
/// Non-null `view` must be a live, exclusively accessed pointer from `dm_world_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_upgrade_pantheon(view: *mut WorldView) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return 0; };
    i32::from(world.upgrade_to_pantheon())
}

/// Toggles `LOGOS` Q8 recurrent neural decisions (`1`) vs conventional fallback (`0`).
///
/// # Safety
/// Non-null `view` must be a live, exclusively accessed pointer from `dm_world_create`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_set_logos_neural(view: *mut WorldView, enabled: i32) -> i32 {
    let Some(world) = (unsafe { view.as_mut() }) else { return 0; };
    if enabled != 0 && enabled != 1 { return 0; }
    i32::from(world.set_logos_neural(enabled == 1))
}

/// Emits the expanded `DMR2` foreground packet (up to `4096` quads, `selector = 2`
/// Aurelia civilization atlas, `QUAD_FLAG_CRITICAL = 1 << 8` on UI/Observatory,
/// `QUAD_FLAG_PARTICLE = 1 << 12` on glows/smoke/glints, and `out_daylight`).
///
/// Critical UI/toolbar/Observatory slots are reserved FIRST so cosmetic FX can
/// never displace controls or inspectors.
///
/// # Safety
/// Non-null `view` must be readable. `out` and `flags` must be disjoint, initialized
/// writable buffers of `max_quads * 16` floats and `max_quads` `i32`s respectively.
/// `out_daylight`, if non-null, must be a disjoint writable `f32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_scene_v2(
    view: *const WorldView,
    width: i32,
    height: i32,
    out: *mut f32,
    flags: *mut i32,
    max_quads: i32,
    out_daylight: *mut f32,
) -> i32 {
    use crate::titanheart_budget::QUAD_FLAG_CRITICAL;
    if out.is_null() || flags.is_null() || !(1..=4096).contains(&max_quads) {
        return 0;
    }
    let Some(world) = (unsafe { view.as_ref() }) else { return 0; };
    if !out_daylight.is_null() {
        unsafe { out_daylight.write(world.daylight().clamp(0.05, 1.0)); }
    }
    // Match the two independent limits in the pinned LUMEN overlay packer.
    const WORLD_LANE: usize = 3072;
    const HUD_LANE: usize = 1024;
    let cap = (max_quads as usize).min(world.render_profile().max_total_fg_quads());
    let quads = unsafe { core::slice::from_raw_parts_mut(out.cast::<[f32; 16]>(), cap) };
    let flags = unsafe { core::slice::from_raw_parts_mut(flags, cap) };
    flags.fill(0);

    let selected_biome = world.biome_brush();
    let tool = if selected_biome.is_some() { terrain_toolbar::NO_QUICK_TOOL } else { world.selected_tool() };
    let rate = world.clock_state();
    let radius = if terrain_toolbar::is_surface_radius_tool(tool) {
        world.water_radius()
    } else {
        world.paint_radius()
    };
    let meteor_aim = tool == terrain_toolbar::TOOL_METEOR;
    let active_lab = world.region_origin().is_some();
    let guide_budget = if meteor_aim {
        terrain_toolbar::compose_meteor_guide(width, height, active_lab, None)
    } else { 0 };
    let toolbar_budget = guide_budget + terrain_toolbar::quad_count(width, height, tool, rate)
        + terrain_toolbar::radius_chip_quads(width, height, tool, radius, selected_biome);

    // Stage critical inspector/Observatory at the tail first (NEVER dropped for FX).
    let inspector_limit = if world.observatory_open() { crate::observatory_panel::MAX_OBSERVATORY_QUADS }
        else if world.camp_inspector_open() { crate::camp_panel::MAX_QUADS }
        else if world.wildlife_inspector_open() { crate::camp_panel::MAX_WILDLIFE_QUADS }
        else { crate::camp_panel::MAX_SURVEY_QUADS };
    let hud_room = cap.min(HUD_LANE);
    let inspector_room = inspector_limit
        .min(hud_room.saturating_sub(toolbar_budget))
        .min(cap.saturating_sub(toolbar_budget + 8));
    let stage = cap - inspector_room;
    let inspector_budget = if inspector_room == 0 { 0 }
        else if world.observatory_open() { world.emit_observatory(width, height, &mut quads[stage..]) }
        else if world.camp_inspector_open() { world.emit_camp_inspector(width, height, &mut quads[stage..]) }
        else if world.wildlife_inspector_open() { world.emit_wildlife_inspector(width, height, &mut quads[stage..]) }
        else { world.emit_terrain_survey(width, height, &mut quads[stage..]) };
    let world_end = cap.saturating_sub(toolbar_budget + inspector_budget).min(WORLD_LANE);
    if inspector_budget != 0 {
        quads.copy_within(stage..stage + inspector_budget, cap - inspector_budget);
    }

    let mut used = 0usize;
    let fauna_cap = world_end.saturating_sub(8);
    used += world.emit_wildlife(width, height, &mut quads[..fauna_cap], &mut flags[..fauna_cap]);

    if world.civilization().is_some() {
        let civ_cap = world_end.saturating_sub(4);
        if civ_cap > used {
            used += world.emit_civilization_scene_v2(width, height, &mut quads[used..civ_cap], &mut flags[used..civ_cap]);
        }
    } else {
        let route_budget = if world.camp_inspector_open() && world_end.saturating_sub(used) >= crate::camp_routes::MAX_QUADS + 8 {
            crate::camp_routes::MAX_QUADS
        } else { 0 };
        let camp_end = (used + 4).min(world_end.saturating_sub(4 + route_budget));
        if camp_end > used {
            used += world.emit_camp(width, height, &mut quads[used..camp_end], &mut flags[used..camp_end]);
        }
        if route_budget > 0 {
            used += world.emit_camp_routes(width, height, &mut quads[used..used + route_budget]);
        }
    }

    // Lab rim border.
    if world_end.saturating_sub(used) >= 4
        && let Some((x, y)) = world.region_origin()
        && let Some(v) = world.viewport(width, height)
    {
        let side = demiurge_core::surface_region::REGION_SIDE;
        let px = |x: u16| (i32::from(x) - i32::from(v.offset_x)) as f32;
        let py = |y: u16| (i32::from(y) - i32::from(v.offset_y)) as f32;
        let x0 = px(x).mul_add(v.tile_pitch, v.origin_x).floor();
        let x1 = px(x + side).mul_add(v.tile_pitch, v.origin_x).floor();
        let y0 = py(y).mul_add(v.tile_pitch, v.origin_y).floor();
        let y1 = py(y + side).mul_add(v.tile_pitch, v.origin_y).floor();
        let (w, h) = (width as f32, height as f32);
        let mut box_quad = |l: f32, t: f32, r: f32, b: f32| {
            let l = l.clamp(0.0, w); let r = r.clamp(0.0, w);
            let t = t.clamp(0.0, h); let b = b.clamp(0.0, h);
            if l >= r || t >= b { return; }
            quads[used] = [l, t, r, b, 0., 0., 0., 0., 0.98, 0.69, 0.27, 0.93, 0.98, 0.69, 0.27, 0.93];
            used += 1;
        };
        box_quad(x0 - 1.0, y0, x0 + 1.0, y1);
        box_quad(x1 - 1.0, y0, x1 + 1.0, y1);
        box_quad(x0, y0 - 1.0, x1, y0 + 1.0);
        box_quad(x0, y1 - 1.0, x1, y1 + 1.0);
    }

    let marker_count = world.water_mark_quad_budget();
    if marker_count > 0 && marker_count <= world_end.saturating_sub(used) {
        used += world.emit_water_mark(width, height, &mut quads[used..used + marker_count]);
    }
    if world_end > used {
        used += world.emit_wet_glints(width, height, &mut quads[used..world_end], &mut flags[used..world_end]);
    }

    // Critical UI layer: toolbar, chips, guide, and Observatory/inspector marked `QUAD_FLAG_CRITICAL`.
    let hud_start = used;
    let hud_end = (used + toolbar_budget.min(hud_room)).min(cap);
    used += terrain_toolbar::compose(width, height, tool, rate, &mut quads[used..hud_end]);
    used += terrain_toolbar::compose_radius_chip(width, height, tool, radius, selected_biome, &mut quads[used..hud_end]);
    if guide_budget != 0 {
        used += terrain_toolbar::compose_meteor_guide(width, height, active_lab, Some(&mut quads[used..hud_end]));
    }
    if inspector_budget != 0 {
        let src_start = cap - inspector_budget;
        if used + inspector_budget <= cap {
            quads.copy_within(src_start..cap, used);
            used += inspector_budget;
        }
    }
    for f in &mut flags[hud_start..used] {
        *f = QUAD_FLAG_CRITICAL;
    }

    used as i32
}

/// Advance the active lab using a caller-owned monotonic timestamp in
/// nanoseconds. Returns actual simulation ticks completed (0 through 8).
///
/// # Safety
/// Non-null view must be live and exclusively accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_pump(view: *mut WorldView, now_ns: u64) -> i32 {
    (unsafe { view.as_mut() }).map_or(0, |v| i32::from(v.pump_clock(now_ns)))
}

/// Drop elapsed time at a lifecycle boundary. Keeps the selected speed; the
/// first active pump re-anchors. The host must not pump while inactive.
///
/// # Safety
/// Non-null view must be live and exclusively accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_pause_clock(view: *mut WorldView) {
    if let Some(view) = unsafe { view.as_mut() } { view.pause_clock(); }
}

/// Selected clock multiplier: 0 (paused/no lab), 1, 2, 5 or 10 (Fast).
///
/// # Safety
/// Non-null view must be a live readable pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_clock_rate(view: *const WorldView) -> i32 {
    (unsafe { view.as_ref() }).and_then(WorldView::clock_state)
        .map_or(0, |rate| i32::from(rate.multiplier()))
}

/// Query (-1) or select a real Lab clock multiplier (0, 1, 2, 5, 10).
/// Returns the selected rate, -1 without a Lab, or -2 for invalid input.
///
/// # Safety
/// Non-null view must be a live, exclusively accessed pointer from create.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_select_clock_rate(view: *mut WorldView, request: i32) -> i32 {
    use demiurge_core::sim_clock::SimRate;
    let Some(world) = (unsafe { view.as_mut() }) else { return -2; };
    let selected = match request {
        -1 => world.clock_state(),
        0 => world.select_clock_rate(SimRate::Paused),
        1 => world.select_clock_rate(SimRate::X1),
        2 => world.select_clock_rate(SimRate::X2),
        5 => world.select_clock_rate(SimRate::X5),
        10 => world.select_clock_rate(SimRate::Fast),
        _ => return -2,
    };
    selected.map_or(-1, |rate| i32::from(rate.multiplier()))
}

/// # Safety
/// Non-null view must be readable and out must be disjoint writable storage
/// of at least capacity bytes. Null or insufficient buffers are not written.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_snapshot(
    view: *const WorldView, out: *mut u8, capacity: i32,
) -> i32 {
    if out.is_null() || capacity <= 0 { return 0; }
    let Some(view) = (unsafe { view.as_ref() }) else { return 0; };
    let Some(bytes) = view.snapshot_edits() else { return 0; };
    if bytes.len() > capacity as usize { return 0; }
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    bytes.len() as i32
}

/// # Safety
/// Both input regions must be live and nonoverlapping (exclusive access
/// for view, readable initialized bytes for the payload).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_world_restore(
    view: *mut WorldView, bytes: *const u8, len: i32,
) -> i32 {
    const MAX: usize = demiurge_core::civilization_snapshot::MAX_WORLD_V4_BYTES;
    if bytes.is_null() || len <= 0 || len as usize > MAX { return 0; }
    let Some(view) = (unsafe { view.as_mut() }) else { return 0; };
    i32::from(view.restore_edits(unsafe { core::slice::from_raw_parts(bytes, len as usize) }))
}

/// Fully decode a portable candidate without a world or renderer handle.
///
/// # Safety
/// A non-null pointer must refer to len initialized, readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_prepare_world_restore(
    bytes: *const u8, len: i32,
) -> *mut PreparedRestore {
    const MAX: usize = demiurge_core::civilization_snapshot::MAX_WORLD_V4_BYTES;
    if bytes.is_null() || len <= 0 || len as usize > MAX { return core::ptr::null_mut(); }
    let bytes = unsafe { core::slice::from_raw_parts(bytes, len as usize) };
    PreparedRestore::decode(bytes).map_or(core::ptr::null_mut(), |p| Box::into_raw(Box::new(p)))
}

/// Consume one prepared box, clearing the slot first. A null slot is a no-op.
///
/// # Safety
/// A non-null slot must be exclusively writable and contain null or an owned
/// pointer returned by dm_prepare_world_restore. Any non-null view is live
/// and must be exclusively accessible, with no in-use render packet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_finish_world_restore(
    view: *mut WorldView, slot: *mut *mut PreparedRestore,
) -> i32 {
    let Some(slot) = (unsafe { slot.as_mut() }) else { return 0; };
    let prepared = core::mem::replace(slot, core::ptr::null_mut());
    if prepared.is_null() { return 0; }
    let prepared = unsafe { Box::from_raw(prepared) };
    let Some(view) = (unsafe { view.as_mut() }) else { return 0; };
    view.install_restore(*prepared);
    1
}

/// Create a detached canonical terrain checkpoint for a new seed. Does not
/// accept or mutate any world, renderer, Android save, or recovery handle.
///
/// # Safety
/// Non-null output must be valid exclusively writable storage of 32 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_seed_world_checkpoint(seed: u64, output: *mut u8, cap: i32) -> i32 {
    const EMPTY_DME1_BYTES: i32 = 32;
    if output.is_null() || cap != EMPTY_DME1_BYTES { return 0; }
    let bytes = demiurge_core::terrain_edits::TerrainEdits::new(seed).snapshot();
    if bytes.len() != EMPTY_DME1_BYTES as usize { return 0; }
    unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()); }
    EMPTY_DME1_BYTES
}

/// Stateless backup inspection. No game, renderer, or save handle is accepted.
///
/// # Safety
/// Non-null bytes must point to len initialized bytes. Non-null output must
/// point to at least cap writable bytes disjoint from the input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dm_inspect_backup(
    bytes: *const u8, len: i32, output: *mut u8, cap: i32,
) -> i32 {
    const MAX: usize = demiurge_core::civilization_snapshot::MAX_WORLD_V4_BYTES;
    if bytes.is_null() || len <= 0 || len as usize > MAX || output.is_null() || cap <= 0 {
        return 0;
    }
    let bytes = unsafe { core::slice::from_raw_parts(bytes, len as usize) };
    let Ok(description) = demiurge_core::backup_inspection::describe(bytes) else { return 0; };
    if description.len() >= cap as usize { return 0; } // include trailing NUL for JNI
    unsafe {
        core::ptr::copy_nonoverlapping(description.as_ptr(), output, description.len());
        output.add(description.len()).write(0);
    }
    description.len() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    #[test]
    fn detached_seed_checkpoint_keeps_all_bits_and_never_touches_active_world() {
        use demiurge_core::terrain_edits::TerrainEdits;
        unsafe {
            let active = dm_world_create();
            let prior = (&*active).snapshot_edits().unwrap();
            let mut bytes = [0xA5; 32];
            assert_eq!(dm_seed_world_checkpoint(0, core::ptr::null_mut(), 32), 0);
            for invalid in [-1, 0, 31, 33] {
                assert_eq!(dm_seed_world_checkpoint(0, bytes.as_mut_ptr(), invalid), 0);
                assert_eq!(bytes, [0xA5; 32]);
            }
            for seed in [0, 1 << 63, u64::MAX] {
                assert_eq!(dm_seed_world_checkpoint(seed, bytes.as_mut_ptr(), 32), 32);
                assert_eq!(bytes.as_slice(), TerrainEdits::new(seed).snapshot());
                let verified = TerrainEdits::from_snapshot(&bytes).unwrap();
                assert_eq!(verified.seed(), seed);
                let fresh = dm_world_create();
                assert_eq!(dm_world_restore(fresh, bytes.as_ptr(), 32), 1);
                assert_eq!((&*fresh).snapshot_edits().unwrap(), bytes);
                assert!((&*fresh).region_origin().is_none());
                dm_world_destroy(fresh);
            }
            assert_eq!((&*active).snapshot_edits().unwrap(), prior);
            dm_world_destroy(active);
        }
    }

    #[test]
    fn prepared_restore_is_detached_and_consumed_once_then_presents_selected_seed() {
        use demiurge_core::terrain_edits::TerrainEdits;
        let mut terrain = TerrainEdits::new(9_413);
        terrain.paint([(256,256)], Biome::Lava).unwrap();
        let new = terrain.snapshot();
        let create_candidate = |b: &[u8]| unsafe { dm_prepare_world_restore(b.as_ptr(), b.len() as i32) };
        unsafe {
            let world = dm_world_create();
            let before = (&*world).snapshot_edits().unwrap();
            let mut frame = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(world, 588, 1174, frame.as_mut_ptr()),1);
            let before_revision = frame.assume_init().revision;
            assert_ne!(before,new);
            let mut candidate = create_candidate(&new);
            assert!(!candidate.is_null());
            assert_eq!((&*world).snapshot_edits().as_deref(),Some(before.as_slice()));

            let mut invalid = new.clone();
            *invalid.last_mut().unwrap() ^= 1;
            assert!(create_candidate(&invalid).is_null());
            assert!(create_candidate(&new[..new.len()-1]).is_null());
            assert!(create_candidate(&vec![0; 98_117]).is_null());
            assert_eq!((&*world).snapshot_edits().as_deref(),Some(before.as_slice()));

            let mut discarded = create_candidate(&before);
            assert!(!discarded.is_null());
            assert_eq!(dm_finish_world_restore(core::ptr::null_mut(),&mut discarded),0);
            assert!(discarded.is_null());
            assert_eq!((&*world).snapshot_edits().as_deref(),Some(before.as_slice()));

            assert_eq!(dm_finish_world_restore(world,&mut candidate),1);
            assert!(candidate.is_null());
            assert_eq!(dm_finish_world_restore(world,&mut candidate),0);
            assert_eq!((&*world).snapshot_edits().as_deref(),Some(new.as_slice()));
            assert_eq!((&*world).selected_tool(),0);
            let mut frame = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(world,588,1174,frame.as_mut_ptr()),1);
            let frame = frame.assume_init();
            assert!(frame.revision>before_revision);
            let vp = (&*world).viewport(588,1174).unwrap();
            let at = usize::from(256-vp.offset_y)*usize::from(vp.cols)+usize::from(256-vp.offset_x);
            assert_eq!(*frame.terrain.add(at), crate::climate_view::atlas_id(Biome::Lava));
            dm_world_destroy(world);
        }
    }

    #[test]
    fn backup_inspection_uses_detached_bytes_and_rejects_corrupt_input() {
        use demiurge_core::terrain_edits::TerrainEdits;

        let live = WorldView::default();
        live.viewport(588, 1174).unwrap();
        let before = live.snapshot_edits().unwrap();
        let payload = TerrainEdits::new(u64::MAX).snapshot();
        let source_before = payload.clone();
        let mut summary = [0u8; 256];
        let inspect = |bytes: &[u8], out: &mut [u8]| unsafe {
            dm_inspect_backup(bytes.as_ptr(), bytes.len() as i32, out.as_mut_ptr(), out.len() as i32)
        };
        let length = inspect(&payload, &mut summary) as usize;
        assert!(length > 0);
        assert_eq!(summary[length], 0);
        assert_eq!(core::str::from_utf8(&summary[..length]).unwrap(),
            "Format: DME1\nSeed: 18446744073709551615\nWorld: 512 x 512 tiles\nLab: absent\nCamp: absent\n");
        assert_eq!(payload, source_before);
        assert_eq!(live.snapshot_edits().as_deref(), Some(before.as_slice()));

        let mut invalid = payload.clone();
        let last = invalid.len() - 1;
        invalid[last] ^= 1;
        let mut untouched = [0x55u8; 256];
        assert_eq!(inspect(&invalid, &mut untouched), 0);
        assert_eq!(inspect(&payload[..last], &mut untouched), 0);
        assert_eq!(inspect(&payload, &mut untouched[..length]), 0);
        assert_eq!(untouched, [0x55u8; 256]);
    }

    #[test]
    fn quench_native_toolbar_tap_reopens_and_replays() {
        use demiurge_core::{lab_snapshot, terrain_edits::TerrainEdits};
        let (w,h)=(588,1174);
        let tap=(294.,587.);
        let mut edits = TerrainEdits::new(4507);
        edits.paint((254..=258).flat_map(|y|(254..=258).map(move|x|(x,y))),Biome::Forest).unwrap();
        let initial=edits.snapshot();
        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,initial.as_ptr(),initial.len() as i32),1);
            let choose=|world,tool| {
                let p=(0..h).rev().step_by(3).find_map(|y|(0..w).step_by(3).find_map(|x|
                    (terrain_toolbar::hit(w,h,x as f32,y as f32)==Some(Some(tool)))
                        .then_some((x as f32,y as f32)))).unwrap();
                let code=if tool==terrain_toolbar::TOOL_QUENCH {7} else {2};
                assert_eq!(dm_world_tap(world,w,h,p.0,p.1),code);
            };
            let hit=|world|dm_world_tap(world,w,h,tap.0,tap.1);
            choose(world,terrain_toolbar::TOOL_QUENCH);
            assert_eq!(hit(world),-4);
            assert_eq!((&*world).snapshot_edits().unwrap(),initial);
            choose(world,terrain_toolbar::TOOL_STEP);
            assert_eq!(hit(world),3);
            choose(world,terrain_toolbar::TOOL_IGNITE);
            assert_eq!(hit(world),3);
            let burning=(&*world).snapshot_edits().unwrap();
            let (old_lab,_)=lab_snapshot::restore(&burning).unwrap().experiment.unwrap();
            assert!(old_lab.tile(256,256).unwrap().burning);
            choose(world,terrain_toolbar::TOOL_QUENCH);
            assert_eq!(hit(world),3);
            let quenched=(&*world).snapshot_edits().unwrap();
            let (new_lab,_)=lab_snapshot::restore(&quenched).unwrap().experiment.unwrap();
            let mut expected=*old_lab.tile(256,256).unwrap();
            expected.burning=false;
            assert_eq!(*new_lab.tile(256,256).unwrap(),expected);
            assert_eq!(new_lab.tick_count(),old_lab.tick_count());
            assert_eq!(hit(world),-14);
            assert_eq!((&*world).snapshot_edits().unwrap(),quenched);
            let reopened=dm_world_create();
            assert_eq!(dm_world_restore(reopened,quenched.as_ptr(),quenched.len() as i32),1);
            assert_eq!((&*reopened).snapshot_edits().unwrap(),quenched);
            for p in [world,reopened] { choose(p,terrain_toolbar::TOOL_STEP); assert_eq!(hit(p),3); }
            assert_eq!((&*world).snapshot_edits(),(&*reopened).snapshot_edits());
            dm_world_destroy(reopened);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn native_quench_radius_snuffs_only_affected_flames_and_replays() {
        use demiurge_core::{lab_snapshot, terrain_edits::TerrainEdits};
        const W: i32 = 588;
        const H: i32 = 1174;
        const MARK: [f32; 4] = [0.78, 0.67, 1.0, 0.91];
        let mut edits = TerrainEdits::new(4507);
        edits.paint((256..=267).flat_map(|y| (256..=267).map(move |x| (x, y))),
            Biome::Forest).unwrap();
        let initial = edits.snapshot();
        unsafe {
            let world = dm_world_create();
            assert_eq!(dm_world_restore(world, initial.as_ptr(), initial.len() as i32), 1);
            let v = (&*world).viewport(W, H).unwrap();
            let point = |x: u16, y: u16| {
                ((i32::from(x) - i32::from(v.offset_x)) as f32 * v.tile_pitch + v.origin_x + v.tile_pitch / 2.,
                 (i32::from(y) - i32::from(v.offset_y)) as f32 * v.tile_pitch + v.origin_y + v.tile_pitch / 2.)
            };
            let find = |match_control: &dyn Fn(f32, f32) -> bool| {
                (0..H).rev().step_by(3).find_map(|y| (0..W).step_by(3).find_map(|x|
                    match_control(x as f32, y as f32).then_some((x as f32, y as f32)))).unwrap()
            };
            let choose = |view, tool| {
                let (x, y) = find(&|x, y| terrain_toolbar::hit(W, H, x, y) == Some(Some(tool)));
                assert_eq!(dm_world_tap(view, W, H, x, y), if tool == terrain_toolbar::TOOL_QUENCH {7} else {2});
            };
            let press = |view, x, y| {
                let (px, py) = point(x, y);
                dm_world_tap(view, W, H, px, py)
            };
            let bytes = |view: *mut WorldView| (&*view).snapshot_edits().unwrap();
            let quads = |view| {
                let mut quads = [[0.; 16]; 1024];
                let mut flags = [0; 1024];
                let n = dm_world_toolbar(view, W, H, quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 1024);
                assert!((1..=1024).contains(&n));
                quads.into_iter().take(n as usize).filter(|q| q[8..12] == MARK).collect::<Vec<_>>()
            };
            choose(world, terrain_toolbar::TOOL_STEP);
            assert_eq!(press(world, 256, 256), 3);
            choose(world, terrain_toolbar::TOOL_IGNITE);
            // (257,256) is two cells from the center and needs R2. The fire
            // at (256,256) is just outside R2 and remains a live source.
            let fires = [(259, 256), (260, 256), (257, 256), (256, 256)];
            for (x, y) in fires { assert_eq!(press(world, x, y), 3); }
            let burning = bytes(world);
            let (mut expected, animals) = lab_snapshot::restore(&burning).unwrap().experiment.unwrap();
            choose(world, terrain_toolbar::TOOL_QUENCH);
            assert_eq!((&*world).water_radius(), 1);
            let (x, y) = find(&|x, y| terrain_toolbar::hit_radius_chip(W, H, terrain_toolbar::TOOL_QUENCH, x, y));
            assert_eq!(dm_world_tap(world, W, H, x, y), 2); // R1 → R2
            assert_eq!(bytes(world), burning);
            assert_eq!((&*world).water_radius(), 2);
            assert_eq!((&*world).paint_radius(), 1);
            assert_eq!(press(world, 259, 255), -4);
            assert_eq!(bytes(world), burning);
            assert!(quads(world).is_empty());
            assert_eq!(press(world, 259, 256), 3);
            assert_eq!(expected.quench_with_radius(259, 256, 2), Some(3));
            let extinguished = bytes(world);
            let (changed, next_animals) = lab_snapshot::restore(&extinguished).unwrap().experiment.unwrap();
            assert_eq!(changed, expected); // All fuel, water, lava, stone and ticks unchanged.
            assert_eq!(next_animals.checkpoint(), animals.checkpoint());
            assert!(changed.tile(256, 256).unwrap().burning);
            let marks = quads(world);
            assert_eq!(marks.len(), 12);
            for (x, y) in fires.into_iter().take(3) {
                let left = (f32::from(x) - f32::from(v.offset_x)).mul_add(v.tile_pitch, v.origin_x).floor();
                let top = (f32::from(y) - f32::from(v.offset_y)).mul_add(v.tile_pitch, v.origin_y).floor();
                assert!(marks.iter().any(|q| q[0] == left && q[1] == top));
            }
            assert_eq!(press(world, 259, 256), -14);
            assert!(quads(world).is_empty());
            assert_eq!(bytes(world), extinguished);
            let fresh = dm_world_create();
            assert_eq!(dm_world_restore(fresh, extinguished.as_ptr(), extinguished.len() as i32), 1);
            assert_eq!(bytes(fresh), extinguished);
            assert!(quads(fresh).is_empty());
            assert_eq!((&*fresh).water_radius(), 1);
            // Step once through native input on each viewport after the save.
            for ptr in [world, fresh] {
                choose(ptr, terrain_toolbar::TOOL_STEP);
                let v = (&*ptr).viewport(W, H).unwrap();
                let (tx, ty) = (&*ptr).region_origin().unwrap();
                let px = (i32::from(tx+8)-i32::from(v.offset_x)) as f32 * v.tile_pitch + v.origin_x + v.tile_pitch / 2.;
                let py = (i32::from(ty+8)-i32::from(v.offset_y)) as f32 * v.tile_pitch + v.origin_y + v.tile_pitch / 2.;
                assert_eq!(dm_world_tap(ptr, W, H, px, py), 3);
            }
            assert_eq!(bytes(world), bytes(fresh));
            dm_world_destroy(fresh);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn meteor_is_a_real_native_power_and_recovers_tick_zero_save() {
        const W: i32 = 588;
        const H: i32 = 1174;
        let center = (294.,587.);
        unsafe {
            let world = dm_world_create();
            let choose = |tool| {
                let p = (0..H).rev().step_by(3).find_map(|y| (0..W).step_by(3).find_map(|x| {
                    let p=(x as f32,y as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(world,W,H,p.0,p.1),2);
            };
            let v = (&*world).viewport(W,H).unwrap();
            let (cx,cy)=pick_world_tile(&v,W,H,center.0,center.1).unwrap();
            choose(terrain_toolbar::TOOL_METEOR);
            assert_eq!(dm_world_tap(world,W,H,center.0,center.1),6);
            let snapshot=(&*world).snapshot_edits().unwrap();
            let decoded=demiurge_core::lab_snapshot::restore(&snapshot).unwrap();
            let (lab, animals)=decoded.experiment.unwrap();
            let tile=lab.tile(cx,cy).unwrap();
            assert_eq!(tile.lava,lab.baseline_tile(cx,cy).unwrap().lava+96);
            assert_eq!((lab.tick_count(),animals.animals().len()),(0,0));
            let reopened=dm_world_create();
            assert_eq!(dm_world_restore(reopened,snapshot.as_ptr(),snapshot.len() as i32),1);
            assert_eq!((&*reopened).snapshot_edits().unwrap(),snapshot);
            let mut packet=MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(reopened,W,H,packet.as_mut_ptr()),1);
            let p=packet.assume_init();
            let v=(&*reopened).viewport(W,H).unwrap();
            let index=usize::from(cy-v.offset_y)*p.cols as usize+usize::from(cx-v.offset_x);
            assert_eq!(*p.terrain.add(index),crate::climate_view::atlas_id(Biome::Lava));
            dm_world_destroy(reopened);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn meteor_aim_guide_changes_with_lab_and_never_strikes_through_the_label() {
        use terrain_toolbar::{compose_meteor_guide, TOOL_METEOR};
        for (w, h) in [(320, 720), (1076, 1631), (2076, 2152)] {
            unsafe {
                let world = dm_world_create();
                let (x, y) = (0..h).rev().step_by(5).find_map(|y|
                    (0..w).step_by(5).find_map(|x|
                        (terrain_toolbar::hit(w, h, x as f32, y as f32) == Some(Some(TOOL_METEOR)))
                            .then_some((x as f32, y as f32)))).unwrap();
                let mut quads = [[0.;16];1024];
                let mut flags = [0;1024];
                let mut guide = [[0.;16];256];
                let mut draw = || {
                    let n = dm_world_toolbar(world,w,h,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024);
                    assert!((1..=1024).contains(&n));
                    quads[..n as usize].to_vec()
                };
                let check = |frame: &[[f32;16]], guide: &[[f32;16]]| {
                    assert!(frame.windows(guide.len()).any(|q| q == guide));
                };
                let pristine = (&*world).snapshot_edits().unwrap();
                let before = compose_meteor_guide(w,h,false,Some(&mut guide));
                assert_ne!(before, 0);
                assert!(!draw().windows(before).any(|q| q == &guide[..before]));
                assert_eq!(dm_world_tap(world,w,h,x,y), 2);
                check(&draw(), &guide[..before]);
                let p = guide[0];
                let tip = |p: [f32;16]| ((p[0] + p[2]) / 2., (p[1] + p[3]) / 2.);
                let (tx,ty) = tip(p);
                assert_eq!(dm_world_tap(world,w,h,tx,ty), 0);
                assert_eq!((&*world).snapshot_edits().unwrap(), pristine);
                assert_eq!(dm_world_tap(world,w,h,w as f32 / 2., h as f32 / 2.), 6);
                let impacted = (&*world).snapshot_edits().unwrap();
                assert_ne!(impacted, pristine);
                assert!(!draw().windows(before).any(|q| q == &guide[..before]));
                let after = compose_meteor_guide(w,h,true,Some(&mut guide));
                assert_ne!(after, 0);
                check(&draw(), &guide[..after]);
                let (tx,ty) = tip(guide[0]);
                assert_eq!(dm_world_tap(world,w,h,tx,ty), 0);
                assert_eq!((&*world).snapshot_edits().unwrap(), impacted);
                let (x, y) = (0..h).rev().step_by(5).find_map(|y|
                    (0..w).step_by(5).find_map(|x|
                        (terrain_toolbar::hit(w, h, x as f32, y as f32) == Some(Some(0)))
                            .then_some((x as f32, y as f32)))).unwrap();
                assert_eq!(dm_world_tap(world,w,h,x,y), 2);
                assert!(!draw().windows(after).any(|q| q == &guide[..after]));
                dm_world_destroy(world);
            }
        }
    }

    #[test]
    fn water_feedback_draws_exact_changed_cells_and_never_enters_a_save() {
        use demiurge_core::{lab_snapshot, surface_region::SurfaceRegion};
        const W: i32 = 588;
        const H: i32 = 1174;
        const RAIN: [f32; 4] = [0.49, 0.88, 1.0, 0.91];
        const DRAIN: [f32; 4] = [0.57, 1.0, 0.67, 0.91];
        unsafe {
            let world = dm_world_create();
            let choose = |tool| {
                let (x,y) = (0..H).rev().step_by(4).find_map(|y| (0..W).step_by(4).find_map(|x|
                    (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(tool)))
                        .then_some((x as f32,y as f32)))).unwrap();
                assert_eq!(dm_world_tap(world,W,H,x,y),2);
            };
            let tap = |(x,y)| dm_world_tap(world,W,H,x,y);
            let save = || (&*world).snapshot_edits().unwrap();
            let read = |save: &[u8]| lab_snapshot::restore(save).unwrap().experiment.unwrap().0;
            let marks = |color: [f32;4]| {
                let mut quads = [[0.;16];1024];
                let mut flags = [0;1024];
                let count = dm_world_toolbar(world,W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024);
                assert!((1..=1024).contains(&count));
                quads[..count as usize].iter().zip(&flags).filter_map(|(quad, flag)| {
                    (quad[8..12] == color).then(|| {
                        assert_eq!(*flag,0);
                        assert!(quad[0] < quad[2] && quad[1] < quad[3]);
                        *quad
                    })
                }).collect::<Vec<_>>()
            };
            choose(terrain_toolbar::TOOL_STEP);
            assert_eq!(tap((294.,587.)),3);
            let v = (&*world).viewport(W,H).unwrap();
            let before = read(&save());
            let (x,y) = before.origin();
            let px = |x:u16| (f32::from(x)-f32::from(v.offset_x)).mul_add(v.tile_pitch,v.origin_x).floor();
            let py = |y:u16| (f32::from(y)-f32::from(v.offset_y)).mul_add(v.tile_pitch,v.origin_y).floor();
            let point = |x,y| (px(x)+v.tile_pitch*0.5,py(y)+v.tile_pitch*0.5);
            let verify = |older: &SurfaceRegion, newer: &SurfaceRegion, color| {
                let quads = marks(color);
                let footprint: Vec<_> = SurfaceRegion::water_brush().tiles(Tile {x,y}).unwrap()
                    .filter(|t| older.tile(t.x,t.y).map(|c|c.water) != newer.tile(t.x,t.y).map(|c|c.water))
                    .collect();
                assert!(!footprint.is_empty());
                assert_eq!(quads.len(),footprint.len()*4);
                for tile in footprint {
                    assert!(quads.iter().any(|q|
                        q[0] == px(tile.x) && q[2] == px(tile.x+1) && q[1] == py(tile.y)));
                }
            };
            choose(terrain_toolbar::TOOL_RAIN);
            assert_eq!(tap(point(x,y)),3);
            let rained = save();
            verify(&before,&read(&rained),RAIN);
            assert_eq!(save(),rained);
            assert_eq!(tap(point(x-1,y)),-4);
            assert!(marks(RAIN).is_empty());
            assert_eq!(save(),rained);

            choose(terrain_toolbar::TOOL_DRAIN);
            assert_eq!(tap(point(x,y)),3);
            let drained = save();
            verify(&read(&rained),&read(&drained),DRAIN);
            assert_eq!(save(),drained);
            assert_eq!(dm_world_restore(world,drained.as_ptr(),drained.len() as i32),1);
            assert!(marks(RAIN).is_empty() && marks(DRAIN).is_empty());
            assert_eq!(save(),drained);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn water_radius_native_taps_clip_and_preserve_an_adjacent_rain_channel() {
        use demiurge_core::{
            lab_snapshot, surface_region::SurfaceRegion, terrain_edits::TerrainEdits,
        };
        const W: i32 = 588;
        const H: i32 = 1174;
        const SEED: u64 = crate::world_frame::DEFAULT_WORLD_SEED;
        unsafe {
            let world = dm_world_create();
            let v = (&*world).viewport(W, H).unwrap();
            let tile = |dx: i32, dy: i32| {
                ((dx as f32 + 0.5).mul_add(v.tile_pitch, W as f32 * 0.5),
                 (dy as f32 + 0.5).mul_add(v.tile_pitch, H as f32 * 0.5))
            };
            let (x, y) = pick_world_tile(&v, W, H, tile(0, 0).0, tile(0, 0).1).unwrap();
            let tap = |(x, y)| dm_world_tap(world, W, H, x, y);
            let find = |accept: &dyn Fn(f32, f32) -> bool| {
                (0..H).rev().step_by(3).find_map(|y| (0..W).step_by(3).find_map(|x|
                    accept(x as f32, y as f32).then_some((x as f32, y as f32)))).unwrap()
            };
            let choose = |tool| {
                assert_eq!(tap(find(&|x, y| terrain_toolbar::hit(W, H, x, y)
                    == Some(Some(tool)))), 2);
            };
            let chip = |tool| {
                assert_eq!(tap(find(&|x, y| terrain_toolbar::hit_radius_chip(W, H, tool, x, y))), 2);
            };
            let save = || (&*world).snapshot_edits().unwrap();
            let decode = || lab_snapshot::restore(&save()).unwrap().experiment.unwrap().0;
            let mark = |color: [f32; 4]| {
                let mut quads = [[0.; 16]; 1024];
                let mut flags = [0; 1024];
                let count = dm_world_toolbar(world, W, H, quads.as_mut_ptr().cast(),
                    flags.as_mut_ptr(), 1024);
                assert!((1..=1024).contains(&count));
                quads.into_iter().take(count as usize)
                    .filter(|q| q[8..12] == color).collect::<Vec<_>>()
            };
            choose(terrain_toolbar::TOOL_DRAIN);
            let pristine = save();
            assert_eq!(tap(tile(0,0)), -4);
            assert_eq!(save(), pristine);
            choose(terrain_toolbar::TOOL_RAIN);
            chip(terrain_toolbar::TOOL_RAIN); // R1 → R2
            assert_eq!((&*world).water_radius(), 2);
            assert_eq!((&*world).paint_radius(), 1);
            assert_eq!(save(), pristine);
            let terrain = TerrainEdits::new(SEED);
            let mut expected = SurfaceRegion::new(&terrain, x, y).unwrap();
            let receipt = expected.rain_with_radius(x, y, 32, 2).unwrap();
            assert_eq!(receipt.changed_cells, 6);
            assert_eq!(tap(tile(0, 0)), 3);
            assert_eq!(decode(), expected);
            const RAIN: [f32; 4] = [0.49, 0.88, 1.0, 0.91];
            const DRAIN: [f32; 4] = [0.57, 1.0, 0.67, 0.91];
            let quads = mark(RAIN);
            assert_eq!(quads.len(), 24);
            for t in SurfaceRegion::water_brush_radius(2).unwrap().tiles(Tile { x, y }).unwrap()
                .filter(|t| expected.contains(t.x, t.y)) {
                let left = (f32::from(t.x) - f32::from(v.offset_x))
                    .mul_add(v.tile_pitch, v.origin_x).floor();
                let top = (f32::from(t.y) - f32::from(v.offset_y))
                    .mul_add(v.tile_pitch, v.origin_y).floor();
                assert!(quads.iter().any(|q| q[0] == left && q[1] == top));
            }
            // The same compact packet can also represent the full uncut
            // 13-cell circle, not just the six cells at the corner.
            assert_eq!(expected.rain_with_radius(x + 4, y + 4, 32, 2)
                .unwrap().changed_cells, 13);
            assert_eq!(tap(tile(4, 4)), 3);
            assert_eq!(decode(), expected);
            assert_eq!(mark(RAIN).len(), 52);
            let wet = save();
            assert_eq!(tap(tile(-1, 0)), -4); // Center out of bounds, even though footprint overlaps Lab.
            assert!(mark(RAIN).is_empty());
            assert_eq!(save(), wet);
            choose(terrain_toolbar::TOOL_DRAIN);
            assert_eq!((&*world).water_radius(), 2); // Rain and Drain share it.
            chip(terrain_toolbar::TOOL_DRAIN); // R2 → R0
            assert_eq!((&*world).water_radius(), 0);
            assert_eq!(expected.drain_with_radius(x, y, 0).unwrap().removed, 32);
            assert_eq!(tap(tile(0, 0)), 3);
            assert_eq!(decode(), expected);
            let drain = mark(DRAIN);
            assert_eq!(drain.len(), 4);
            let left = (f32::from(x) - f32::from(v.offset_x))
                .mul_add(v.tile_pitch, v.origin_x).floor();
            let top = (f32::from(y) - f32::from(v.offset_y))
                .mul_add(v.tile_pitch, v.origin_y).floor();
            assert!(drain.iter().any(|q| q[0] == left && q[1] == top));
            assert_eq!(decode().tile(x+1, y).unwrap().water, 32);
            let drained = save();
            assert_eq!(tap(tile(0, 0)), -6);
            assert!(mark(DRAIN).is_empty());
            assert_eq!(save(), drained);
            assert_eq!(dm_world_restore(world, drained.as_ptr(), drained.len() as i32), 1);
            assert_eq!((&*world).water_radius(), 1);
            assert_eq!(save(), drained);
            assert_eq!(decode(), expected);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn first_rain_tap_anchors_a_tick_zero_lab_and_replays_exactly() {
        use demiurge_core::{
            lab_snapshot, surface_region::SurfaceRegion, terrain_edits::TerrainEdits,
        };
        const W: i32 = 588;
        const H: i32 = 1174;
        const SEED: u64 = crate::world_frame::DEFAULT_WORLD_SEED;
        unsafe {
            let run = || {
                let view = dm_world_create();
                let viewport = (&*view).viewport(W, H).unwrap();
                let target = (W as f32 / 2., H as f32 / 2.);
                let (x, y) = pick_world_tile(&viewport, W, H, target.0, target.1).unwrap();
                assert!((&*view).snapshot_edits().unwrap().starts_with(b"DME1"));
                let choose = |tool| {
                    let (sx, sy) = (0..H).rev().step_by(4).find_map(|sy|
                        (0..W).step_by(4).find_map(|sx|
                            (terrain_toolbar::hit(W, H, sx as f32, sy as f32)
                                == Some(Some(tool))).then_some((sx as f32, sy as f32))
                        )).unwrap();
                    assert_eq!(dm_world_tap(view, W, H, sx, sy), 2);
                };
                choose(terrain_toolbar::TOOL_RAIN);
                assert_eq!(dm_world_tap(view, W, H, target.0, target.1), 3);
                let bytes = (&*view).snapshot_edits().unwrap();
                let (surface, wildlife) = lab_snapshot::restore(&bytes).unwrap().experiment.unwrap();
                let mut expected = SurfaceRegion::new(&TerrainEdits::new(SEED), x, y).unwrap();
                let receipt = expected.rain(x, y, 32).unwrap();
                assert_eq!(receipt.changed_cells, 3); // Clipped at the anchored patch corner.
                assert_eq!(surface, expected);
                assert_eq!(surface.tick_count(), 0);
                assert!(wildlife.animals().is_empty());
                assert_eq!((&*view).emit_water_mark(W, H, &mut [[0.; 16]; 20]),
                    usize::from(receipt.changed_cells) * 4);
                assert_eq!(dm_world_restore(view, bytes.as_ptr(), bytes.len() as i32), 1);
                assert_eq!((&*view).snapshot_edits().unwrap(), bytes);
                assert!(!(&*view).has_water_mark());
                choose(terrain_toolbar::TOOL_STEP);
                assert_eq!(dm_world_tap(view, W, H, target.0, target.1), 3);
                let stepped = (&*view).snapshot_edits().unwrap();
                let (after, _) = lab_snapshot::restore(&stepped).unwrap().experiment.unwrap();
                expected.step(Default::default()).unwrap();
                assert_eq!(after, expected);
                dm_world_destroy(view);
                (bytes, stepped)
            };
            assert_eq!(run(), run());
        }
    }

    #[test]
    fn weather_receipts_distinguish_no_effect_from_committed_terrain() {
        const W: i32 = 588;
        const H: i32 = 1174;
        const X: f32 = 294.;
        const Y: f32 = 587.;
        unsafe {
            let view = dm_world_create();
            let choose = |id| {
                let (x, y) = (0..H).rev().step_by(4).find_map(|y|
                    (0..W).step_by(4).find_map(|x|
                        (terrain_toolbar::hit(W, H, x as f32, y as f32) == Some(Some(id)))
                            .then_some((x as f32, y as f32)))).unwrap();
                assert_eq!(dm_world_tap(view, W, H, x, y), 2);
            };
            let tap = || dm_world_tap(view, W, H, X, Y);
            let state = || {
                let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(view, W, H, packet.as_mut_ptr()), 1);
                let p = packet.assume_init();
                (p.revision, core::slice::from_raw_parts(p.terrain, (p.cols * p.rows) as usize).to_vec(),
                    (&*view).snapshot_edits().unwrap())
            };
            choose(terrain_toolbar::TOOL_DRAIN);
            let empty = state();
            assert!(empty.2.starts_with(b"DME1"));
            assert_eq!(tap(), -4);
            assert_eq!(state(), empty);
            choose(terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(), 3);
            choose(terrain_toolbar::TOOL_RAIN);
            let dry = state();
            assert!(dry.2.starts_with(b"DME2"));
            let lab = demiurge_core::lab_snapshot::restore(&dry.2).unwrap().experiment.unwrap().0;
            let v = (&*view).viewport(W,H).unwrap();
            // The same native -4 after Lab creation can mean outside the
            // boundary. The live save envelope disambiguates the two cases.
            let outside = (0..H).step_by(8).find_map(|y| (0..W).step_by(8).find_map(|x| {
                let p = (x as f32,y as f32);
                (terrain_toolbar::hit(W,H,p.0,p.1).is_none()
                    && pick_world_tile(&v,W,H,p.0,p.1).is_some_and(|(tx,ty)| !lab.contains(tx,ty)))
                    .then_some(p)
            })).expect("one visible tile outside the lab");
            assert_eq!(dm_world_tap(view,W,H,outside.0,outside.1),-4);
            assert_eq!(state(), dry);
            let mut committed = 0;
            for _ in 0..33 {
                let before = state();
                match tap() {
                    3 => committed += 1,
                    -8 => { assert_eq!(state(), before); break; }
                    other => panic!("unexpected Rain receipt {other}"),
                }
            }
            assert!((1..33).contains(&committed));
            let saturated = state();
            assert!(saturated.0 > dry.0);
            assert_ne!(saturated.1, dry.1);
            assert_eq!(tap(), -8);
            assert_eq!(state(), saturated);
            choose(terrain_toolbar::TOOL_IGNITE);
            assert_eq!(tap(), -9);
            assert_eq!(state(), saturated);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn center_lab_native_control_preserves_zoom_clock_and_save_across_fold() {
        unsafe {
            const W: i32 = 588;
            const H: i32 = 1174;
            let view = dm_world_create();
            let viewport = |w,h| (&*view).viewport(w,h).unwrap();
            let initial = viewport(W,H);
            let pristine = (&*view).snapshot_edits().unwrap();
            assert_eq!(dm_world_center_lab(view, 0), 0);
            assert_eq!(dm_world_center_lab(view, 1), 0);
            assert_eq!(viewport(W,H), initial);
            assert_eq!((&*view).snapshot_edits().unwrap(), pristine);

            let step = (0..H).rev().step_by(4).find_map(|y| (0..W).step_by(4).find_map(|x|
                (terrain_toolbar::hit(W,H,x as f32,y as f32) == Some(Some(terrain_toolbar::TOOL_STEP)))
                    .then_some((x as f32,y as f32)))).unwrap();
            assert_eq!(dm_world_tap(view,W,H,step.0,step.1),2);
            assert_eq!(dm_world_tap(view,W,H,294.,587.),3);
            let (lab_x,lab_y) = (&*view).region_origin().unwrap();
            assert_eq!(dm_world_select_clock_rate(view, 5), 5);
            let saved = (&*view).snapshot_edits().unwrap();
            assert_eq!(dm_world_zoom(view, 1.6, 294.,587., W,H),1);
            let pitch = viewport(W,H).tile_pitch;
            assert_eq!(dm_world_pan(view, 700.,-620.,W,H),1);
            let moved = viewport(W,H);
            let frame_revision = |w,h| {
                let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(view,w,h,packet.as_mut_ptr()),1);
                packet.assume_init().revision
            };
            // World packet revision is viewport-data-specific, not the save version.
            let before = frame_revision(W,H);
            assert_eq!(dm_world_center_lab(view, 0),1);
            assert_eq!(dm_world_center_lab(view, -1),0);
            assert_eq!(viewport(W,H), moved);
            assert_eq!(dm_world_center_lab(view, 1),1);
            assert!(frame_revision(W,H) > before);
            assert_eq!(viewport(W,H).tile_pitch, pitch);
            for (w,h) in [(W,H),(2076,2152),(2152,2076)] {
                assert_eq!(pick_world_tile(&viewport(w,h),w,h,w as f32/2.,h as f32/2.),
                    Some((lab_x + 16,lab_y + 16)));
            }
            assert_eq!(dm_world_clock_rate(view),5);
            assert_eq!((&*view).snapshot_edits().unwrap(), saved);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn native_camera_keeps_world_center_across_fold_sized_packets_then_anchors_inner_pinch() {
        unsafe {
            let view = dm_world_create();
            let saved = (&*view).snapshot_edits().unwrap();
            let coords = |w: i32, h: i32, x: f32, y: f32| {
                let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(view, w, h, packet.as_mut_ptr()), 1);
                let p = packet.assume_init();
                let v = (&*view).viewport(w, h).unwrap();
                assert_eq!((p.cols, p.rows), (i32::from(v.cols), i32::from(v.rows)));
                ((x-p.origin_x)/p.pitch+f32::from(v.offset_x),
                    (y-p.origin_y)/p.pitch+f32::from(v.offset_y))
            };
            let near = |a: (f32, f32), b: (f32, f32)| {
                assert!((a.0-b.0).abs() < 0.001 && (a.1-b.1).abs() < 0.001, "{a:?} != {b:?}");
            };
            let (w,h) = (1076,1635);
            assert_eq!(dm_world_pan(view, -81., 135., w, h), 1);
            assert_eq!(dm_world_zoom(view, 1.2, 420., 620., w, h), 1);
            let cover = coords(w,h,538.,817.5);
            let (w,h) = (2076,2152);
            near(cover, coords(w,h,1038.,1076.));
            let focus_before = coords(w,h,790.,920.);
            assert_eq!(dm_world_zoom(view, 1.4, 790., 920., w, h), 1);
            near(focus_before, coords(w,h,790.,920.));
            let inner = coords(w,h,1038.,1076.);
            near(inner, coords(2152,2076,1076.,1038.));
            near(inner, coords(1076,1635,538.,817.5));
            assert_eq!((&*view).snapshot_edits().unwrap(), saved);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn biome_palette_writes_nine_semantic_biomes_and_keeps_lab_boundary_atomic() {
        const W:i32=588;
        const H:i32=1174;
        unsafe {
            let view=dm_world_create();
            let center=(294.,587.);
            let pixel=|view:*mut WorldView,x:u16,y:u16| {
                let v=(&*view).viewport(W,H).unwrap();
                (v.origin_x + (f32::from(x) - f32::from(v.offset_x) + 0.5)*v.tile_pitch,
                    v.origin_y + (f32::from(y) - f32::from(v.offset_y) + 0.5)*v.tile_pitch)
            };
            let pick=|view:*mut WorldView,x:f32,y:f32| {
                pick_world_tile(&(&*view).viewport(W,H).unwrap(),W,H,x,y).unwrap()
            };
            let tab=|id:u8| {
                (0..H).rev().step_by(4).find_map(|y|(0..W).step_by(4).find_map(|x|
                    (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(id)))
                        .then_some((x as f32,y as f32)))).unwrap()
            };
            let (x,y)=pick(view,center.0,center.1);
            let tap=|view,x,y| dm_world_tap(view,W,H,x,y);
            let mut quads=[[0.;16];1024];
            let mut flags=[0;1024];
            assert_eq!(dm_world_biome_brush(view,-1),-1);
            for (id,&biome) in EDITOR_BIOMES.iter().enumerate() {
                let n = dm_world_toolbar(view,W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024);
                assert!(n>0);
                let initial=(&*view).snapshot_edits().unwrap();
                assert_eq!(dm_world_biome_brush(view,id as i32),id as i32);
                assert_eq!(dm_world_biome_brush(view,-1),id as i32);
                assert_eq!(dm_world_biome_brush(view,9),-2);
                assert_eq!(dm_world_biome_brush(view,i32::MIN),-2);
                assert_eq!(dm_world_biome_brush(view,-1),id as i32);
                assert_eq!((&*view).snapshot_edits().unwrap(),initial);
                let n2 = dm_world_toolbar(view,W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024);
                assert!(n2>n);
                assert!((0..=1).contains(&tap(view,center.0,center.1)));
                let result=(&*view).snapshot_edits().unwrap();
                let save=demiurge_core::terrain_edits::TerrainEdits::from_snapshot(&result).unwrap();
                assert_eq!(save.biome_at(x,y),Some(biome));
                assert_eq!(dm_world_restore(view,result.as_ptr(),result.len() as i32),1);
                assert_eq!(dm_world_biome_brush(view,-1),-1);
                assert_eq!((&*view).snapshot_edits().unwrap(),result);
            }
            let step=tab(terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(view,step.0,step.1),2);
            assert_eq!(tap(view,center.0,center.1),3);
            let (lx,ly)=(&*view).region_origin().unwrap();
            let edge=pixel(view,lx-1,ly+3); // Center outside, radius-one cross enters Lab.
            assert_eq!(pick(view,edge.0,edge.1),(lx-1,ly+3));
            assert_eq!(dm_world_biome_brush(view,7),7);
            let prior=(&*view).snapshot_edits().unwrap();
            assert_eq!(tap(view,edge.0,edge.1),-13);
            assert_eq!(tap(view,center.0,center.1),-13);
            assert_eq!((&*view).snapshot_edits().unwrap(),prior);
            let pan=tab(0);
            assert_eq!(tap(view,pan.0,pan.1),2);
            assert_eq!(dm_world_biome_brush(view,-1),-1);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn direct_lab_speed_is_authoritative_and_preserves_state_and_clock_phase() {
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let view = dm_world_create();
            let read = || dm_world_select_clock_rate(view, -1);
            let select = |rate| dm_world_select_clock_rate(view, rate);
            let save = || (&*view).snapshot_edits().unwrap();
            let terrain = save();
            assert_eq!(dm_world_select_clock_rate(core::ptr::null_mut(), 2), -2);
            assert_eq!(read(), -1);
            assert_eq!(select(10), -1);
            assert_eq!(select(3), -2);
            assert_eq!(save(), terrain);
            let toolbar = |id| (0..H).rev().step_by(4).find_map(|y|
                (0..W).step_by(4).find_map(|x|
                    (terrain_toolbar::hit(W, H, x as f32, y as f32)
                        == Some(Some(id))).then_some((x as f32, y as f32))
                )).unwrap();
            let (step_x, step_y) = toolbar(terrain_toolbar::TOOL_STEP);
            assert_eq!(dm_world_tap(view, W, H, step_x, step_y), 2);
            assert_eq!(dm_world_tap(view, W, H, 294., 587.), 3);
            let before = save();
            let revision = || {
                let mut p = MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(view, W, H, p.as_mut_ptr()), 1);
                p.assume_init().revision
            };
            let r = revision();
            assert_eq!(read(), 0);
            for rate in [10, 1, 5, 2, 0] {
                assert_eq!(select(rate), rate);
                assert_eq!(read(), rate);
                assert_eq!(dm_world_clock_rate(view), rate);
                assert_eq!(select(i32::MIN), -2);
                assert_eq!(read(), rate);
                assert_eq!(save(), before);
                assert_eq!(revision(), r);
            }

            assert_eq!(select(2), 2);
            assert_eq!(dm_world_pump(view, 10), 0);
            assert_eq!(dm_world_pump(view, 50_000_010), 0);
            assert_eq!(select(2), 2); // Do not drop a half tick on repeat.
            assert_eq!(dm_world_pump(view, 100_000_010), 1);
            assert!(revision() > r);
            assert_ne!(save(), before);

            assert_eq!(dm_world_pump(view, 150_000_010), 0);
            assert_eq!(select(10), 10); // A changed rate drops half-tick debt.
            assert_eq!(dm_world_pump(view, 2_000_000_000), 0);
            assert_eq!(dm_world_pump(view, 2_019_999_999), 0);
            assert_eq!(dm_world_pump(view, 2_020_000_000), 1);

            let (time_x, time_y) = toolbar(terrain_toolbar::ACTION_TIME);
            let checkpoint = save();
            assert_eq!(dm_world_tap(view, W, H, time_x, time_y), 4);
            assert_eq!(read(), 0);
            assert_eq!(dm_world_pump(view, 2_300_000_000), 0);
            assert_eq!(save(), checkpoint);
            assert_eq!(select(5), 5);
            assert_eq!(dm_world_restore(view, checkpoint.as_ptr(), checkpoint.len() as i32), 1);
            assert_eq!(read(), 0);
            assert_eq!(save(), checkpoint);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn biome_shape_changes_exact_packets_but_not_the_session_save_contract() {
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            assert_eq!(dm_world_biome_brush_shape(core::ptr::null_mut(), 1), -2);
            for (shape, want) in [(0, [5, 13, 1]), (1, [9, 25, 1])] {
                let view = dm_world_create();
                let before = (&*view).snapshot_edits().unwrap();
                assert_eq!(dm_world_biome_brush_shape(view, -1), 0);
                assert_eq!(dm_world_biome_brush_shape(view, shape), shape);
                assert_eq!(dm_world_biome_brush_shape(view, 2), -2);
                assert_eq!(dm_world_biome_brush_shape(view, -1), shape);
                assert_eq!(dm_world_biome_brush(view, 8), 8); // Lava
                assert_eq!((&*view).snapshot_edits().unwrap(), before);
                let control = (0..H).find_map(|y| (0..W).find_map(|x|
                    terrain_toolbar::hit_radius_chip(W, H, terrain_toolbar::NO_QUICK_TOOL, x as f32, y as f32)
                        .then_some((x as f32, y as f32)))).unwrap();
                let packet = || {
                    let mut p = MaybeUninit::<DmWorldPacket>::uninit();
                    assert_eq!(dm_world_frame(view, W, H, p.as_mut_ptr()), 1);
                    let p = p.assume_init();
                    core::slice::from_raw_parts(p.terrain, (p.cols * p.rows) as usize).to_vec()
                };
                for (i, y) in [500., 630., 780.].into_iter().enumerate() {
                    if i != 0 { assert_eq!(dm_world_tap(view, W, H, control.0, control.1), 2); }
                    let before = packet();
                    assert_eq!(dm_world_tap(view, W, H, 294., y), 1);
                    let after = packet();
                    assert_eq!(after.iter().zip(&before).filter(|(a,b)| a != b).count(), want[i]);
                }
                let saved = (&*view).snapshot_edits().unwrap();
                assert_eq!(dm_world_restore(view, saved.as_ptr(), saved.len() as i32), 1);
                assert_eq!(dm_world_biome_brush_shape(view, -1), 0);
                assert_eq!((&*view).snapshot_edits().unwrap(), saved);
                dm_world_destroy(view);
            }
        }
    }

    #[test]
    fn square_corner_touch_blocks_entire_biome_stroke_at_lab_boundary() {
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let view = dm_world_create();
            assert!((&mut *view).select_tool(terrain_toolbar::TOOL_STEP));
            assert_eq!(dm_world_tap(view, W, H, 294., 587.), 3);
            let (lx, ly) = (&*view).region_origin().unwrap();
            let v = (&*view).viewport(W, H).unwrap();
            let center = Tile { x: lx - 1, y: ly - 1 };
            let x = v.origin_x + (f32::from(center.x) - f32::from(v.offset_x) + 0.5) * v.tile_pitch;
            let y = v.origin_y + (f32::from(center.y) - f32::from(v.offset_y) + 0.5) * v.tile_pitch;
            assert_eq!(pick_world_tile(&v, W, H, x, y), Some((center.x, center.y)));
            assert_eq!(dm_world_biome_brush(view, 8), 8);
            let before = (&*view).snapshot_edits().unwrap();
            assert_eq!(dm_world_biome_brush_shape(view, 1), 1);
            assert_eq!(dm_world_tap(view, W, H, x, y), -13);
            assert_eq!((&*view).snapshot_edits().unwrap(), before);
            assert_eq!(dm_world_biome_brush_shape(view, 0), 0);
            assert_eq!(dm_world_tap(view, W, H, x, y), 1);
            assert_ne!((&*view).snapshot_edits().unwrap(), before);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn paint_radius_cycles_through_native_taps_and_exact_world_packet_masks() {
        const W:i32=588;
        const H:i32=1174;
        unsafe {
            let view = dm_world_create();
            let packet = || {
                let mut p=MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(view,W,H,p.as_mut_ptr()),1);
                let p=p.assume_init();
                (p.revision,core::slice::from_raw_parts(p.terrain,(p.cols*p.rows) as usize).to_vec())
            };
            let control = (0..H).find_map(|y|(0..W).find_map(|x|
                terrain_toolbar::hit_radius_chip(W,H,3,x as f32,y as f32).then_some((x as f32,y as f32))
            )).expect("paint radius chip");
            let lava = (0..H).rev().step_by(4).find_map(|y|(0..W).step_by(4).find_map(|x|
                (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(3))).then_some((x as f32,y as f32))
            )).expect("Lava tool");
            assert_eq!(dm_world_tap(view,W,H,lava.0,lava.1),2);
            assert_eq!(dm_world_biome_brush_shape(view, 1), 1); // Quick Lava keeps circles.
            for (radius,y,expected) in [(1,500.,5),(2,630.,13),(0,780.,1)] {
                if radius != 1 {
                    let save=(&*view).snapshot_edits();
                    let before=packet();
                    assert_eq!(dm_world_tap(view,W,H,control.0,control.1),2);
                    assert_eq!(packet(),before);
                    assert_eq!((&*view).snapshot_edits(),save);
                }
                assert_eq!((&*view).paint_radius(),radius);
                let before=packet();
                assert_eq!(dm_world_tap(view,W,H,294.,y),1);
                let after=packet();
                assert_eq!(after.1.iter().zip(&before.1).filter(|(a,b)|a!=b).count(),expected);
                assert!(after.0>before.0);
            }
            let saved=(&*view).snapshot_edits().unwrap();
            assert_eq!(dm_world_restore(view,saved.as_ptr(),saved.len() as i32),1);
            assert_eq!((&*view).paint_radius(),1);
            assert_eq!((&*view).selected_tool(),0);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn pan_survey_reports_actual_base_and_lab_water_without_changing_the_save_or_frame() {
        use demiurge_core::{biome_field::Biome,lab_snapshot};
        const W:i32=588;
        const H:i32=1174;
        unsafe {
            let world=dm_world_create();
            let choose=|tool| {
                let (x,y)=(0..H).rev().step_by(4).find_map(|y| (0..W).step_by(4).find_map(|x|
                    (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(tool)))
                        .then_some((x as f32,y as f32)))).unwrap();
                assert_eq!(dm_world_tap(world,W,H,x,y),2);
            };
            let tap=|(x,y)| dm_world_tap(world,W,H,x,y);
            let view=|capacity| {
                let mut q=vec![[0.;16];capacity];
                let mut flags=vec![0;capacity];
                let used=dm_world_toolbar(world,W,H,q.as_mut_ptr().cast(),flags.as_mut_ptr(),capacity as i32) as usize;
                q.truncate(used);
                flags.truncate(used);
                (q,flags)
            };
            let save=|| (&*world).snapshot_edits().unwrap();
            let frame=|| {
                let mut raw=MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(world,W,H,raw.as_mut_ptr()),1);
                let raw=raw.assume_init();
                (raw.revision,core::slice::from_raw_parts(raw.terrain,(raw.cols*raw.rows) as usize).to_vec())
            };
            let center=(294.,500.);
            let projection=(&*world).viewport(W,H).unwrap();
            let (x,y)=pick_world_tile(&projection,W,H,center.0,center.1).unwrap();
            let initial=save();
            let biome=lab_snapshot::restore(&initial).unwrap().terrain.biome_at(x,y).unwrap();
            let show=|x,y,biome,water,elevation| {
                let mut expected=[[0.;16];crate::camp_panel::MAX_SURVEY_QUADS];
                let n=crate::camp_panel::compose_survey(W,H,x,y,biome,water,elevation,&mut expected);
                let got=view(1024);
                assert!(n>0 && got.0.ends_with(&expected[..n]));
                assert!(got.1[got.1.len()-n..].iter().all(|f| *f==0));
                expected[0]
            };
            let without=view(1024);
            let revision=frame();
            assert_eq!(tap(center),2);
            let card=show(x,y,biome,None,None);
            assert_eq!(view(without.0.len()),without,"tight buffer must not lose existing quads");
            assert_eq!(save(),initial);
            assert_eq!(frame(),revision);
            assert_eq!(tap(((card[0]+card[2])/2.,(card[1]+card[3])/2.)),2);
            assert_eq!(view(1024),without);
            assert_eq!(tap(center),2);
            assert_eq!(tap(center),2);
            assert_eq!(view(1024),without);

            // Use a real paint command to prove the card samples edits rather
            // than just reflecting the generated seed or the terrain atlas.
            let (new_id,new_biome)=if biome == Biome::Forest {(3,Biome::Grass)} else {(4,Biome::Forest)};
            assert_eq!(dm_world_biome_brush(world,new_id),new_id);
            assert_eq!(tap(center),1);
            choose(0);
            let after_paint=save();
            assert_eq!(tap(center),2);
            show(x,y,new_biome,None,None);
            assert_eq!(save(),after_paint);

            // Meteor starts a Lab without actors. Rain adds actual standing
            // water; returning to Pan samples the current tile, not a forecast.
            choose(terrain_toolbar::TOOL_METEOR);
            assert_eq!(tap(center),6);
            choose(terrain_toolbar::TOOL_RAIN);
            assert_eq!(tap(center),3);
            choose(0);
            let wet=save();
            let (surface,_)=lab_snapshot::restore(&wet).unwrap().experiment.unwrap();
            let water=surface.tile(x,y).unwrap().water;
            assert_eq!(water,32);
            let wet_frame=frame();
            assert_eq!(tap(center),2);
            show(x,y,new_biome,Some(water),Some(surface.tile(x,y).unwrap().elevation as u8));
            assert_eq!(save(),wet);
            assert_eq!(frame(),wet_frame);
            assert_eq!(dm_world_restore(world,wet.as_ptr(),wet.len() as i32),1);
            assert_eq!((&*world).emit_terrain_survey(W,H,&mut [[0.;16];200]),0);
            assert_eq!(save(),wet);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn pan_survey_native_reads_two_distinct_prepared_lab_elevations() {
        use demiurge_core::{lab_snapshot, surface_region::{SurfaceRegion,REGION_SIDE,REGION_TILES},
            terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid};
        let terrain=TerrainEdits::new(4507);
        let lab=SurfaceRegion::new(&terrain,257,257).unwrap();
        let grid=WildlifeGrid::new(4507,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let snapshot=lab_snapshot::snapshot(&terrain,&lab,&grid).unwrap();
        let (ox,oy)=lab.origin();
        // Choose two distinct elevations on the same underlying biome.
        let first=(ox+4,oy+10);
        let t=lab.tile(first.0,first.1).unwrap();
        let biome=lab.baseline_biome(first.0,first.1).unwrap();
        let second=(oy+4..oy+24).flat_map(|y|(ox+4..ox+24).map(move|x|(x,y)))
            .find(|&(x,y)| lab.baseline_biome(x,y)==Some(biome) &&
                lab.tile(x,y).is_some_and(|different| different.elevation!=t.elevation)).unwrap();
        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,snapshot.as_ptr(),snapshot.len() as i32),1);
            for (w,h) in [(288,320),(588,1174),(2076,2152),(2152,2076)] {
                let v=(&*world).viewport(w,h).unwrap();
                for (x,y) in [first,second] {
                    let px=(f32::from(x)-f32::from(v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
                    let py=(f32::from(y)-f32::from(v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
                    assert_eq!(dm_world_tap(world,w,h,px,py),2);
                    let t=lab.tile(x,y).unwrap();
                    let mut expected=[[0.;16];crate::camp_panel::MAX_SURVEY_QUADS];
                    let mut control=expected;
                    let n=crate::camp_panel::compose_survey(w,h,x,y,biome,Some(t.water),
                        Some(u8::try_from(t.elevation).unwrap()),&mut expected);
                    let cn=crate::camp_panel::compose_survey(w,h,x,y,biome,Some(t.water),None,&mut control);
                    assert!(n>cn && cn>0);
                    assert_eq!(expected[0],control[0]);
                    let mut fallback=control;
                    let fn_=crate::camp_panel::compose_survey(w,h,x,y,biome,Some(t.water),
                        Some(t.elevation as u8),&mut fallback[..cn]);
                    assert_eq!(&fallback[..fn_],&control[..cn]);
                    let mut q=[[0.;16];1024]; let mut flags=[0;1024];
                    let used=dm_world_toolbar(world,w,h,q.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) as usize;
                    assert!(q[..used].ends_with(&expected[..n]));
                    assert_eq!(dm_world_tap(world,w,h,px,py),2); // dismiss
                    assert_eq!((&*world).snapshot_edits().unwrap(),snapshot);
                }
            }
            dm_world_destroy(world);
        }
    }

    #[test]
    fn vacant_pan_survey_respects_camp_and_wildlife_selection_and_dismiss() {
        use demiurge_core::{settlement::Settlement,settlement_snapshot,terrain_edits::TerrainEdits,
            surface_region::{SurfaceRegion,REGION_SIDE},wildlife_grid::WildlifeGrid};
        const W:i32=588;
        const H:i32=1174;
        let (sx,sy)=(242,242);
        let mut terrain=TerrainEdits::new(4507);
        for y in sy..sy+REGION_SIDE {
            terrain.paint((sx..sx+REGION_SIDE).map(|x|(x,y)),Biome::Forest).unwrap();
        }
        let region=SurfaceRegion::new(&terrain,sx,sy).unwrap();
        let (sx,sy)=region.origin();
        let mut grid=WildlifeGrid::new(terrain.seed(),REGION_SIDE,REGION_SIDE,vec![20;1024]).unwrap();
        let id=grid.spawn(Species::Grazer,14,12,42,|_,_|true).unwrap();
        // An actor shares the Camp tile to verify Camp still wins there.
        grid.spawn(Species::Grazer,11,12,42,|_,_|true).unwrap();
        let camp=Settlement::found(&region,sx+11,sy+12).unwrap();
        let saved=settlement_snapshot::snapshot(&terrain,&region,&grid,&camp).unwrap();
        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,saved.as_ptr(),saved.len() as i32),1);
            let projection=(&*world).viewport(W,H).unwrap();
            let screen=|x:u16,y:u16| {
                let wx=f32::from(x)-f32::from(projection.offset_x)+0.5;
                let wy=f32::from(y)-f32::from(projection.offset_y)+0.5;
                (wx.mul_add(projection.tile_pitch,projection.origin_x),wy.mul_add(projection.tile_pitch,projection.origin_y))
            };
            let tap=|x,y| { let (px,py)=screen(x,y); dm_world_tap(world,W,H,px,py) };
            let survey=|| (&*world).emit_terrain_survey(W,H,&mut [[0.;16];200]);
            let (blank_x,blank_y)=(sx+13,sy+13);
            assert_eq!(tap(blank_x,blank_y),2);
            assert!(survey()>0);
            assert_eq!(tap(sx+11,sy+12),2);
            assert!((&*world).camp_inspector_open());
            assert!(!(&*world).wildlife_inspector_open());
            assert_eq!(survey(),0);
            assert_eq!(tap(blank_x,blank_y),0);
            assert!((&*world).camp_inspector_open());
            let mut panel=[[0.;16];crate::camp_panel::MAX_QUADS];
            assert!((&*world).emit_camp_inspector(W,H,&mut panel)>0);
            let p=panel[0];
            assert_eq!(dm_world_tap(world,W,H,(p[0]+p[2])/2.,(p[1]+p[3])/2.),2);
            assert!(!(&*world).camp_inspector_open());
            assert_eq!(survey(),0);
            assert_eq!(tap(sx+14,sy+12),2);
            assert_eq!((&*world).inspected_wildlife().unwrap().0,id);
            assert_eq!(tap(blank_x,blank_y),2,"first blank tap dismisses the existing animal");
            assert!(!(&*world).wildlife_inspector_open());
            assert_eq!(survey(),0);
            assert_eq!(tap(blank_x,blank_y),2);
            assert!(survey()>0);
            assert_eq!((&*world).snapshot_edits().unwrap(),saved);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn toolbar_tap_selects_before_map_tap_changes_atlas_ids() {
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let view = dm_world_create();
            let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(view, W, H, packet.as_mut_ptr()), 1);
            let before = packet.assume_init();
            let n = (before.cols * before.rows) as usize;
            let before_ids = core::slice::from_raw_parts(before.terrain, n).to_vec();
            assert_eq!(dm_world_tap(view, W, H, 294.0, 500.0), 2); // Pan survey is read-only.
            let lava_button = (0..H).rev().step_by(4).find_map(|y|
                (0..W).step_by(4).find_map(|x| {
                    let (x, y) = (x as f32, y as f32);
                    (terrain_toolbar::hit(W, H, x, y) == Some(Some(3))).then_some((x, y))
                })
            ).expect("large Lava touch target");
            assert_eq!(dm_world_tap(view, W, H, lava_button.0, lava_button.1), 2);
            assert_eq!(dm_world_tap(view, W, H, 294.0, 500.0), 1);
            assert_eq!(dm_world_tap(view, W, H, 294.0, 500.0), 0);
            let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(view, W, H, packet.as_mut_ptr()), 1);
            let after = packet.assume_init();
            let changed: Vec<_> = core::slice::from_raw_parts(after.terrain, n).iter()
                .zip(before_ids).filter_map(|(&a,b)| (a != b).then_some(a)).collect();
            assert_eq!(changed, vec![40; 5]);
            assert!(after.revision > before.revision);
            let mut bytes = [0u8; 81952];
            let len = dm_world_snapshot(view, bytes.as_mut_ptr(), bytes.len() as i32);
            assert!(len > 32);
            let restored = dm_world_create();
            assert_eq!(dm_world_restore(restored, bytes.as_ptr(), len), 1);
            let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(restored, W, H, packet.as_mut_ptr()), 1);
            let restored_packet = packet.assume_init();
            assert_eq!(core::slice::from_raw_parts(restored_packet.terrain, n),
                       core::slice::from_raw_parts(after.terrain, n));
            bytes[0] ^= 1;
            assert_eq!(dm_world_restore(restored, bytes.as_ptr(), len), 0);
            dm_world_destroy(restored);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn prepared_shallow_forest_renews_one_real_ration_on_the_saved_fourth_step() {
        use demiurge_core::{settlement::Settlement, settlement_snapshot::{self,MAX_WORLD_SNAPSHOT_BYTES},
            surface_region::{SurfaceRegion,REGION_SIDE,REGION_TILES},
            terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid};
        const W:i32=588;
        const H:i32=1174;
        let (x,y)=(80u16,79u16); // Prepared low point, not Rain's 32 units.
        let mut terrain=TerrainEdits::new(1);
        for yy in 64..96 { terrain.paint((64..96).map(|xx|(xx,yy)),Biome::Sand).unwrap(); }
        terrain.paint([(x,y)],Biome::Forest).unwrap();
        let fixture=|depth| {
            let mut lab=SurfaceRegion::new(&terrain,x,y).unwrap();
            if depth!=0 { assert_eq!(lab.inject(x,y,SurfaceInput::Water,depth).unwrap().accepted,depth); }
            let mut grid=WildlifeGrid::new(1,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
            let (ox,oy)=lab.origin();
            assert!(grid.set_forage(x-ox,y-oy,3));
            let camp=Settlement::found(&lab,x,y+1).unwrap();
            settlement_snapshot::snapshot(&terrain,&lab,&grid,&camp).unwrap()
        };
        unsafe {
            let save=|w:*mut WorldView| {
                let mut b=vec![0;MAX_WORLD_SNAPSHOT_BYTES];
                let n=dm_world_snapshot(w,b.as_mut_ptr(),b.len() as i32);
                assert!(n>0);
                b.truncate(n as usize);
                assert!(b.starts_with(b"DME3"));
                b
            };
            let open=|bytes:&[u8]| {
                let w=dm_world_create();
                assert_eq!(dm_world_restore(w,bytes.as_ptr(),bytes.len() as i32),1);
                assert_eq!(save(w),bytes);
                w
            };
            let choose=|w:*mut WorldView,tool| {
                let (px,py)=(0..H).rev().step_by(4).find_map(|py| (0..W).step_by(4).find_map(|px| {
                    let p=(px as f32,py as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(w,W,H,px,py),2);
            };
            let hit=|w:*mut WorldView| {
                let v=(&*w).viewport(W,H).unwrap();
                let px=(f32::from(x-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
                let py=(f32::from(y-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
                assert_eq!(pick_world_tile(&v,W,H,px,py),Some((x,y)));
                assert_eq!(dm_world_tap(w,W,H,px,py),3);
            };
            let read=|w:*mut WorldView| {
                let r=settlement_snapshot::restore(&save(w)).unwrap();
                let (lab,grid)=r.lab.experiment.unwrap();
                (lab,grid,r.camp.unwrap())
            };
            let mut fuel=None;
            for depth in [0,3,32] {
                let first=open(&fixture(depth));
                choose(first,terrain_toolbar::TOOL_STEP);
                for _ in 0..3 { hit(first); }
                let (before,grid,_)=read(first);
                assert_eq!((before.tick_count(),before.tile(x,y).unwrap().water),(3,depth));
                assert_eq!(grid.forage().iter().copied().sum::<u16>(),3);
                if depth!=32 {
                    choose(first,terrain_toolbar::TOOL_GRAZER);
                    hit(first);
                }
                let before_step=save(first);
                let reopened=open(&before_step);
                if depth!=32 { choose(first,terrain_toolbar::TOOL_STEP); }
                choose(reopened,terrain_toolbar::TOOL_STEP);
                hit(first);
                hit(reopened);
                let (after,wild,camp)=read(first);
                let tile=after.tile(x,y).unwrap();
                assert_eq!((after.tick_count(),tile.water),(4,depth));
                assert_eq!(tile.fuel,before.tile(x,y).unwrap().fuel);
                assert_eq!(tile.fuel,*fuel.get_or_insert(tile.fuel));
                let total=wild.forage().iter().copied().sum::<u16>();
                if depth==32 {
                    assert_eq!((total,wild.animals().len()),(3,0));
                } else {
                    let actor=wild.animals()[0];
                    let eaten=if depth==3 {4} else {3};
                    assert_eq!((total,wild.animals().len()),(0,1));
                    assert_eq!((actor.id.0,actor.energy),(1,31+3*eaten));
                    assert_eq!(wild.checkpoint().next_id,2);
                }
                assert!(camp.ledger().wood.balanced() && camp.ledger().food.balanced());
                for _ in 0..3 {
                    assert_eq!(save(first),save(reopened));
                    hit(first);
                    hit(reopened);
                }
                assert_eq!(save(first),save(reopened));
                dm_world_destroy(reopened);
                dm_world_destroy(first);
            }
        }
    }

    #[test]
    fn prowler_native_inspector_counts_open_cardinal_prey_then_updates_after_rain() {
        use demiurge_core::{lab_snapshot, surface_region::{SurfaceRegion,REGION_SIDE,REGION_TILES},
            terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid};
        use crate::camp_panel::WildlifeFoodCue;
        const W:i32=588;
        const H:i32=1174;
        let (x,y)=(80u16,79u16);
        let mut terrain=TerrainEdits::new(1);
        terrain.paint((y-3..=y+3).flat_map(|yy|(x-3..=x+3).map(move|xx|(xx,yy))),Biome::Forest).unwrap();
        let lab=SurfaceRegion::new(&terrain,x,y).unwrap();
        let (ox,oy)=lab.origin();
        let mut grid=WildlifeGrid::new(1,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let id=grid.spawn(Species::Predator,x-ox,y-oy,50,|_,_|true).unwrap();
        grid.spawn(Species::Grazer,x+1-ox,y-oy,50,|_,_|true).unwrap(); // counted
        grid.spawn(Species::Grazer,x+1-ox,y+1-oy,50,|_,_|true).unwrap(); // diagonal
        grid.spawn(Species::Predator,x-1-ox,y-oy,50,|_,_|true).unwrap(); // not prey
        let snapshot=lab_snapshot::snapshot(&terrain,&lab,&grid).unwrap();
        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,snapshot.as_ptr(),snapshot.len() as i32),1);
            let choose=|id| {
                let (px,py)=(0..H).rev().step_by(4).find_map(|py| (0..W).step_by(4).find_map(|px| {
                    let p=(px as f32,py as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(id))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(world,W,H,px,py),2);
            };
            let tap=|x,y| {
                let v=(&*world).viewport(W,H).unwrap();
                let p=((f32::from(x-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x),
                    (f32::from(y-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y));
                assert_eq!(pick_world_tile(&v,W,H,p.0,p.1),Some((x,y)));
                dm_world_tap(world,W,H,p.0,p.1)
            };
            let card=|prey| {
                let save=(&*world).snapshot_edits().unwrap();
                if (&*world).inspected_wildlife().is_none() { assert_eq!(tap(x,y),2); } // ordinary Pan
                let (selected,record)=(&*world).inspected_wildlife().unwrap();
                assert_eq!(selected,id);
                for (w,h) in [(288,220),(W,H),(2076,2152)] {
                    let mut expected=[[0.;16];crate::camp_panel::MAX_WILDLIFE_QUADS];
                    let n=crate::camp_panel::compose_wildlife(w,h,id,record,None,
                        Some(WildlifeFoodCue::AdjacentPrey(prey)),&mut expected);
                    let mut quads=[[0.;16];1024];
                    let mut flags=[0;1024];
                    let used=dm_world_toolbar(world,w,h,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) as usize;
                    assert!(n>0 && n<=used);
                    assert_eq!(&quads[used-n..used],&expected[..n]);
                    assert!(flags[used-n..used].iter().all(|&f|f==0));
                }
                assert_eq!((&*world).snapshot_edits().unwrap(),save);
            };
            card(1);
            assert_eq!((&*world).snapshot_edits().unwrap(),snapshot);
            choose(terrain_toolbar::TOOL_RAIN);
            assert_eq!(tap(x+2,y),3); // Flood east prey but leave hunter tile open.
            choose(0);
            card(0);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn native_ignite_and_step_sends_a_grazer_to_safer_forage_and_replays_after_reload() {
        use demiurge_core::{lab_snapshot, surface_region::{REGION_SIDE,SurfaceRegion},
            terrain_edits::TerrainEdits, wildlife_grid::{AnimalId,WildlifeGrid}};
        const W:i32=800;
        const H:i32=800;
        let (x,y)=(264_u16,264_u16);
        let mut terrain=TerrainEdits::new(901);
        terrain.paint((y-3..=y+3).flat_map(|yy|(x-3..=x+3).map(move|xx|(xx,yy))),Biome::Grass).unwrap();
        terrain.paint([(x+2,y),(x+3,y)],Biome::Forest).unwrap();
        let surface=SurfaceRegion::new(&terrain,x,y).unwrap();
        let (ox,oy)=surface.origin();
        let (lx,ly)=(x-ox,y-oy);
        let side=usize::from(REGION_SIDE);
        let mut food=vec![0;side*side];
        food[usize::from(ly)*side+usize::from(lx+1)]=14;
        food[usize::from(ly)*side+usize::from(lx-1)]=8;
        let mut fauna=WildlifeGrid::new(terrain.seed(),REGION_SIDE,REGION_SIDE,food).unwrap();
        let id=fauna.spawn(Species::Grazer,lx,ly,32,|_,_|true).unwrap();
        assert_eq!(id,AnimalId(1));
        let initial=lab_snapshot::snapshot(&terrain,&surface,&fauna).unwrap();

        unsafe {
            let restore=|bytes:&[u8]| {
                let view=dm_world_create();
                assert_eq!(dm_world_restore(view,bytes.as_ptr(),bytes.len() as i32),1);
                assert_eq!((&*view).snapshot_edits().as_deref(),Some(bytes));
                view
            };
            let touch=|world:*mut WorldView,x:u16,y:u16| {
                let v=(&*world).viewport(W,H).unwrap();
                let px=(f32::from(x-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
                let py=(f32::from(y-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
                assert_eq!(pick_world_tile(&v,W,H,px,py),Some((x,y)));
                dm_world_tap(world,W,H,px,py)
            };
            let choose=|world:*mut WorldView,tool| {
                let (px,py)=(0..H).rev().step_by(4).find_map(|py| (0..W).step_by(4).find_map(|px| {
                    let p=(px as f32,py as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(world,W,H,px,py),2);
            };
            let quiet=restore(&initial);
            let fire=restore(&initial);
            choose(fire,terrain_toolbar::TOOL_IGNITE);
            assert_eq!(touch(fire,x+3,y),3);
            let lit=(&*fire).snapshot_edits().unwrap();
            let replay=restore(&lit);
            for view in [quiet,fire,replay] {
                choose(view,terrain_toolbar::TOOL_STEP);
                assert_eq!(touch(view,x,y),3);
            }
            let report=|view:*const WorldView| {
                let d=lab_snapshot::restore(&(&*view).snapshot_edits().unwrap()).unwrap();
                let (lab,grid)=d.experiment.unwrap();
                let actor=grid.animals().iter().find(|a|a.id==id).unwrap();
                (lab,(ox+actor.x,oy+actor.y), actor.energy)
            };
            let (heated,safe,energy)=report(fire);
            assert!(heated.tile(x+2,y).unwrap().burning);
            assert!(!heated.tile(x+1,y).unwrap().burning); // Tempting forage is still legal.
            assert_eq!(report(quiet).1,(x+1,y));
            assert_eq!(safe,(x-1,y));
            assert_eq!(energy,report(quiet).2); // Both ate the same bounded ration.
            assert_eq!((&*replay).snapshot_edits(),(&*fire).snapshot_edits());
            let sprite=|view:*const WorldView| {
                let mut q=[[0f32;16];1]; let mut flags=[0;1];
                assert_eq!((&*view).emit_wildlife(W,H,&mut q,&mut flags),1);
                assert_eq!(flags[0],crate::fauna_quad::FAUNA_QUAD_FLAG);
                q[0]
            };
            let v=(&*fire).viewport(W,H).unwrap();
            assert!((sprite(quiet)[0]-sprite(fire)[0]-2.*v.tile_pitch).abs()<1.);
            // Observe the same actor after it moved west. Ignite another
            // live grass tile west of it while selected; the card must use
            // current terrain, not the abandoned rich tile or a guessed motive.
            choose(fire,0);
            assert_eq!(touch(fire,x-1,y),2);
            assert_eq!((&*fire).inspected_wildlife().unwrap().0,id);
            let heat_glyphs=|view:*const WorldView| {
                let before=(&*view).snapshot_edits();
                let mut quads=[[0f32;16];1024];
                let mut flags=[0;1024];
                let n=dm_world_toolbar(view,W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) as usize;
                let panel=quads[..n].iter().find(|q|q[8..12]==[0.38,0.83,0.85,1.]).unwrap();
                let pitch=(panel[2]-panel[0])/88.;
                let glyphs=quads[..n].iter().filter(|q|q[8..12]==[1.,0.67,0.48,1.]
                    && q[0]>=panel[0]+36.*pitch && q[2]<=panel[0]+72.*pitch
                    && q[1]>=panel[1]+2.*pitch && q[3]<=panel[1]+7.*pitch)
                    .copied().collect::<Vec<_>>();
                assert_eq!((&*view).snapshot_edits(),before);
                glyphs
            };
            assert!(heat_glyphs(fire).is_empty());
            choose(fire,terrain_toolbar::TOOL_IGNITE);
            assert_eq!(touch(fire,x-2,y),3);
            let near=heat_glyphs(fire);
            assert!(!near.is_empty());
            assert_eq!(touch(fire,x-1,y),3);
            let direct=heat_glyphs(fire);
            assert!(!direct.is_empty());
            assert_ne!(direct,near);
            assert_eq!((&*fire).inspected_wildlife().unwrap().1.unwrap().x,x-1);
            for view in [quiet,fire,replay] { dm_world_destroy(view); }
        }
    }

    #[test]
    fn pan_tap_native_inspection_follows_id_after_movement_and_compaction() {
        use demiurge_core::{lab_snapshot, surface_region::{REGION_SIDE,SurfaceRegion},
            terrain_edits::TerrainEdits, wildlife_grid::{AnimalId,WildlifeGrid}};
        const W:i32=800;
        const H:i32=800;
        let (x,y)=(264_u16,264_u16);
        let mut terrain=TerrainEdits::new(901);
        terrain.paint((y-3..=y+3).flat_map(|yy|(x-3..=x+3).map(move|xx|(xx,yy))),Biome::Grass).unwrap();
        let surface=SurfaceRegion::new(&terrain,x,y).unwrap();
        let origin=surface.origin();
        let (lx,ly)=(x-origin.0,y-origin.1);
        let side=usize::from(REGION_SIDE);
        let mut food=vec![0;side*side];
        food[usize::from(ly)*side+usize::from(lx+1)]=14;
        let mut fauna=WildlifeGrid::new(terrain.seed(),REGION_SIDE,REGION_SIDE,food).unwrap();
        let starves=fauna.spawn(Species::Grazer,lx-2,ly,1,|_,_|true).unwrap();
        let selected=fauna.spawn(Species::Grazer,lx,ly,32,|_,_|true).unwrap();
        let snapshot=lab_snapshot::snapshot(&terrain,&surface,&fauna).unwrap();
        assert_eq!((starves,selected),(AnimalId(1),AnimalId(2)));

        // Exercise the actual native tap and foreground functions. Reborrow
        // the Rust owner only between ABI calls, never across one.
        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,snapshot.as_ptr(),snapshot.len() as i32),1);
            let screen=|view:*const WorldView,wx:u16,wy:u16| {
                let v=(&*view).viewport(W,H).unwrap();
                ((f32::from(wx-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x),
                 (f32::from(wy-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y))
            };
            let focus=|view:*const WorldView,w:i32,h:i32| -> Option<[f32;16]> {
                let mut packet=[[0.;16];1024];
                let mut flags=[0;1024];
                let used=dm_world_toolbar(view,w,h,packet.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) as usize;
                let marker = crate::fauna_atlas::WILDLIFE_FOCUS_ATLAS_ID;
                let u = f32::from((marker%16)*28+2)/448.;
                let v = f32::from((marker/16)*28+2)/420.;
                let mut rings = packet[..used].iter().zip(&flags)
                    .filter(|(q,f)| **f==crate::fauna_quad::FAUNA_QUAD_FLAG && q[4]==u && q[5]==v);
                let first = rings.next().map(|(q,_)|*q);
                assert!(rings.next().is_none());
                first
            };
            assert!(focus(world,W,H).is_none());
            let gone=dm_world_create();
            assert_eq!(dm_world_restore(gone,snapshot.as_ptr(),snapshot.len() as i32),1);
            let (px,py)=screen(gone,x-2,y);
            assert_eq!(dm_world_tap(gone,W,H,px,py),2);
            assert_eq!((&*gone).inspected_wildlife().unwrap().1.unwrap().energy,1);
            assert!(focus(gone,W,H).is_some());
            assert_eq!((&mut *gone).step_surface(x,y),Some(()));
            assert_eq!((&*gone).inspected_wildlife(),Some((starves,None)));
            assert!(focus(gone,W,H).is_none());
            dm_world_destroy(gone);

            let expected_forage_card=|world: *const WorldView, forage| {
                let (id,current)=(&*world).inspected_wildlife().unwrap();
                let real=(&*world).snapshot_edits().unwrap();
                let mut expected=[[0.;16];crate::camp_panel::MAX_WILDLIFE_QUADS];
                let count=crate::camp_panel::compose_wildlife(W,H,id,current,None,Some(crate::camp_panel::WildlifeFoodCue::Forage(forage)),&mut expected);
                assert!(count>0);
                let mut quads=[[0.;16];1024];
                let mut flags=[0;1024];
                let used=dm_world_toolbar(world,W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) as usize;
                assert_eq!(&quads[used-count..used],&expected[..count]);
                assert_eq!((&*world).snapshot_edits().unwrap(),real);
            };
            let (px,py)=screen(world,x,y);
            assert_eq!(dm_world_tap(world,W,H,px,py),2);
            assert_eq!((&*world).inspected_wildlife().unwrap().0,selected);
            assert_eq!((&*world).inspected_wildlife().unwrap().1.unwrap().x,x);
            assert_eq!((&*world).snapshot_edits().unwrap(),snapshot);
            let ring=focus(world,W,H).unwrap();
            assert!(focus(world,288,640).is_some());
            assert!(focus(world,2076,2152).is_some());
            expected_forage_card(world,0);
            let (step_x,step_y)=(0..H).rev().step_by(4).find_map(|sy| (0..W).step_by(4).find_map(|sx|
                (terrain_toolbar::hit(W,H,sx as f32,sy as f32)==Some(Some(terrain_toolbar::TOOL_STEP)))
                    .then_some((sx as f32,sy as f32)))).unwrap();
            assert_eq!(dm_world_tap(world,W,H,step_x,step_y),2);
            assert_eq!(dm_world_tap(world,W,H,px,py),3);
            expected_forage_card(world,10);
            let (id,facts)=(&*world).inspected_wildlife().unwrap();
            let facts=facts.unwrap();
            assert_eq!(id,selected);
            assert_eq!((facts.x,facts.y,facts.energy,facts.species),(x+1,y,43,Species::Grazer));
            let moved=focus(world,W,H).unwrap();
            assert_eq!([moved[0]-ring[0],moved[1]-ring[1]],[10.,0.]);
            let real=(&*world).snapshot_edits().unwrap();
            let mut panel=[[0.;16];crate::camp_panel::MAX_WILDLIFE_QUADS];
            let n=(&*world).emit_wildlife_inspector(W,H,&mut panel);
            assert!(n>0);
            let mut packet=[[0.;16];1024];
            let mut flags=[0;1024];
            let used=dm_world_toolbar(world,W,H,packet.as_mut_ptr().cast(),flags.as_mut_ptr(),1024) as usize;
            assert_eq!(&packet[used-n..used],&panel[..n]);
            assert!(flags[used-n..used].iter().all(|&f|f==0));
            assert_eq!((&*world).snapshot_edits().unwrap(),real);
            assert_eq!(dm_world_pan(world,-780.,0.,W,H),1);
            assert!(focus(world,W,H).is_none());
            assert_eq!(dm_world_pan(world,780.,0.,W,H),1);
            assert_eq!(focus(world,W,H),Some(moved));

            assert_eq!(dm_world_tap(world,W,H,px,py),3);
            expected_forage_card(world,6);
            let (id,new_facts)=(&*world).inspected_wildlife().unwrap();
            assert_eq!(id,selected);
            assert_eq!(new_facts.unwrap().energy,54);
            let mut next=[[0.;16];crate::camp_panel::MAX_WILDLIFE_QUADS];
            let next_n=(&*world).emit_wildlife_inspector(W,H,&mut next);
            assert_ne!(&panel[..n],&next[..next_n]);
            // A bad restore leaves the current selection; a successful one
            // discards the transient ID before it can refer to another world.
            let at_tick_two=(&*world).snapshot_edits().unwrap();
            assert_eq!(dm_world_restore(world,at_tick_two.as_ptr(),10),0);
            assert_eq!((&*world).inspected_wildlife().unwrap().0,selected);
            assert_eq!(dm_world_restore(world,at_tick_two.as_ptr(),at_tick_two.len() as i32),1);
            assert_eq!((&*world).inspected_wildlife(),None);
            assert!(focus(world,W,H).is_none());
            assert_eq!((&*world).snapshot_edits().unwrap(),at_tick_two);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn native_pin_missing_does_not_rebind_on_staged_world_swap() {
        use demiurge_core::{lab_snapshot, sim_clock::BASE_TICK_NS,
            surface_region::{REGION_SIDE, SurfaceRegion}, terrain_edits::TerrainEdits,
            wildlife_grid::{AnimalId, WildlifeGrid}};
        const W: i32 = 800;
        const H: i32 = 800;
        let (x,y)=(264_u16,264_u16);
        let fixture=|seed,kind,energy| {
            let mut terrain=TerrainEdits::new(seed);
            terrain.paint((y-3..=y+3).flat_map(|yy|(x-3..=x+3).map(move|xx|(xx,yy))),Biome::Grass).unwrap();
            let region=SurfaceRegion::new(&terrain,x,y).unwrap();
            let origin=region.origin();
            let side=usize::from(REGION_SIDE);
            let mut wildlife=WildlifeGrid::new(seed,REGION_SIDE,REGION_SIDE,vec![0;side*side]).unwrap();
            assert_eq!(wildlife.spawn(kind,x-origin.0,y-origin.1,energy,|_,_|true),Ok(AnimalId(1)));
            lab_snapshot::snapshot(&terrain,&region,&wildlife).unwrap()
        };
        let source=fixture(901,Species::Grazer,1);
        let incoming=fixture(902,Species::Predator,51);
        let clock=(0..H).rev().step_by(4).find_map(|yy| (0..W).step_by(4).find_map(|xx| {
            let point=(xx as f32,yy as f32);
            (terrain_toolbar::hit(W,H,point.0,point.1)==Some(Some(terrain_toolbar::ACTION_TIME))).then_some(point)
        })).unwrap();

        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,source.as_ptr(),source.len() as i32),1);
            let save=|view| {
                let mut out=vec![0;65_536];
                let n=dm_world_snapshot(view,out.as_mut_ptr(),out.len() as i32);
                assert!(n>0); out.truncate(n as usize); out
            };
            let marker=|view:*const WorldView| {
                let v=(&*view).viewport(W,H).unwrap();
                ((f32::from(x)-f32::from(v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x),
                 (f32::from(y)-f32::from(v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y))
            };
            let foreground=|view,width,height| {
                let mut quads=vec![[0.;16];1024];
                let mut flags=vec![0;1024];
                let count=dm_world_toolbar(view,width,height,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024);
                assert!(count>0); quads.truncate(count as usize); flags.truncate(count as usize);
                (quads,flags)
            };
            let (px,py)=marker(world);
            assert_eq!(dm_world_tap(world,W,H,px,py),2);
            assert_eq!((&*world).inspected_wildlife().unwrap().0,AnimalId(1));
            assert_eq!(dm_world_pan(world,480.,-225.,W,H),1);
            assert_eq!(dm_world_zoom(world,1.5,400.,400.,W,H),1);
            assert_eq!((&*world).inspected_wildlife().unwrap().1.unwrap().species,Species::Grazer);
            assert_eq!(save(world),source);

            // The displayed subject dies from an actual native time-control
            // step after navigation, not by mutating the observer or grid.
            assert_eq!(dm_world_tap(world,W,H,clock.0,clock.1),4);
            assert_eq!(dm_world_clock_rate(world),1);
            assert_eq!(dm_world_pump(world,BASE_TICK_NS),0);
            assert_eq!(dm_world_pump(world,2*BASE_TICK_NS),1);
            assert_eq!((&*world).inspected_wildlife(),Some((AnimalId(1),None)));
            let after=save(world);
            assert_ne!(after,source);
            for (width,height) in [(288,220),(W,H),(2076,2152)] {
                let mut missing=[[0.;16];crate::camp_panel::MAX_WILDLIFE_QUADS];
                let n=crate::camp_panel::compose_wildlife(width,height,AnimalId(1),None,None,None,&mut missing);
                let (q,f)=foreground(world,width,height);
                assert!(n>0 && q.len()>=n);
                assert_eq!(&q[q.len()-n..],&missing[..n]);
                assert!(f[f.len()-n..].iter().all(|&f| f==0));
            }

            // Backup/Named Copy uses detached preparation and consumed-slot
            // installation. Rejected prep and successful prep alone are read-only.
            assert!(dm_prepare_world_restore(incoming.as_ptr(),10).is_null());
            let mut staged=dm_prepare_world_restore(incoming.as_ptr(),incoming.len() as i32);
            assert!(!staged.is_null());
            assert_eq!((&*world).inspected_wildlife(),Some((AnimalId(1),None)));
            assert_eq!(save(world),after);
            assert_eq!(dm_finish_world_restore(world,&mut staged),1);
            assert!(staged.is_null());
            assert_eq!(dm_finish_world_restore(world,&mut staged),0);
            assert_eq!(dm_world_clock_rate(world),0);
            assert_eq!(save(world),incoming);
            assert_eq!((&*world).inspected_wildlife(),None);
            let mut panel=[[0.;16];crate::camp_panel::MAX_WILDLIFE_QUADS];
            assert_eq!((&*world).emit_wildlife_inspector(W,H,&mut panel),0);
            let (px,py)=marker(world);
            assert_eq!(dm_world_tap(world,W,H,px,py),2);
            let (id,predator)=(&*world).inspected_wildlife().unwrap();
            let predator=predator.unwrap();
            assert_eq!((id,predator.species,predator.energy),(AnimalId(1),Species::Predator,51));
            assert_eq!(save(world),incoming);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn camp_banks_timber_beside_live_heat_and_resumes_after_native_quench() {
        use demiurge_core::{settlement::{Settlement, WOOD_PER_HOUSE},
            settlement_snapshot::{self, MAX_WORLD_SNAPSHOT_BYTES},
            surface_region::{SurfaceRegion, REGION_SIDE, REGION_TILES},
            terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid};
        const W:i32=588;
        const H:i32=1174;
        let (x,y)=(80u16,80u16);
        // Sand anchor and firebreak leave the site passable on every arm;
        // the eastern fuel cell is isolated from the harvestable western grove.
        let mut terrain=TerrainEdits::new(1);
        for yy in 64..96 { terrain.paint((64..96).map(|xx|(xx,yy)),Biome::Sand).unwrap(); }
        for yy in 77..84 { terrain.paint((77..80).map(|xx|(xx,yy)),Biome::Forest).unwrap(); }
        terrain.paint([(x+1,y),(x+1,y-1)],Biome::Forest).unwrap();
        let lab=SurfaceRegion::new(&terrain,x,y).unwrap();
        let grid=WildlifeGrid::new(1,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let camp=Settlement::found(&lab,x,y).unwrap();
        let seed=settlement_snapshot::snapshot(&terrain,&lab,&grid,&camp).unwrap();
        unsafe {
            let save=|w:*mut WorldView| {
                let mut b=vec![0;MAX_WORLD_SNAPSHOT_BYTES];
                let n=dm_world_snapshot(w,b.as_mut_ptr(),b.len() as i32);
                assert!(n>0); b.truncate(n as usize); b
            };
            let open=|bytes:&[u8]| {
                let w=dm_world_create();
                assert_eq!(dm_world_restore(w,bytes.as_ptr(),bytes.len() as i32),1);
                assert_eq!(save(w),bytes);
                w
            };
            let choose=|w:*mut WorldView,tool,expected| {
                let (px,py)=(0..H).rev().step_by(4).find_map(|py| (0..W).step_by(4).find_map(|px| {
                    let p=(px as f32,py as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(w,W,H,px,py),expected);
            };
            let hit=|w:*mut WorldView,x,y| {
                let v=(&*w).viewport(W,H).unwrap();
                let px=(f32::from(x-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
                let py=(f32::from(y-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
                assert_eq!(pick_world_tile(&v,W,H,px,py),Some((x,y)));
                assert_eq!(dm_world_tap(w,W,H,px,py),3);
            };
            let read=|w:*mut WorldView| {
                let r=settlement_snapshot::restore(&save(w)).unwrap();
                (r.lab.experiment.unwrap().0,r.camp.unwrap())
            };
            let setup=open(&seed);
            choose(setup,terrain_toolbar::TOOL_STEP,2);
            hit(setup,x,y); hit(setup,x,y);
            let ready=save(setup);
            let (hot,dry)=(open(&ready),open(&ready));
            choose(hot,terrain_toolbar::TOOL_IGNITE,2);
            hit(hot,x+1,y);
            for w in [hot,dry] { choose(w,terrain_toolbar::TOOL_STEP,2); hit(w,x,y); }
            let (hot_lab,before)=read(hot);
            let (_,control)=read(dry);
            assert!(!hot_lab.tile(x,y).unwrap().burning);
            assert!(hot_lab.tile(x+1,y).unwrap().burning);
            assert_eq!((before.population(),control.population()),(2,2));
            assert_eq!((before.houses(),control.houses()),(0,1));
            assert_eq!((before.ledger().wood.stored,before.ledger().wood.used),(WOOD_PER_HOUSE,0));
            assert_eq!(control.ledger().wood.used,WOOD_PER_HOUSE);
            let check_compact_label=|w:*mut WorldView, title:&[u8]| {
                let (live,camp)=read(w);
                assert_eq!(camp.condition(&live),demiurge_core::settlement::CampCondition::Safe);
                assert_eq!(camp.heat_holds_expansion(&live), title==b"HEAT HOLD");
                let ledger=camp.ledger();
                let mut expected=[[0.;16];crate::camp_panel::MAX_QUADS];
                let mut actual=expected;
                let count=crate::camp_panel::compose_supply(288,220,camp.population(),camp.houses(),
                    ledger.food.stored,ledger.wood.stored,title,Some(camp.supply_traces(&live)),
                    camp.condition(&live),camp.next_resident_food_requirement(),None,0,&mut expected);
                assert!(count>0);
                assert_eq!((&*w).emit_camp_inspector(288,220,&mut actual),count);
                assert_eq!(actual[..count],expected[..count]);
            };
            let checkpoint=save(hot);
            let replay=open(&checkpoint);
            for w in [hot,replay] {
                assert!((&mut *w).toggle_camp_inspector_at_tile(x,y));
                check_compact_label(w,b"HEAT HOLD");
                choose(w,terrain_toolbar::TOOL_QUENCH,7);
                hit(w,x+1,y);
                check_compact_label(w,b"CAMP SAFE");
                choose(w,terrain_toolbar::TOOL_STEP,2);
                hit(w,x,y);
            }
            assert_eq!(save(hot),save(replay));
            let (_,resumed)=read(hot);
            assert_eq!((resumed.houses(),resumed.ledger().wood.used),(1,WOOD_PER_HOUSE));
            assert!(resumed.ledger().wood.balanced() && resumed.ledger().food.balanced());
            // Compare tick-four birth admission from the same occupied camp.
            let populated=save(dry);
            let (birth_heat,birth_dry)=(open(&populated),open(&populated));
            choose(birth_heat,terrain_toolbar::TOOL_IGNITE,2);
            hit(birth_heat,x+1,y);
            for w in [birth_heat,birth_dry] {
                choose(w,terrain_toolbar::TOOL_STEP,2); hit(w,x,y);
            }
            let (_,paused_growth)=read(birth_heat);
            let (_,normal_growth)=read(birth_dry);
            assert_eq!((paused_growth.population(),normal_growth.population()),(2,3));
            assert!(paused_growth.ledger().food.stored >= normal_growth.ledger().food.stored);
            for w in [setup,hot,dry,replay,birth_heat,birth_dry] { dm_world_destroy(w); }
        }
    }

    #[test]
    fn camp_rain_step_and_reopen_use_the_phone_tool_and_snapshot_abi() {
        use demiurge_core::settlement_snapshot::{restore, MAX_WORLD_SNAPSHOT_BYTES};
        const W: i32 = 588;
        const H: i32 = 1174;
        assert_eq!(MAX_WORLD_SNAPSHOT_BYTES, 98_116);
        unsafe {
            let view = dm_world_create();
            let at = (W as f32 / 2.0, H as f32 / 2.0);
            let tap = |v| dm_world_tap(v, W, H, at.0, at.1);
            let choose = |v, id| {
                let (x, y) = (0..H).rev().step_by(4).find_map(|y|
                    (0..W).step_by(4).find_map(|x|
                        (terrain_toolbar::hit(W, H, x as f32, y as f32) == Some(Some(id)))
                            .then_some((x as f32, y as f32)))).unwrap();
                assert_eq!(dm_world_tap(v, W, H, x, y), 2);
            };
            let save = |v| {
                let mut bytes = vec![0; MAX_WORLD_SNAPSHOT_BYTES];
                let size = dm_world_snapshot(v, bytes.as_mut_ptr(), bytes.len() as i32);
                assert!(size > 0);
                bytes.truncate(size as usize);
                bytes
            };
            choose(view, terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(view), 3);
            choose(view, terrain_toolbar::TOOL_CAMP);
            assert_eq!(tap(view), 3);
            assert_eq!(tap(view), 2); // toggles the existing camp without a simulation edit
            choose(view, terrain_toolbar::TOOL_STEP);
            for _ in 0..3 { assert_eq!(tap(view), 3); }
            let dry = save(view);
            assert!(dry.starts_with(b"DME3"));
            // Native compact HUD: only signed glyphs occupy the badge gap.
            let badge = |v| {
                let mut quads = [0.; 16 * 1024];
                let mut flags = [0; 1024];
                let count = dm_world_toolbar(v, W, H, quads.as_mut_ptr(), flags.as_mut_ptr(), 1024);
                assert!(count > 0);
                let left = (W - 88 * 6) / 2;
                let top = 19;
                quads[..count as usize * 16].chunks_exact(16).filter(|q|
                    (q[8..12] == [0.49, 0.91, 0.73, 1.0] || q[8..12] == [1.0, 0.67, 0.48, 1.0])
                    && q[0] >= (left + 20 * 6) as f32 && q[2] <= (left + 31 * 6) as f32
                    && q[1] >= (top + 3 * 6) as f32 && q[3] <= (top + 8 * 6) as f32
                ).count()
            };
            assert_eq!(restore(&dry).unwrap().camp.unwrap().population(), 3);
            choose(view, 0); // selecting Pan cannot produce or consume a report
            assert_eq!(tap(view), 2); // inspect the existing camp after its tick
            assert_eq!(badge(view), 6); // +1: three strokes each
            let canonical = dm_world_create();
            assert_eq!(dm_world_restore(canonical, dry.as_ptr(), dry.len() as i32), 1);
            assert_eq!(tap(canonical), 2); // same camp reopened but no live report
            assert_eq!(badge(canonical), 0);
            assert_eq!(save(canonical), dry);
            dm_world_destroy(canonical);
            let dry_camp = restore(&dry).unwrap().camp.unwrap();
            assert_eq!(dry_camp.site(), (256, 256));
            assert_eq!(dry_camp.ledger().food.stored, 12);
            let mut quads = vec![0.; 16 * 1024];
            let mut flags = vec![0; 1024];
            assert!(dm_world_toolbar(view, W, H, quads.as_mut_ptr(), flags.as_mut_ptr(), 1024) > 0);
            for sprite in [crate::settlement_atlas::SettlementSprite::Camp,
                crate::settlement_atlas::SettlementSprite::TimberShelter] {
                assert!(quads.chunks_exact(16).zip(&flags)
                    .any(|(q, f)| *f == 1 && q[4..8] == crate::settlement_atlas::texturing_uv(sprite)));
            }
            choose(view, terrain_toolbar::TOOL_RAIN);
            assert_eq!(tap(view), 3);
            let rained = save(view);
            assert_eq!(restore(&rained).unwrap().camp.unwrap(), dry_camp);
            choose(view, terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(view), 3);
            let wet = save(view);
            assert_eq!(badge(view), 0); // last completed tick had no birth or loss
            let wet_camp = restore(&wet).unwrap().camp.unwrap();
            assert_eq!(wet_camp.population(), 3);
            assert_eq!(wet_camp.ledger().food.harvested, dry_camp.ledger().food.harvested);
            assert_eq!(wet_camp.ledger().food.stored, 9);
            let reopened = dm_world_create();
            assert_eq!(dm_world_restore(reopened, wet.as_ptr(), wet.len() as i32), 1);
            assert_eq!(save(reopened), wet);
            let mut invalid = wet.clone();
            let n = invalid.len();
            invalid[n - 5] ^= 1;
            assert_eq!(dm_world_restore(reopened, invalid.as_ptr(), invalid.len() as i32), 0);
            assert_eq!(save(reopened), wet);
            assert_eq!(dm_world_restore(reopened, dry.as_ptr(), dry.len() as i32), 1);
            choose(reopened, terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(reopened), 3);
            assert_eq!(restore(&save(reopened)).unwrap().camp.unwrap().ledger().food.stored, 18);
            dm_world_destroy(reopened);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn inspect_existing_camp_from_pan_without_mutating_the_save_and_show_live_hazard() {
        use demiurge_core::settlement_snapshot::MAX_WORLD_SNAPSHOT_BYTES;
        const H: i32 = 1174;
        const W: i32 = 588;
        unsafe {
            let view = dm_world_create();
            let choose = |id| {
                let (x, y) = (0..H).rev().step_by(4).find_map(|y|
                    (0..W).step_by(4).find_map(|x|
                        (terrain_toolbar::hit(W, H, x as f32, y as f32) == Some(Some(id)))
                            .then_some((x as f32, y as f32)))).unwrap();
                assert_eq!(dm_world_tap(view, W, H, x, y), 2);
            };
            let capture = || {
                let mut bytes = vec![0; MAX_WORLD_SNAPSHOT_BYTES];
                let n = dm_world_snapshot(view, bytes.as_mut_ptr(), bytes.len() as i32);
                assert!(n > 0);
                bytes.truncate(n as usize);
                bytes
            };
            let panel = |w, h| {
                let mut quads = vec![[0.; 16]; crate::camp_panel::MAX_QUADS];
                let n = (&*view).emit_camp_inspector(w, h, &mut quads);
                quads.truncate(n);
                quads
            };
            let center = || dm_world_tap(view, W, H, W as f32 * 0.5, H as f32 * 0.5);
            choose(terrain_toolbar::TOOL_CAMP);
            assert_eq!(center(), 3);
            let original = capture();
            let open = panel(W, H);
            assert!(!open.is_empty());
            assert!(!panel(2076, 2152).is_empty());
            let (x, y) = (W as f32 * 0.5, (0..H).find(|&y|
                crate::camp_panel::contains(W, H, W as f32 * 0.5, y as f32)).unwrap() as f32);
            assert_eq!(dm_world_tap(view, W, H, x, y), 2);
            assert!(panel(W, H).is_empty());
            choose(0);
            assert_eq!(center(), 2);
            assert_eq!(capture(), original);
            assert_eq!(panel(W, H), open);
            choose(terrain_toolbar::TOOL_RAIN);
            assert_eq!(center(), 3);
            // Rain is immediate and does not imply a tick or change stored food.
            let dry = demiurge_core::settlement_snapshot::restore(&original).unwrap();
            let wet = demiurge_core::settlement_snapshot::restore(&capture()).unwrap();
            assert_eq!(dry.camp, wet.camp);
            assert_ne!(panel(W, H), open);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn camp_tool_reoccupies_an_abandoned_shelter_only_after_drain_restores_real_food() {
        use demiurge_core::{
            settlement::Settlement, settlement_snapshot::{self, MAX_WORLD_SNAPSHOT_BYTES},
            surface_dynamics::Weather, surface_region::{SurfaceRegion, REGION_SIDE, REGION_TILES},
            terrain_edits::TerrainEdits,
            wildlife_grid::WildlifeGrid,
        };
        const SEED: u64 = 1;
        const X: u16 = 80;
        const Y: u16 = 80;
        const W: i32 = 588;
        const H: i32 = 1174;
        let mut terrain=TerrainEdits::new(SEED);
        terrain.paint((Y-4..=Y+4).flat_map(|y| (X-4..=X+4).map(move |x| (x,y))),Biome::Sand).unwrap();
        terrain.paint([(X+1,Y)],Biome::Forest).unwrap();
        terrain.paint([(X-2,Y)],Biome::Grass).unwrap();
        let mut lab=SurfaceRegion::new(&terrain,X,Y).unwrap();
        let mut wildlife=WildlifeGrid::new(SEED,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let mut camp=Settlement::found(&lab,X,Y).unwrap();
        // Let the east grove provision early shelter work. Real repeated
        // high water blocks only the western forage tile while residents
        // consume the finite eastern stock and eventually abandon the camp.
        for _ in 0..8 {
            lab.step(Weather {rain_per_tile:0,evaporation_per_tile:120}).unwrap();
            assert_eq!(lab.inject(X-2,Y,SurfaceInput::Water,40).unwrap().accepted,40);
            camp.step(&lab).unwrap();
            wildlife.step(|_,_| true).unwrap(); // no wildlife occupy this seeded fixture
        }
        assert_eq!(camp.population(),0);
        assert!(camp.houses()>0);
        assert_eq!(camp.ledger().food.stored,0);
        let abandoned=settlement_snapshot::snapshot(&terrain,&lab,&wildlife,&camp).unwrap();

        unsafe {
            let world=dm_world_create();
            assert_eq!(dm_world_restore(world,abandoned.as_ptr(),abandoned.len() as i32),1);
            let camp_art = |kind| {
                let uv=crate::settlement_atlas::texturing_uv(kind);
                for (w,h) in [(288,640),(588,1174),(2076,2152)] {
                    let mut q=[[0.;16];4]; let mut flags=[0;4];
                    let n=(&*world).emit_camp(w,h,&mut q,&mut flags);
                    assert_eq!(n, usize::from(camp.houses())+1);
                    assert_eq!(q[..n].iter().filter(|item|item[4..8]==uv).count(),1);
                    assert!(flags[..n].iter().all(|&f|f==1));
                }
            };
            use crate::settlement_atlas::SettlementSprite;
            camp_art(if camp.ledger().wood.stored>0 { SettlementSprite::EmptyCampWithTimber } else { SettlementSprite::EmptyCamp });
            camp_art(SettlementSprite::UnlitTimberShelter);
            let bytes=|| {
                let mut b=vec![0;MAX_WORLD_SNAPSHOT_BYTES];
                let n=dm_world_snapshot(world,b.as_mut_ptr(),b.len() as i32);
                assert!(n>0);
                b.truncate(n as usize);
                b
            };
            let choose=|tool| {
                let point=(0..H).rev().step_by(4).find_map(|y| (0..W).step_by(4).find_map(|x| {
                    let p=(x as f32,y as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(tool))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(world,W,H,point.0,point.1),2);
            };
            let tap=|x:u16,y:u16| {
                let viewport=(&*world).viewport(W,H).unwrap();
                let px=viewport.origin_x+(f32::from(x-viewport.offset_x)+0.5)*viewport.tile_pitch;
                let py=viewport.origin_y+(f32::from(y-viewport.offset_y)+0.5)*viewport.tile_pitch;
                assert_eq!(pick_world_tile(&viewport,W,H,px,py),Some((x,y)));
                dm_world_tap(world,W,H,px,py)
            };
            let meal_label = |color: [f32;4]| {
                let mut quads = [[0.;16];crate::camp_panel::MAX_QUADS];
                let n = (&*world).emit_camp_inspector(W,H,&mut quads);
                assert!(n > 0);
                let left = (W - 88 * 6) / 2;
                quads[..n].iter().filter(|q| q[8..12] == color
                    && q[0] >= (left + 44*6) as f32 && q[2] <= (left + 84*6) as f32
                    && q[1] >= (19+42*6) as f32 && q[3] <= (19+47*6) as f32).count()
            };
            assert_eq!(tap(X,Y),2); // Pan remains inspection-only.
            assert_eq!(camp.founder_meals(&lab), Some(demiurge_core::settlement::FounderMeals {missing:2,water_cut:true}));
            assert!(meal_label([1.0,0.67,0.48,1.0]) > 0);
            assert_eq!(bytes(),abandoned);
            choose(terrain_toolbar::TOOL_CAMP);
            assert_eq!(tap(X,Y),-5); // Still no food.
            assert_eq!(bytes(),abandoned);
            choose(terrain_toolbar::TOOL_DRAIN);
            assert_eq!(tap(X-2,Y),3);
            let drained=bytes();
            let rechecked = settlement_snapshot::restore(&drained).unwrap();
            assert_eq!(rechecked.camp.unwrap(),camp);
            assert_eq!(camp.founder_meals(&rechecked.lab.experiment.unwrap().0), Some(demiurge_core::settlement::FounderMeals {missing:0,water_cut:false}));
            assert!(meal_label([0.49,0.91,0.73,1.0]) > 0);
            assert_eq!(bytes(),drained);
            choose(terrain_toolbar::TOOL_CAMP);
            assert_eq!(tap(X+1,Y),-5);
            assert_eq!(bytes(),drained);
            assert_eq!(tap(X,Y),3);
            let renewed=bytes();
            camp_art(if camp.ledger().wood.stored>0 { SettlementSprite::CampWithTimber } else { SettlementSprite::Camp });
            camp_art(SettlementSprite::TimberShelter);
            let restored=settlement_snapshot::restore(&renewed).unwrap();
            let recovered=restored.camp.unwrap();
            let recovered_lab=restored.lab.experiment.unwrap().0;
            assert_eq!((recovered.population(),recovered.houses()),(2,camp.houses()));
            assert_eq!(recovered_lab.tick_count(),lab.tick_count());
            assert_eq!(recovered.ledger().wood,camp.ledger().wood);
            let before=camp.ledger().food;
            let after=recovered.ledger().food;
            assert!(after.balanced());
            assert_eq!((after.initial,after.harvested,after.used,after.remaining),
                (before.initial,before.harvested+2,before.used+2,before.remaining-2));
            assert_eq!(tap(X,Y),2); // Occupied camps still only inspect.
            assert_eq!(bytes(),renewed);
            assert_eq!(dm_world_restore(world,renewed.as_ptr(),renewed.len() as i32),1);
            assert_eq!(bytes(),renewed);
            assert_eq!(tap(X,Y),2); // inspect the reloaded camp before depletion
            choose(terrain_toolbar::TOOL_STEP);
            let mut saw_loss = false;
            let mut before = recovered.population();
            for _ in 0..16 {
                assert_eq!(tap(X,Y),3);
                let snapshot = bytes();
                let after = settlement_snapshot::restore(&snapshot).unwrap().camp.unwrap().population();
                if after < before && !saw_loss {
                    let left = (W - 88 * 6) / 2;
                    let top = 19;
                    let amber_badge = |host| {
                        let mut quads = [0.; 16 * 1024];
                        let mut flags = [0; 1024];
                        let count = dm_world_toolbar(host,W,H,quads.as_mut_ptr(),flags.as_mut_ptr(),1024);
                        assert!(count > 0);
                        quads[..count as usize * 16].chunks_exact(16).filter(|q|
                            q[8..12] == [1.0, 0.67, 0.48, 1.0]
                            && q[0] >= (left + 20 * 6) as f32 && q[2] <= (left + 31 * 6) as f32
                            && q[1] >= (top + 3 * 6) as f32 && q[3] <= (top + 8 * 6) as f32
                        ).count()
                    };
                    assert!(amber_badge(world) > 0, "actual starvation emits an amber loss badge");
                    assert_eq!(bytes(), snapshot);
                    let reopened = dm_world_create();
                    assert_eq!(dm_world_restore(reopened,snapshot.as_ptr(),snapshot.len() as i32),1);
                    let v = (&*reopened).viewport(W,H).unwrap();
                    let px = v.origin_x + (f32::from(X-v.offset_x)+0.5)*v.tile_pitch;
                    let py = v.origin_y + (f32::from(Y-v.offset_y)+0.5)*v.tile_pitch;
                    assert_eq!(dm_world_tap(reopened,W,H,px,py),2);
                    assert_eq!(amber_badge(reopened),0);
                    let mut reopened_bytes = vec![0;MAX_WORLD_SNAPSHOT_BYTES];
                    let n = dm_world_snapshot(reopened,reopened_bytes.as_mut_ptr(),reopened_bytes.len() as i32);
                    assert_eq!(n as usize,snapshot.len());
                    assert_eq!(&reopened_bytes[..n as usize],snapshot.as_slice());
                    dm_world_destroy(reopened);
                    saw_loss = true;
                }
                before = after;
            }
            assert!(saw_loss);
            let spent=bytes();
            let exhausted=settlement_snapshot::restore(&spent).unwrap().camp.unwrap();
            assert_eq!((exhausted.population(),exhausted.ledger().food.remaining),(0,0));
            choose(terrain_toolbar::TOOL_CAMP);
            assert_eq!(tap(X,Y),-5);
            assert_eq!(bytes(),spent); // No renewal from already used stocks.
            dm_world_destroy(world);
        }
    }

    #[test]
    fn backup_button_requests_platform_picker_without_mutating_world() {
        use demiurge_core::settlement_snapshot::MAX_WORLD_SNAPSHOT_BYTES;
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let view = dm_world_create();
            let mut before = vec![0; MAX_WORLD_SNAPSHOT_BYTES];
            let mut after = before.clone();
            let len = dm_world_snapshot(view, before.as_mut_ptr(), before.len() as i32);
            let (x, y) = (0..W).step_by(4).find_map(|x|
                (0..H).rev().step_by(4).find_map(|y|
                    (terrain_toolbar::hit(W, H, x as f32, y as f32)
                        == Some(Some(terrain_toolbar::ACTION_BACKUP)))
                        .then_some((x as f32, y as f32)))).unwrap();
            assert_eq!(dm_world_tap(view, W, H, x, y), 5);
            assert_eq!((&*view).selected_tool(), 0);
            assert_eq!(dm_world_snapshot(view, after.as_mut_ptr(), after.len() as i32), len);
            assert_eq!(before, after);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn drain_native_phone_taps_refresh_water_tiles_and_restore_camp_work() {
        use demiurge_core::{settlement::{CampCondition, CampSupply}, settlement_snapshot::restore};
        const W: i32 = 588;
        const H: i32 = 1174;
        let center = (W as f32 / 2., H as f32 / 2.);
        unsafe {
            let world = dm_world_create();
            let tap = |world, (x,y)| dm_world_tap(world,W,H,x,y);
            let choose = |world, id| {
                let point = (0..H).rev().step_by(4).find_map(|y|
                    (0..W).step_by(4).find_map(|x| {
                        let p=(x as f32,y as f32);
                        (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(id))).then_some(p)
                    })).unwrap();
                assert_eq!(tap(world,point),2);
            };
            let save = |world: *mut WorldView| (&*world).snapshot_edits().unwrap();
            let packet = |world| {
                let mut p = MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(world,W,H,p.as_mut_ptr()),1);
                let p = p.assume_init();
                (p.revision, core::slice::from_raw_parts(p.terrain, (p.cols*p.rows) as usize).to_vec())
            };
            choose(world,terrain_toolbar::TOOL_DRAIN);
            let no_lab = save(world);
            assert_eq!(tap(world,center),-4);
            assert_eq!(save(world),no_lab);
            choose(world,terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(world,center),3);
            choose(world,terrain_toolbar::TOOL_CAMP);
            assert_eq!(tap(world,center),3);
            choose(world,terrain_toolbar::TOOL_STEP);
            for _ in 0..3 { assert_eq!(tap(world,center),3); }
            let before = save(world);
            let dry = restore(&before).unwrap();
            let dry_lab = dry.lab.experiment.as_ref().unwrap().0.clone();
            let dry_camp = dry.camp.unwrap();
            assert_eq!(dry_camp.condition(&dry_lab),CampCondition::Safe);
            let dry_supply = dry_camp.supply_traces(&dry_lab);
            assert!(matches!(dry_supply.food, CampSupply::Open(_))
                || matches!(dry_supply.wood, CampSupply::Open(_)));
            let (_,dry_ids) = packet(world);

            choose(world,terrain_toolbar::TOOL_RAIN);
            assert_eq!(tap(world,center),3);
            let wet = restore(&save(world)).unwrap();
            let wet_lab = wet.lab.experiment.unwrap().0;
            let wet_camp = wet.camp.unwrap();
            assert_eq!(wet_camp.condition(&wet_lab),CampCondition::Flooded);
            let wet_supply = wet_camp.supply_traces(&wet_lab);
            assert_eq!(wet_supply.food,CampSupply::SiteUnsafe);
            assert_eq!(wet_supply.wood,CampSupply::SiteUnsafe);
            let (wet_revision,wet_ids) = packet(world);
            let material = |id| if crate::shoreline_atlas::is_shore(id) { crate::shoreline_atlas::SAND_ID }
                else if crate::shoreline_atlas::is_shallow_display(id) { crate::shoreline_atlas::SHALLOW_ID }
                else { id };
            // Rain still changes exactly three underlying material IDs. The
            // adjacent sand may now acquire a wet presentation alias too.
            assert_eq!(wet_ids.iter().zip(&dry_ids).filter(|(a,b)| material(**a)!=material(**b)).count(),3);
            assert!(wet_ids.iter().zip(&dry_ids).any(|(&a,&b)| a!=b && material(a)==material(b)));

            choose(world,terrain_toolbar::TOOL_DRAIN);
            let vp = (&*world).viewport(W,H).unwrap();
            let world_coord = pick_world_tile(&vp,W,H,center.0,center.1).unwrap();
            assert_eq!(world_coord,dry_camp.site());
            let p = (center.0-vp.tile_pitch,center.1);
            let outside = pick_world_tile(&vp,W,H,p.0,p.1).unwrap();
            assert!(!wet_lab.contains(outside.0,outside.1));
            let wet_bytes=save(world);
            assert_eq!(tap(world,p),-4);
            assert_eq!(save(world),wet_bytes);
            assert_eq!(packet(world),(wet_revision,wet_ids));
            assert_eq!(tap(world,center),3);
            let (drained_revision,drained_ids) = packet(world);
            assert!(drained_revision>wet_revision);
            assert_eq!(drained_ids,dry_ids);
            assert_eq!(save(world),before, "Drain exactly reversed the paused rain");
            assert_eq!(tap(world,center),-6);
            assert_eq!(packet(world).0,drained_revision);
            let restored = restore(&save(world)).unwrap();
            let drained_lab = restored.lab.experiment.unwrap().0;
            assert_eq!(restored.camp.clone().unwrap(),dry_camp);
            let drained_camp = restored.camp.unwrap();
            assert_eq!(drained_camp.condition(&drained_lab),CampCondition::Safe);
            assert_eq!(drained_camp.supply_traces(&drained_lab),dry_supply);
            assert_eq!(drained_lab.tick_count(),wet_lab.tick_count());

            let reopened=dm_world_create();
            assert_eq!(dm_world_restore(reopened,before.as_ptr(),before.len() as i32),1);
            assert_eq!(save(reopened),before);
            choose(reopened,terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(reopened,center),3);
            let camp=restore(&save(reopened)).unwrap().camp.unwrap();
            assert!(camp.ledger().food.harvested>dry_camp.ledger().food.harvested);
            dm_world_destroy(reopened);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn weather_buttons_update_native_tiles_and_checkpoint_without_advancing_time() {
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let view = dm_world_create();
            let choose = |id| {
                let button = (0..H).rev().step_by(4).find_map(|y|
                    (0..W).step_by(4).find_map(|x|
                        (terrain_toolbar::hit(W, H, x as f32, y as f32) == Some(Some(id)))
                            .then_some((x as f32, y as f32))
                    )
                ).expect("weather tool touch target");
                assert_eq!(dm_world_tap(view, W, H, button.0, button.1), 2);
            };
            let center = (W as f32 / 2.0, H as f32 / 2.0);
            let tap = |(x, y)| dm_world_tap(view, W, H, x, y);
            let bytes = || (&*view).snapshot_edits().unwrap();
            let decode = || demiurge_core::lab_snapshot::restore(&bytes())
                .unwrap().experiment.unwrap().0;
            choose(terrain_toolbar::TOOL_IGNITE);
            let original = bytes();
            assert_eq!(tap(center), -4);
            assert_eq!(bytes(), original);
            choose(terrain_toolbar::TOOL_STEP);
            assert_eq!(tap(center), 3);
            let before_rain = decode();
            let origin = before_rain.origin();
            let v = (&*view).viewport(W, H).unwrap();
            let to_pixel = |x, y|
                (v.origin_x + (f32::from(x - v.offset_x) + 0.5) * v.tile_pitch,
                 v.origin_y + (f32::from(y - v.offset_y) + 0.5) * v.tile_pitch);
            let find_dry = |skip: Option<(u16, u16)>| {
                (origin.1.max(v.offset_y)..(origin.1+32).min(v.offset_y+v.rows)).find_map(|y|
                    (origin.0.max(v.offset_x)..(origin.0+32).min(v.offset_x+v.cols)).find_map(|x| {
                        let tile = before_rain.tile(x,y).unwrap();
                        let xy = to_pixel(x,y);
                        let separate = skip.is_none_or(|(a,b)| a.abs_diff(x)+b.abs_diff(y)>2);
                        (tile.water==0 && tile.lava==0 && tile.fuel>0 && !tile.burning
                            && separate && terrain_toolbar::hit(W,H,xy.0,xy.1).is_none())
                            .then_some((x,y))
                    })
                ).expect("visible dry fuel in lab")
            };
            let (rain_x,rain_y) = find_dry(None);
            let (fire_x,fire_y) = find_dry(Some((rain_x,rain_y)));
            let emit = || {
                let mut quads = [[0_f32;16];1024];
                let mut flags = [0_i32;1024];
                let count = dm_world_toolbar(view, W,H,quads.as_mut_ptr().cast(),flags.as_mut_ptr(),1024);
                assert!(count > 0);
                quads.into_iter().zip(flags).take(count as usize)
                    .filter_map(|(q,f)| (f == 1<<12).then_some(q)).collect::<Vec<_>>()
            };
            assert!(emit().is_empty(), "activation alone must not emit rain glints");
            choose(terrain_toolbar::TOOL_RAIN);
            assert_eq!(tap(to_pixel(rain_x,rain_y)), 3);
            assert_eq!(decode().tile(rain_x,rain_y).unwrap().water, 32);
            let checkpoint = bytes();
            let glints = emit();
            assert!((1..=6).contains(&glints.len()));
            for q in &glints {
                let (x,y) = pick_world_tile(&v,W,H,(q[0]+q[2])*0.5,(q[1]+q[3])*0.5).unwrap();
                assert!(decode().tile(x,y).unwrap().water.saturating_sub(
                    before_rain.baseline_tile(x,y).unwrap().water) >= 12);
            }
            assert_eq!(emit(),glints,"render-only glints must be deterministic");
            assert_eq!(bytes(),checkpoint,"foreground emission must not mutate the checkpoint");
            choose(terrain_toolbar::TOOL_IGNITE);
            assert_eq!(tap(to_pixel(rain_x,rain_y)), -9);
            assert_eq!(tap(to_pixel(fire_x,fire_y)), 3);
            assert_eq!(tap(to_pixel(fire_x,fire_y)), -9);
            let after = decode();
            assert_eq!(after.tick_count(), before_rain.tick_count());
            assert!(after.tile(fire_x,fire_y).unwrap().burning);
            let mut packet = MaybeUninit::<DmWorldPacket>::uninit();
            assert_eq!(dm_world_frame(view,W,H,packet.as_mut_ptr()), 1);
            let packet = packet.assume_init();
            let terrain = core::slice::from_raw_parts(packet.terrain,
                (packet.cols * packet.rows) as usize);
            let tile_id = |x,y| terrain[usize::from(y-v.offset_y)*usize::from(v.cols)
                + usize::from(x-v.offset_x)];
            assert!(crate::surface_overlay::FIRE_DISPLAY_IDS.contains(&tile_id(fire_x,fire_y)));
            assert_eq!(tile_id(rain_x,rain_y), crate::climate_view::atlas_id(Biome::Shallows));
            let saved = bytes();
            let reopened = dm_world_create();
            assert_eq!(dm_world_restore(reopened,saved.as_ptr(),saved.len() as i32), 1);
            assert_eq!((&*reopened).snapshot_edits().as_deref(), Some(saved.as_slice()));
            dm_world_destroy(reopened);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn wildlife_button_and_world_tap_produce_a_real_atlas_overlay_and_checkpoint() {
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let view = dm_world_create();
            let mut snapshot = [0u8; demiurge_core::lab_snapshot::MAX_LAB_SNAPSHOT_BYTES];
            let len = dm_world_snapshot(view, snapshot.as_mut_ptr(), snapshot.len() as i32);
            let before = snapshot[..len as usize].to_vec();
            let find_button = |tool| (0..H).rev().step_by(4).find_map(|y|
                (0..W).step_by(4).find_map(|x| {
                    let (x, y) = (x as f32, y as f32);
                    (terrain_toolbar::hit(W, H, x, y) == Some(Some(tool))).then_some((x, y))
                })
            ).expect("tool touch target");
            let button = find_button(terrain_toolbar::TOOL_GRAZER);
            assert_eq!(dm_world_tap(view, W, H, button.0, button.1), 2);
            let tile = (80..900).step_by(12).find_map(|y|
                (40..540).step_by(12).find_map(|x| {
                    let xy = (x as f32, y as f32);
                    (dm_world_tap(view, W, H, xy.0, xy.1) == 3).then_some(xy)
                })
            ).expect("visible passable spawn");
            assert_eq!(dm_world_tap(view, W, H, tile.0, tile.1), -2);
            let mut quads = vec![0.0; 1024 * 16];
            let mut flags = vec![0; 1024];
            let used = dm_world_toolbar(view, W, H, quads.as_mut_ptr(), flags.as_mut_ptr(), 1024);
            assert!(used > 1);
            assert_eq!(flags[..used as usize].iter().filter(|&&f| f == crate::fauna_quad::FAUNA_QUAD_FLAG).count(), 1);
            let lava = find_button(3);
            assert_eq!(dm_world_tap(view, W, H, lava.0, lava.1), 2);
            assert_eq!(dm_world_tap(view, W, H, tile.0, tile.1), 3);
            let time = find_button(terrain_toolbar::ACTION_TIME);
            assert_eq!(dm_world_tap(view, W, H, time.0, time.1), 4);
            assert_eq!(dm_world_clock_rate(view), 1);
            let new_len = dm_world_snapshot(view, snapshot.as_mut_ptr(), snapshot.len() as i32);
            assert!(new_len > len);
            assert!(before.starts_with(b"DME1"));
            assert!(snapshot.starts_with(b"DME2"));
            let decoded = demiurge_core::lab_snapshot::restore(&snapshot[..new_len as usize]).unwrap();
            let (surface, wildlife) = decoded.experiment.unwrap();
            assert!(surface.tiles().iter().any(|t| t.lava >= 64));
            assert_eq!(wildlife.animals().len(), 1); // Newly hazardous tile is valid before a step.
            let reopened = dm_world_create();
            assert_eq!(dm_world_restore(reopened, snapshot.as_ptr(), new_len), 1);
            assert_eq!(dm_world_clock_rate(reopened), 0);
            assert_eq!(dm_world_pump(reopened, 100_000_000_000), 0);
            assert_eq!((&*view).snapshot_edits(), (&*reopened).snapshot_edits());
            let mut short = [77u8; 32];
            assert_eq!(dm_world_snapshot(reopened, short.as_mut_ptr(), short.len() as i32), 0);
            assert_eq!(short, [77; 32]);

            let step = find_button(terrain_toolbar::TOOL_STEP);
            let restored_viewport = (&*reopened).viewport(W, H).unwrap();
            let expected_center = (surface.origin().0 + 16, surface.origin().1 + 16);
            assert_eq!(pick_world_tile(&restored_viewport, W, H, W as f32 / 2.0, H as f32 / 2.0),
                Some(expected_center));
            assert_eq!(restored_viewport.tile_pitch, H as f32 / 80.0);
            assert_eq!((&*reopened).emit_wildlife(W, H, &mut [[0.; 16]; 1], &mut [0; 1]), 1);
            for (w, tap) in [(view, tile), (reopened, (W as f32 / 2.0, H as f32 / 2.0))] {
                assert_eq!(dm_world_tap(w, W, H, step.0, step.1), 2);
                for _ in 0..8 {
                    assert_eq!(dm_world_tap(w, W, H, tap.0, tap.1), 3);
                }
            }
            let replay = (&*reopened).snapshot_edits();
            assert_eq!((&*view).snapshot_edits(), replay);
            assert_ne!(replay.as_deref(), Some(&snapshot[..new_len as usize]));
            snapshot[15] ^= 1;
            assert_eq!(dm_world_restore(reopened, snapshot.as_ptr(), new_len), 0);
            assert_eq!((&*reopened).snapshot_edits(), replay);
            assert_eq!((&*reopened).viewport(W, H), Some(restored_viewport));
            assert_eq!(dm_world_restore(reopened, before.as_ptr(), len), 1);
            assert_eq!((&*reopened).snapshot_edits(), Some(before));
            assert!((&*reopened).region_origin().is_none());
            assert_eq!((&*reopened).viewport(W, H), Some(restored_viewport));
            dm_world_destroy(reopened);
            dm_world_destroy(view);
        }
    }

    #[test]
    fn time_button_requires_lab_and_advances_and_preserves_manual_step() {
        use demiurge_core::sim_clock::BASE_TICK_NS as T;
        const W: i32 = 588;
        const H: i32 = 1174;
        let find_button = |id| {
            (0..H).rev().step_by(4).find_map(|y| {
                (0..W).step_by(4).find_map(|x| {
                    let p = (x as f32, y as f32);
                    (terrain_toolbar::hit(W, H, p.0, p.1) == Some(Some(id))).then_some(p)
                })
            }).expect("visible toolbar button")
        };
        unsafe {
            let view = dm_world_create();
            let button = find_button(terrain_toolbar::ACTION_TIME);
            let time = |view| dm_world_tap(view, W, H, button.0, button.1);
            assert_eq!(time(view), -3);
            assert_eq!(dm_world_pump(view, T), 0);
            let step = find_button(terrain_toolbar::TOOL_STEP);
            assert_eq!(dm_world_tap(view, W, H, step.0, step.1), 2);
            assert_eq!(dm_world_tap(view, W, H, 294., 500.), 3);
            assert_eq!(dm_world_pump(view, 8*T), 0);
            assert_eq!(time(view), 4);
            assert_eq!(dm_world_clock_rate(view), 1);
            let frame_revision = |view| {
                let mut out = MaybeUninit::<DmWorldPacket>::uninit();
                assert_eq!(dm_world_frame(view, W, H, out.as_mut_ptr()), 1);
                out.assume_init().revision
            };
            let snapshot = (&*view).snapshot_edits();
            let before = frame_revision(view);
            assert_eq!(dm_world_pump(view, 9*T), 0);
            assert_eq!(dm_world_pump(view, 10*T-1), 0);
            assert_eq!(dm_world_pump(view, 10*T), 1);
            assert!(frame_revision(view) > before);
            dm_world_pause_clock(view);
            assert_eq!(dm_world_clock_rate(view), 1);
            assert_eq!(dm_world_pump(view, 1000*T), 0);
            assert_eq!(dm_world_pump(view, 1001*T), 1);
            for target in [2, 5, 10, 0] {
                assert_eq!(time(view), 4);
                assert_eq!(dm_world_clock_rate(view), target);
                assert_eq!(dm_world_pump(view, 1001*T), 0);
                assert_eq!(dm_world_pump(view, 1002*T), target.min(8));
            }
            assert_eq!((&*view).selected_tool(), terrain_toolbar::TOOL_STEP);
            assert_eq!(dm_world_tap(view, W, H, 294., 500.), 3);
            assert_ne!((&*view).snapshot_edits(), snapshot);
            dm_world_destroy(view);
        }
    }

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
            assert!(ids.iter().all(|id| (32..=40).contains(id)
                || crate::terrain_atlas::FOREST_VARIANT_IDS.contains(id)
                || crate::terrain_atlas::MEADOW_DISPLAY_IDS.contains(id)
                || crate::terrain_atlas::FOREST_SAPLING_IDS.contains(id) || crate::shoreline_atlas::is_shore(*id)
                || crate::shoreline_atlas::is_shallow_display(*id)));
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

    #[test]
    fn pantheon_multi_settlement_upgrade_is_transactional_and_dme4_round_trips() {
        use demiurge_core::civilization_snapshot::{self, MAX_WORLD_V4_BYTES};
        const W: i32 = 588;
        const H: i32 = 1174;
        unsafe {
            let choose = |w: *mut WorldView, tool: u8| {
                let (px, py) = (0..H).rev().step_by(4).find_map(|y| {
                    (0..W).step_by(4).find_map(|x| {
                        let p = (x as f32, y as f32);
                        (terrain_toolbar::hit(W, H, p.0, p.1) == Some(Some(tool))).then_some(p)
                    })
                }).unwrap();
                assert_eq!(dm_world_tap(w, W, H, px, py), 2);
            };
            let snap = |w: *const WorldView| {
                let mut buf = vec![0u8; MAX_WORLD_V4_BYTES];
                let n = dm_world_snapshot(w, buf.as_mut_ptr(), buf.len() as i32);
                assert!(n > 0);
                buf.truncate(n as usize);
                buf
            };
            let world = dm_world_create();
            choose(world, terrain_toolbar::TOOL_CAMP);
            assert_eq!(dm_world_tap(world, W, H, W as f32 * 0.5, H as f32 * 0.5), 3);
            let legacy = snap(world);
            assert!(legacy.starts_with(b"DME3"));

            // Nearby 2nd settlement (< 5 tiles) fails atomically and keeps DME3 intact.
            let v = (&*world).viewport(W, H).unwrap();
            let near_x = W as f32 * 0.5 + 2.0 * v.tile_pitch;
            assert_eq!(dm_world_tap(world, W, H, near_x, H as f32 * 0.5), -5);
            assert_eq!(snap(world), legacy);

            // An ordinary CAMP tap must migrate and found the second settlement.
            let far_x = W as f32 * 0.5 + 6.0 * v.tile_pitch;
            assert_eq!(dm_world_tap(world, W, H, far_x, H as f32 * 0.5), 3);
            let two = snap(world);
            assert!(two.starts_with(b"DME4"));
            let before = civilization_snapshot::restore_any(&two).unwrap().civilization.unwrap();
            assert_eq!(before.polis.len(), 2);
            assert!((&*world).observatory_settlement().is_some());
            assert_eq!((&*world).observatory_tab(), crate::observatory_panel::ObservatoryTab::Overview);
            assert!((&*world).observatory_citizen().is_none());

            // Content actually emitted to DMR2 must stay clear of the
            // toolbar in either posture, and the visible economy tab
            // must hit through the public native tap path.
            for (w, h) in [(288, 220), (320, 240), (2076, 2152), (2152, 2076)] {
                use crate::observatory_panel::{
                    ObservatoryHit, ObservatoryTab, hit_settlement_observatory,
                };
                let mut expected = vec![[0.0; 16]; crate::observatory_panel::MAX_OBSERVATORY_QUADS];
                let card_len = (&*world).emit_observatory(w, h, &mut expected);
                assert!(card_len > 0);
                let toolbar_top = terrain_toolbar::panel_top_y(w, h).unwrap() as f32;
                assert!(expected[..card_len].iter().all(|q| q[3] <= toolbar_top - 4.0));
                let mut quads = vec![[0.0f32; 16]; 2048];
                let mut flags = vec![0; 2048];
                let n = dm_world_scene_v2(world, w, h, quads.as_mut_ptr().cast(),
                    flags.as_mut_ptr(), 2048, core::ptr::null_mut()) as usize;
                assert!(n >= card_len);
                assert!(quads[n - card_len..n] == expected[..card_len], "full Observatory at {w}x{h}, {card_len} quads");
                assert!(flags[n - card_len..n].iter().all(|flag|
                    *flag == crate::titanheart_budget::QUAD_FLAG_CRITICAL));

                for tab in [ObservatoryTab::Econ, ObservatoryTab::Politics, ObservatoryTab::History, ObservatoryTab::Overview] {
                    let (x, y) = (8..toolbar_top as i32).find_map(|y| {
                        (0..w).find_map(|x| {
                            let p = (x as f32 + 0.5, y as f32 + 0.5);
                            (hit_settlement_observatory(w, h, p.0, p.1, true)
                                == Some(ObservatoryHit::SwitchTab(tab))).then_some(p)
                        })
                    }).expect("visible tab");
                    assert_eq!(terrain_toolbar::hit(w, h, x, y), None);
                    let _ = dm_world_tap(world, w, h, x, y);
                    assert_eq!((&*world).observatory_tab(), tab);
                    assert_eq!(snap(world), two);
                }
            }

            let step_arm = dm_world_create();
            assert_eq!(dm_world_restore(step_arm, two.as_ptr(), two.len() as i32), 1);
            for w in [world, step_arm] {
                choose(w, terrain_toolbar::TOOL_STEP);
                assert_eq!(dm_world_tap(w, W, H, W as f32 * 0.5, H as f32 * 0.5), 3);
            }
            let stepped = snap(world);
            assert_eq!(stepped, snap(step_arm));
            let after = civilization_snapshot::restore_any(&stepped).unwrap().civilization.unwrap();
            assert_eq!(after.polis.len(), 2);
            assert_eq!(after.tick, before.tick + 1);
            dm_world_destroy(step_arm);

            let reopened = dm_world_create();
            let cur = snap(world);
            assert_eq!(dm_world_restore(reopened, cur.as_ptr(), cur.len() as i32), 1);
            assert_eq!(snap(reopened), cur);
            dm_world_destroy(reopened);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn pantheon_urgent_resident_walks_for_a_real_meal_without_reviving_casualties() {
        use demiurge_core::{civilization::{CivilizationState, hominis::ActionGoal,
            surface_access::SingleRegionSurface},
            civilization_snapshot::{self,MAX_WORLD_V4_BYTES}, surface_region::{SurfaceRegion,REGION_SIDE,REGION_TILES},
            terrain_edits::TerrainEdits,wildlife_grid::WildlifeGrid};
        const W:i32=588;
        const H:i32=1174;
        let (x,y)=(80u16,80u16);
        let mut terrain=TerrainEdits::new(42);
        for yy in 64..96 { terrain.paint((64..96).map(|xx|(xx,yy)),Biome::Grass).unwrap(); }
        let lab=SurfaceRegion::new(&terrain,x,y).unwrap();
        let wild=WildlifeGrid::new(42,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let mut civ=CivilizationState::new(42);
        let sid=civ.found_settlement(&SingleRegionSurface::new(42,&lab),x,y,3).unwrap();
        assert!(civ.polis.get(sid).unwrap().inventory.food > 0);
        let walker=civ.inhabitants[0].id;
        let casualty=civ.inhabitants[1].id;
        let first=&mut civ.inhabitants[0];
        first.x=x+4; first.y=y; first.hunger=80;
        let second=&mut civ.inhabitants[1];
        second.health=1; second.hunger=95;
        let initial=civilization_snapshot::snapshot(&terrain,&lab,&wild,&civ).unwrap();
        unsafe {
            let snap=|w:*mut WorldView| {
                let mut bytes=vec![0;MAX_WORLD_V4_BYTES];
                let n=dm_world_snapshot(w,bytes.as_mut_ptr(),bytes.len() as i32);
                assert!(n>0); bytes.truncate(n as usize); bytes
            };
            let open=|bytes:&[u8]| {
                let w=dm_world_create();
                assert_eq!(dm_world_restore(w,bytes.as_ptr(),bytes.len() as i32),1);
                assert_eq!(snap(w),bytes);
                w
            };
            let choose_step=|w| {
                let p=(0..H).rev().step_by(4).find_map(|py|(0..W).step_by(4).find_map(|px| {
                    let p=(px as f32,py as f32);
                    (terrain_toolbar::hit(W,H,p.0,p.1)==Some(Some(terrain_toolbar::TOOL_STEP))).then_some(p)
                })).unwrap();
                assert_eq!(dm_world_tap(w,W,H,p.0,p.1),2);
            };
            let step=|w:*mut WorldView| {
                let v=(&*w).viewport(W,H).unwrap();
                let px=(f32::from(x-v.offset_x)+0.5).mul_add(v.tile_pitch,v.origin_x);
                let py=(f32::from(y-v.offset_y)+0.5).mul_add(v.tile_pitch,v.origin_y);
                assert_eq!(dm_world_tap(w,W,H,px,py),3);
            };
            let w=open(&initial);
            choose_step(w); step(w);
            let after_walk=snap(w);
            let walked=civilization_snapshot::restore_any(&after_walk).unwrap().civilization.unwrap();
            let arrived=walked.inhabitants.iter().find(|c|c.id==walker).unwrap();
            assert_eq!((arrived.x,arrived.y,arrived.goal),(x+3,y,ActionGoal::Eat));
            assert!(!walked.inhabitants.iter().any(|c|c.id==casualty));
            assert_eq!(walked.polis.get(sid).unwrap().stats.food_consumed,0);
            let replay=open(&after_walk);
            choose_step(replay); step(replay); step(w);
            let fed=snap(w);
            assert_eq!(fed,snap(replay));
            let reopened=civilization_snapshot::restore_any(&fed).unwrap().civilization.unwrap();
            let fed_citizen=reopened.inhabitants.iter().find(|c|c.id==walker).unwrap();
            assert_eq!(fed_citizen.hunger,arrived.hunger-42);
            assert_eq!(reopened.polis.get(sid).unwrap().stats.food_consumed,1);
            dm_world_destroy(replay); dm_world_destroy(w);
        }
    }

    #[test]
    fn pantheon_scene_v2_respects_profiles_critical_ui_atlas_and_daynight() {
        const W: i32 = 1080;
        const H: i32 = 2340;
        unsafe {
            let mut atlas = vec![0u8; crate::aurelia_atlas::CIV_ATLAS_BYTES];
            assert_eq!(dm_make_civilization_atlas(atlas.as_mut_ptr(), atlas.len() as i32), 1);
            assert_eq!(dm_make_civilization_atlas(atlas.as_mut_ptr(), 128), 0);

            let world = dm_world_create();
            let (cx, cy) = (W as f32 * 0.5, H as f32 * 0.5);
            let choose = |tool: u8| {
                let (px, py) = (0..H).rev().step_by(4).find_map(|y| {
                    (0..W).step_by(4).find_map(|x| {
                        let p = (x as f32, y as f32);
                        (terrain_toolbar::hit(W, H, p.0, p.1) == Some(Some(tool))).then_some(p)
                    })
                }).unwrap();
                assert_eq!(dm_world_tap(world, W, H, px, py), 2);
            };
            choose(terrain_toolbar::TOOL_CAMP);
            assert_eq!(dm_world_tap(world, W, H, cx, cy), 3);
            assert_eq!(dm_world_upgrade_pantheon(world), 1);
            assert_eq!(dm_world_set_daynight(world, 1), 1);
            assert_eq!(dm_world_set_logos_neural(world, 1), 1);
            assert_eq!(dm_world_set_render_profile(world, 99), 0);

            // Step into evening/dusk & zoom in for full close-tier glows/smoke.
            choose(terrain_toolbar::TOOL_STEP);
            for _ in 0..8 {
                let _ = dm_world_tap(world, W, H, cx, cy);
            }
            assert_eq!(dm_world_zoom(world, 1.8, cx, cy, W, H), 1);

            let mut daylight_on = 0.0f32;
            for (profile, cap) in [(0, 1024usize), (1, 2048), (2, 3072), (3, 4096)] {
                assert_eq!(dm_world_set_render_profile(world, profile), 1);
                let mut quads = vec![[0.0f32; 16]; cap];
                let mut flags = vec![0i32; cap];
                let n = dm_world_scene_v2(
                    world, W, H, quads.as_mut_ptr().cast(), flags.as_mut_ptr(), cap as i32, &mut daylight_on,
                );
                assert!(n > 0 && (n as usize) <= cap);
                let used = &flags[..n as usize];
                let critical = used.iter()
                    .filter(|&&flag| flag & crate::titanheart_budget::QUAD_FLAG_CRITICAL != 0)
                    .count();
                assert!(critical <= 1024 && used.len() - critical <= 3072);
                assert!(used.contains(&crate::aurelia_atlas::CIV_TEX_SELECTOR));
                assert!(used.contains(&crate::titanheart_budget::QUAD_FLAG_CRITICAL));
                // At Efficiency, keep entity records instead of mandatory FX
                // when the four reserved Lab rim records exhaust spare room.
                if profile != 0 || cap - n as usize > 4 {
                    assert!(used.contains(&crate::titanheart_budget::QUAD_FLAG_PARTICLE));
                }
            }
            assert!((0.05..1.0).contains(&daylight_on), "day/night daylight={daylight_on}");

            assert_eq!(dm_world_set_daynight(world, 0), 1);
            let mut daylight_off = 0.0f32;
            let mut quads = vec![[0.0f32; 16]; 2048];
            let mut flags = vec![0i32; 2048];
            assert!(dm_world_scene_v2(world, W, H, quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 2048, &mut daylight_off) > 0);
            assert_eq!(daylight_off, 1.0);
            dm_world_destroy(world);
        }
    }

    #[test]
    fn pantheon_camera_zoom_profiles_daynight_never_alter_authoritative_save() {
        use demiurge_core::civilization_snapshot::MAX_WORLD_V4_BYTES;
        const W: i32 = 1080;
        const H: i32 = 2340;
        unsafe {
            let choose = |w: *mut WorldView, tool: u8| {
                let (px, py) = (0..H).rev().step_by(4).find_map(|y| {
                    (0..W).step_by(4).find_map(|x| {
                        let p = (x as f32, y as f32);
                        (terrain_toolbar::hit(W, H, p.0, p.1) == Some(Some(tool))).then_some(p)
                    })
                }).unwrap();
                assert_eq!(dm_world_tap(w, W, H, px, py), 2);
            };
            let snap = |w: *const WorldView| {
                let mut buf = vec![0u8; MAX_WORLD_V4_BYTES];
                let n = dm_world_snapshot(w, buf.as_mut_ptr(), buf.len() as i32);
                assert!(n > 0);
                buf.truncate(n as usize);
                buf
            };
            let a = dm_world_create();
            let b = dm_world_create();
            for w in [a, b] {
                choose(w, terrain_toolbar::TOOL_CAMP);
                assert_eq!(dm_world_tap(w, W, H, W as f32 * 0.5, H as f32 * 0.5), 3);
                assert_eq!(dm_world_upgrade_pantheon(w), 1);
                assert_eq!(dm_world_set_logos_neural(w, 1), 1);
                choose(w, terrain_toolbar::TOOL_STEP);
            }
            // Also verify tapping Observatory on world B doesn't mutate save, then close it for tile stepping.
            let pre_obs = snap(b);
            let obs_open = (&*b).observatory_open();
            if obs_open {
                let _ = dm_world_tap(b, W, H, W as f32 * 0.5, 48.0);
            }
            assert_eq!(snap(b), pre_obs);
            // Dismiss on A too so both worlds tap the same tile directly.
            if (&*a).observatory_open() {
                let _ = dm_world_tap(a, W, H, W as f32 * 0.5, 48.0);
            }
            let mut quads = vec![[0.0f32; 16]; 4096];
            let mut flags = vec![0i32; 4096];
            let mut dl = 1.0f32;
            let mut pkt = MaybeUninit::<DmWorldPacket>::uninit();

            for step in 0..80 {
                assert_eq!(dm_world_tap(a, W, H, W as f32 * 0.5, H as f32 * 0.5), 3);

                assert_eq!(dm_world_set_render_profile(b, step % 4), 1);
                assert_eq!(dm_world_set_daynight(b, step % 2), 1);
                assert_eq!(dm_world_pan(b, if step % 2 == 0 { 16.0 } else { -16.0 }, 4.0, W, H), 1);
                assert_eq!(dm_world_zoom(b, if step % 3 == 0 { 1.12 } else { 0.91 }, W as f32 * 0.5, H as f32 * 0.5, W, H), 1);
                assert_eq!(dm_world_frame(b, W, H, pkt.as_mut_ptr()), 1);
                assert!(dm_world_scene_v2(b, W, H, quads.as_mut_ptr().cast(), flags.as_mut_ptr(), 4096, &mut dl) > 0);

                // Pick a visible in-Lab tile away from the bottom toolbar.
                let origin = (&*b).region_origin().unwrap();
                let v = (&*b).viewport(W, H).unwrap();
                let (px, py) = (origin.1..origin.1 + 32)
                    .find_map(|ty| (origin.0..origin.0 + 32).find_map(|tx| {
                        if tx < v.offset_x || ty < v.offset_y { return None; }
                        let px = (f32::from(tx - v.offset_x) + 0.5).mul_add(v.tile_pitch, v.origin_x);
                        let py = (f32::from(ty - v.offset_y) + 0.5).mul_add(v.tile_pitch, v.origin_y);
                        (py >= 80.0 && py <= H as f32 - 360.0 && px >= 20.0 && px <= W as f32 - 20.0
                            && terrain_toolbar::hit(W, H, px, py).is_none())
                            .then_some((px, py))
                    }))
                    .expect("visible in-lab step tile");
                assert_eq!(dm_world_tap(b, W, H, px, py), 3);
            }
            assert_eq!(snap(a), snap(b), "camera/zoom/profile/daynight must never alter authoritative save");
            dm_world_destroy(b);
            dm_world_destroy(a);
        }
    }
    #[test]
    fn visual_settings_follow_live_daylight_and_leave_snapshot_byte_identical() {
        const W:i32=588;
        const H:i32=1174;
        unsafe {
            let w=dm_world_create();
            let snapshot=|| {
                let mut data=vec![0u8;demiurge_core::civilization_snapshot::MAX_WORLD_V4_BYTES];
                let count=dm_world_snapshot(w,data.as_mut_ptr(),data.len() as i32);
                assert!(count>0); data.truncate(count as usize); data
            };
            let scene=|| {
                let mut q=vec![[0f32;16];4096]; let mut flags=vec![0i32;4096]; let mut sun=0.;
                let n=dm_world_scene_v2(w,W,H,q.as_mut_ptr().cast(),flags.as_mut_ptr(),4096,&mut sun);
                assert!(n>0);
                (sun,n)
            };
            assert_eq!(dm_world_visual_settings(core::ptr::null()),-1);
            assert_eq!(dm_world_visual_settings(w),1); // Balanced, day/night disabled
            let step=(0..H).rev().step_by(4).find_map(|y|(0..W).step_by(4).find_map(|x|
                (terrain_toolbar::hit(W,H,x as f32,y as f32)==Some(Some(terrain_toolbar::TOOL_STEP)))
                    .then_some((x as f32,y as f32)))).unwrap();
            assert_eq!(dm_world_tap(w,W,H,step.0,step.1),2);
            for _ in 0..8 { assert_eq!(dm_world_tap(w,W,H,294.,587.),3); }
            let saved=snapshot();
            assert_eq!(scene().0,1.0);
            for (profile,capacity) in [(0,1024),(1,2048),(2,3072),(3,4096)] {
                assert_eq!(dm_world_set_render_profile(w,profile),1);
                assert_eq!(dm_world_visual_settings(w),profile);
                assert_eq!(dm_world_set_daynight(w,1),1);
                assert_eq!(dm_world_visual_settings(w),profile|4);
                let (sun,n)=scene();
                assert!((0.05..1.0).contains(&sun) && n<=capacity);
                assert_eq!(dm_world_set_daynight(w,0),1);
                assert_eq!(scene().0,1.0);
                assert_eq!(snapshot(),saved);
            }
            dm_world_destroy(w);
        }
    }

    #[test]
    fn android_settlement_finder_lists_real_labels_and_centers_selected_site_without_save_edits() {
        use demiurge_core::{civilization::{CivilizationState, surface_access::SingleRegionSurface},
            civilization_snapshot, surface_region::{SurfaceRegion,REGION_SIDE,REGION_TILES},
            terrain_edits::TerrainEdits, wildlife_grid::WildlifeGrid};
        let mut terrain=TerrainEdits::new(4507);
        for y in 64..96 { terrain.paint((64..96).map(|x|(x,y)),Biome::Forest).unwrap(); }
        let lab=SurfaceRegion::new(&terrain,80,80).unwrap();
        let land=SingleRegionSurface::new(4507,&lab);
        let mut civ=CivilizationState::new(4507);
        let first=civ.found_settlement(&land,74,74,4).unwrap();
        let second=civ.found_settlement(&land,86,86,5).unwrap();
        let wild=WildlifeGrid::new(4507,REGION_SIDE,REGION_SIDE,vec![0;REGION_TILES]).unwrap();
        let save=civilization_snapshot::snapshot(&terrain,&lab,&wild,&civ).unwrap();
        unsafe {
            let view=dm_world_create();
            let mut labels=[0x55u8;8192];
            assert_eq!(dm_world_settlement_list(view,labels.as_mut_ptr(),8192),0);
            assert_eq!(dm_world_focus_settlement(view,first.0),0);
            let (bx,by)=(0..1174).rev().step_by(4).find_map(|y|(0..588).step_by(4).find_map(|x|
                (terrain_toolbar::hit(588,1174,x as f32,y as f32)==Some(Some(terrain_toolbar::TOOL_CAMP)))
                    .then_some((x as f32,y as f32)))).unwrap();
            assert_eq!(dm_world_tap(view,588,1174,bx,by),2);
            assert_eq!(dm_world_tap(view,588,1174,294.,587.),3);
            let legacy=(&*view).snapshot_edits().unwrap();
            let len=dm_world_settlement_list(view,labels.as_mut_ptr(),8192) as usize;
            assert!(labels[..len].starts_with(b"0\tCAMP - Population "));
            assert_eq!(dm_world_focus_settlement(view,0),1);
            assert!((&*view).camp_inspector_open());
            assert_eq!((&*view).snapshot_edits().unwrap(),legacy);
            labels.fill(0x55);
            assert_eq!(dm_world_restore(view,save.as_ptr(),save.len() as i32),1);
            assert_eq!(dm_world_settlement_list(view,labels.as_mut_ptr(),1),0);
            assert_eq!(labels[0],0x55);
            let n=dm_world_settlement_list(view,labels.as_mut_ptr(),8192) as usize;
            assert!(n>0);
            assert_eq!(labels[n],0);
            let labels=core::str::from_utf8(&labels[..n]).unwrap();
            let site_a=format!("{}\t{} - Population 4 - (74, 74)",first.0,civ.polis.get(first).unwrap().name.as_str());
            let site_b=format!("{}\t{} - Population 5 - (86, 86)",second.0,civ.polis.get(second).unwrap().name.as_str());
            assert_eq!(labels.lines().collect::<Vec<_>>(),[&site_a,&site_b]);
            assert_eq!(dm_world_zoom(view,2.,294.,587.,588,1174),1);
            let pitch=(&*view).viewport(588,1174).unwrap().tile_pitch;
            assert_eq!(dm_world_pan(view,600.,300.,588,1174),1);
            assert_eq!(dm_world_biome_brush(view,4),4);
            assert_eq!(dm_world_focus_settlement(view,u32::MAX),0);
            assert_eq!(dm_world_biome_brush(view,-1),4);
            assert_eq!(dm_world_focus_settlement(view,second.0),1);
            assert_eq!(dm_world_biome_brush(view,-1),-1);
            assert_eq!((&*view).observatory_settlement(),Some(second));
            assert_eq!((&*view).viewport(588,1174).unwrap().tile_pitch,pitch);
            for (w,h) in [(588,1174),(2076,2152)] {
                let projection=(&*view).viewport(w,h).unwrap();
                let cx=(w as f32/2.-projection.origin_x)/projection.tile_pitch+f32::from(projection.offset_x);
                let cy=(h as f32/2.-projection.origin_y)/projection.tile_pitch+f32::from(projection.offset_y);
                assert!((cx-86.).abs()<0.002 && (cy-86.).abs()<0.002);
                let mut expect=[[0f32;16];720];
                let n=(&*view).emit_observatory(w,h,&mut expect);
                let mut q=[[0f32;16];4096]; let mut flags=[0;4096];
                let used=dm_world_scene_v2(view,w,h,q.as_mut_ptr().cast(),flags.as_mut_ptr(),4096,core::ptr::null_mut());
                assert!(n>0 && q[..used as usize].ends_with(&expect[..n]));
            }
            assert_eq!((&*view).snapshot_edits().unwrap(),save);
            assert_eq!(dm_world_restore(view,save.as_ptr(),save.len() as i32),1);
            assert!(!(&*view).observatory_open());
            dm_world_destroy(view);
        }
    }

}
