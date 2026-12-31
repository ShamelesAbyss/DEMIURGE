//! A transient, display-only view of authoritative Polis sites. Neither
//! terrain residency nor the underlying detail camera changes on entry/return.
use super::ApotheosisSession;
use demiurge_core::civilization::ids::SettlementId;
use std::fmt::Write;

const MAX_SITES: usize = 24;
const FOCUS_PITCH: f32 = 44.0;

pub(super) fn is_open(s: &ApotheosisSession) -> bool { s.atlas_open }

pub(super) fn toggle(s: &mut ApotheosisSession) -> bool {
    s.atlas_open = !s.atlas_open;
    s.atlas_open
}

#[derive(Clone, Copy)]
struct Place<'a> {
    id: SettlementId,
    name: &'a str,
    site: (u16, u16),
    inhabited: bool,
}

fn places(s: &ApotheosisSession) -> impl Iterator<Item = Place<'_>> {
    let registry = &s.kingdoms.civilization().polis;
    // Live sites before ruins; ascending stable IDs within each class.
    [true, false].into_iter().flat_map(move |inhabited| {
        registry.iter().filter_map(move |town| {
            let eligible = if inhabited { !town.is_abandoned() && town.population_count > 0 }
                           else { town.is_abandoned() };
            (eligible && s.world.in_bounds(town.site.0, town.site.1)).then_some(Place {
                id: town.id, name: town.name.as_str(), site: town.site, inhabited,
            })
        })
    }).take(MAX_SITES)
}

pub(super) fn snapshot(s: &ApotheosisSession) -> String {
    let mut text = String::new();
    if !is_open(s) { return text; }
    for site in places(s) {
        if !text.is_empty() { text.push('\n'); }
        let _ = write!(text, "{}\t{}\t", site.id.0, u8::from(site.inhabited));
        for c in site.name.chars().take(48) {
            text.push(if c.is_ascii_graphic() || c == ' ' { c } else { '?' });
        }
    }
    text
}

pub(super) fn focus(s: &mut ApotheosisSession, id: u32) -> bool {
    if !is_open(s) { return false; }
    let site = { places(s).find(|p| p.id.0 == id).map(|p| p.site) };
    let Some((x,y)) = site else { return false; };
    close_to(s, f32::from(x) + 0.5, f32::from(y) + 0.5, FOCUS_PITCH)
}

#[derive(Clone, Copy)]
struct Pin {
    id: u32,
    x: f32,
    y: f32,
    hit: f32,
    inhabited: bool,
}

fn pins(s: &ApotheosisSession, w: u32, h: u32) -> Vec<Pin> {
    if !is_open(s) || !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
        return Vec::new();
    }
    let mut result: Vec<Pin> = Vec::with_capacity(MAX_SITES);
    let pitch = s.view_pitch(w,h);
    let (cx,cy) = s.view_center(w,h);
    let hit = (w.min(h) as f32 * 0.023).clamp(10.0, 32.0);
    for place in places(s) {
        let x = w as f32 * 0.5 + (f32::from(place.site.0) + 0.5 - cx) * pitch;
        let y = h as f32 * 0.5 + (f32::from(place.site.1) + 0.5 - cy) * pitch;
        if result.iter().any(|p| (x-p.x).abs() <= hit*2.0 && (y-p.y).abs() <= hit*2.0) {
            // Overlapping places remain accessible in the text list.
            continue;
        }
        result.push(Pin { id: place.id.0, x, y, hit, inhabited: place.inhabited });
    }
    result
}

pub(super) fn focus_screen(s: &mut ApotheosisSession, x: f32, y: f32, w: u32, h: u32) -> bool {
    if !(0.0..w as f32).contains(&x) || !(0.0..h as f32).contains(&y) { return false; }
    if !is_open(s) || !(1..=8192).contains(&w) || !(1..=8192).contains(&h) { return false; }
    if let Some(pin) = pins(s,w,h).into_iter().find(|p| (x-p.x).abs() <= p.hit && (y-p.y).abs() <= p.hit) {
        return focus(s,pin.id);
    }
    let (wx,wy) = s.screen_to_world(x,y,w,h);
    let bounds = 0.0..f32::from(s.world.side());
    if !bounds.contains(&wx) || !bounds.contains(&wy) { return false; }
    close_to(s,wx,wy,FOCUS_PITCH)
}

pub(super) fn pinch(s: &mut ApotheosisSession, factor: f32, x: f32, y: f32, w: u32, h: u32) -> bool {
    if factor <= 1.02 || !(1..=8192).contains(&w) || !(1..=8192).contains(&h) { return false; }
    let (wx, wy) = s.screen_to_world(x, y, w, h);
    let bounds = 0.0..f32::from(s.world.side());
    if !bounds.contains(&wx) || !bounds.contains(&wy) { return false; }
    // Leave Atlas for a readable detail scale; preserve the world point under
    // the two fingers unless world-edge clamping makes that impossible.
    let pitch = (s.view_pitch(w,h) * factor).clamp(24.0, super::MAX_REALM_PITCH);
    close_to(s, wx - (x - w as f32 * 0.5) / pitch,
                wy - (y - h as f32 * 0.5) / pitch, pitch)
}

fn close_to(s: &mut ApotheosisSession, x: f32, y: f32, pitch: f32) -> bool {
    s.atlas_open = false;
    // Intentionally not set_camera(): that would touch the simulation LRU.
    let max = f32::from(s.world.side()) - 0.5;
    s.camera_x = x.clamp(0.5, max);
    s.camera_y = y.clamp(0.5, max);
    s.tile_pitch = pitch;
    true
}

pub(super) fn emit(s: &ApotheosisSession, w: u32, h: u32, floats: &mut Vec<f32>, flags: &mut Vec<i32>) {
    const QUADS_PER_PIN: usize = 3;
    let available = super::DMR3_MAX_FG_QUADS.saturating_sub(flags.len()) / QUADS_PER_PIN;
    for p in pins(s,w,h).into_iter().take(available) {
        let half = p.hit * 0.47;
        let shade = if p.inhabited { [0.94,0.70,0.30] } else { [0.67,0.71,0.78] };
        for (rx,ry,rw,rh,[r,g,b],a) in [
            (p.x-half-2.0,p.y-half-2.0,half*2.0+4.0,half*2.0+4.0,[0.05,0.07,0.10],0.93),
            (p.x-half,p.y-half,half*2.0,half*2.0,shade,0.96),
            (p.x-half*0.43,p.y-half*0.43,half*0.86,half*0.86,
             if p.inhabited { [0.24,0.13,0.08] } else { [0.22,0.25,0.31] },1.0),
        ] {
            floats.extend_from_slice(&[rx,ry,rx+rw,ry+rh,0.0,0.0,1.0,1.0,r,g,b,a,r,g,b,a]);
            flags.push(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::{living_kingdoms::river_scenario, omnisphere::persistence::decode_dme5_bundle};

    fn fixture() -> ApotheosisSession {
        let (world, kingdoms) = river_scenario::build().unwrap();
        let mut s = ApotheosisSession::new(world.settings.clone()).unwrap();
        s.world = world;
        s.kingdoms = kingdoms;
        assert!(s.set_camera(72.25, 105.75, 59.0));
        s
    }

    #[test]
    fn atlas_toggle_pan_letterbox_cast_and_restore_do_not_change_state() {
        let mut s = fixture();
        let before = s.snapshot().unwrap();
        assert_eq!(snapshot(&s), "");
        assert!(toggle(&mut s));
        assert!(snapshot(&s).lines().count() >= 2);
        assert!(!focus(&mut s,u32::MAX));
        assert!(!focus_screen(&mut s,0.0,400.0,2200,800));
        assert_eq!(unsafe { super::super::dm_apotheosis_pan(&mut s,200.0,10.0,2200,800) },0);
        assert_eq!(unsafe { super::super::dm_apotheosis_cast_screen(&mut s,1100.0,400.0,2200,800) },0);
        assert!(!s.cast_selected_at(80,100));
        assert_eq!(s.snapshot().unwrap(),before);
        let reopened = ApotheosisSession::restore(&before,false).unwrap();
        assert!(!is_open(&reopened));
        assert_eq!((reopened.camera_x,reopened.camera_y,reopened.tile_pitch),(72.25,105.75,59.0));
        assert!(!toggle(&mut s));
        assert_eq!((s.camera_x,s.camera_y,s.tile_pitch),(72.25,105.75,59.0));
        assert_eq!(s.snapshot().unwrap(),before);
    }

    #[test]
    fn drawn_pins_project_and_select_on_cover_inner_and_rotation() {
        for (w,h) in [(1076,2232),(2076,2152),(2152,1076)] {
            let mut s = fixture();
            let before = decode_dme5_bundle(&s.snapshot().unwrap()).unwrap();
            assert!(toggle(&mut s));
            let all = pins(&s,w,h);
            assert!(!all.is_empty() && all.len() <= MAX_SITES);
            let mut floats = Vec::new();
            let mut flags = Vec::new();
            emit(&s,w,h,&mut floats,&mut flags);
            assert_eq!(flags.len(),all.len()*3);
            assert_eq!(floats.len(),flags.len()*16);
            let p = all[0];
            let site = places(&s).find(|place| place.id.0 == p.id).unwrap().site;
            assert!(focus_screen(&mut s,p.x,p.y,w,h));
            assert!(!is_open(&s));
            assert_eq!((s.camera_x,s.camera_y,s.tile_pitch),(f32::from(site.0)+0.5,f32::from(site.1)+0.5,44.0));
            let mut after = decode_dme5_bundle(&s.snapshot().unwrap()).unwrap();
            after.neural_brain_blob[4..16].copy_from_slice(&before.neural_brain_blob[4..16]);
            assert_eq!(demiurge_core::omnisphere::persistence::encode_dme5_bundle(&before).unwrap(),
                       demiurge_core::omnisphere::persistence::encode_dme5_bundle(&after).unwrap());
        }
    }

    #[test]
    fn atlas_opens_arbitrary_land_and_keeps_pinch_anchor() {
        let mut s = fixture();
        let (w,h) = (1800,1100);
        toggle(&mut s);
        let (x,y) = (1150.0,700.0);
        let (wx,wy) = s.screen_to_world(x,y,w,h);
        assert!(focus_screen(&mut s,x,y,w,h));
        assert_eq!((s.camera_x,s.camera_y,s.tile_pitch),(wx,wy,44.0));
        toggle(&mut s);
        assert_eq!(unsafe { super::super::dm_apotheosis_zoom(&mut s,0.95,x,y,w,h) },0);
        assert!(is_open(&s));
        assert_eq!(unsafe { super::super::dm_apotheosis_zoom(&mut s,1.05,x,y,w,h) },1);
        assert!(!is_open(&s));
        let (ax,ay) = s.screen_to_world(x,y,w,h);
        assert!((ax-wx).abs() < 0.001 && (ay-wy).abs() < 0.001);
    }
}
