//! EUPHONIA one-shot water SFX. This lane is sessionless: unlike the
//! continuous synthesizer it never mixes score, ambience, or UI voices.
use super::{ApotheosisSession, world_atlas};
use demiurge_core::euphonia::AUDIO_SAMPLE_RATE;

pub(super) const CASCADE_FRAMES: usize = AUDIO_SAMPLE_RATE as usize * 336 / 1000;
pub(super) const CASCADE_SAMPLES: usize = CASCADE_FRAMES * 2;

/// An accepted nearby cascade from this exact tick. The caller owns playback
/// and per-session tick deduplication, not this read-only helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CascadeCue {
    pub tick: u64,
    pub amount: u16,
    pub pan_q8: i16,
}

pub(super) fn cue(s: &ApotheosisSession, w: u32, h: u32) -> Option<CascadeCue> {
    if world_atlas::is_open(s) || !(1..=8192).contains(&w) || !(1..=8192).contains(&h) { return None; }
    let pitch = s.view_pitch(w,h);
    if pitch < 12.0 { return None; }
    let (cx,cy) = s.view_center(w,h);
    let (half_w,half_h) = (w as f32 * 0.5, h as f32 * 0.5);
    // Source and receiver are both in view. Choose strongest, then nearest;
    // a unique coordinate tuple makes equal candidates deterministic.
    s.world.last_inland_cascades().iter().filter_map(|edge| {
        let p = |(x,y): (u16,u16)| {
            ((f32::from(x)+0.5-cx)*pitch, (f32::from(y)+0.5-cy)*pitch)
        };
        let (ax,ay)=p(edge.from);
        let (bx,by)=p(edge.to);
        if ax.abs() >= half_w || bx.abs() >= half_w || ay.abs() >= half_h || by.abs() >= half_h {
            return None;
        }
        let (dx,dy)=((ax+bx)*0.5,(ay+by)*0.5);
        let distance = dx*dx+dy*dy;
        if distance > (12.0*pitch).powi(2) { return None; }
        let pan_q8 = (256.0 * dx / half_w).round().clamp(-256.0,256.0) as i16;
        Some((edge,distance,pan_q8))
    }).min_by(|(a,ad,_),(b,bd,_)| {
        b.amount.cmp(&a.amount).then_with(|| ad.total_cmp(bd))
            .then_with(|| (a.from,a.to).cmp(&(b.from,b.to)))
    }).map(|(edge,_,pan_q8)| CascadeCue { tick:s.world.tick, amount:edge.amount, pan_q8 })
}

/// Project-standard seeded noise stream, with independent dry and stereo
/// spray paths; no oscillators, note selection, or musical sequence.
fn noise(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    ((z >> 40) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0
}

pub(super) fn render(cue: CascadeCue, out: &mut [i16]) -> usize {
    if cue.amount == 0 || cue.amount > 16 || !(-256..=256).contains(&cue.pan_q8) ||
        out.len() < CASCADE_SAMPLES {
        return 0;
    }
    let mut seed = 0x5e40_cfc4_69bc_928b ^ cue.tick;
    let mut spray_seed = 0xbe4b_ef45_f749_6c65 ^ cue.tick;
    let (mut low,mut mid,mut spray) = (0.0_f32,0.0_f32,0.0_f32);
    let pan = f32::from(cue.pan_q8) / 256.0;
    let (l,r) = (((1.0-pan)*0.5).sqrt(),((1.0+pan)*0.5).sqrt());
    let gain = (0.20 + 0.25 * f32::from(cue.amount) / 16.0) * 32767.0;
    for (i,frame) in out[..CASCADE_SAMPLES].chunks_exact_mut(2).enumerate() {
        let t = i as f32 / (CASCADE_FRAMES-1) as f32;
        let n = noise(&mut seed);
        let spray_n = noise(&mut spray_seed);
        low += 0.021*(n-low);
        mid += 0.36*(n-mid);
        spray += 0.22*(spray_n-spray);
        // Quick rounded attack, a split splash and a soft airy tail. Both
        // ends are exactly zero so directly playing the clip cannot click.
        let attack = (t*25.0).min(1.0);
        let tail = (1.0-t).powi(2);
        let body = 0.40*low + 0.78*(mid-low);
        let droplets = 0.24*(spray_n-spray) * (1.0-(t-0.18).abs()*2.8).max(0.0);
        let envelope = attack*tail*gain;
        frame[0] = ((body + droplets) * envelope * l).round() as i16;
        frame[1] = ((body - droplets) * envelope * r).round() as i16;
    }
    CASCADE_FRAMES
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{dm_apotheosis_create_watercourse_scenario, dm_apotheosis_trial_power_v2};

    #[test]
    fn pcm_is_bounded_stereo_deterministic_and_scales_with_real_transfer() {
        let mut a = vec![5; CASCADE_SAMPLES+2];
        let mut b = a.clone();
        let water = CascadeCue { tick:37, amount:16, pan_q8:160 };
        assert_eq!(render(water,&mut a),8064);
        assert_eq!(render(water,&mut b),8064);
        assert_eq!(a,b);
        assert_eq!((&a[..2], &a[CASCADE_SAMPLES-2..]),(&[0,0][..],&[0,0,5,5][..]));
        let energy = |pcm: &[i16], ch| pcm[ch..CASCADE_SAMPLES].iter().step_by(2)
                 .map(|&x| i64::from(x).pow(2)).sum::<i64>();
        assert!(energy(&a,1) > 2 * energy(&a,0));
        assert!(a.iter().all(|x| x.unsigned_abs() < 15500));
        assert!(energy(&a,1) > 5_000_000);
        assert_eq!(render(CascadeCue { amount:0,..water },&mut b),0);
        assert_eq!(render(water,&mut b[..CASCADE_SAMPLES-1]),0);
        assert_eq!(a,b);
        assert_eq!(render(CascadeCue { amount:1,..water },&mut b),8064);
        assert!(energy(&a,1) > energy(&b,1)*2);
    }

    #[test]
    fn cue_requires_live_nearby_transfer_not_painted_water_or_atlas() {
        let raw = dm_apotheosis_create_watercourse_scenario();
        assert!(!raw.is_null());
        let mut s = unsafe { Box::from_raw(raw) };
        assert_eq!(cue(&s,760,680),None);
        assert_eq!(unsafe { dm_apotheosis_trial_power_v2(&mut *s,1,3) },1);
        assert_eq!(cue(&s,760,680),None);
        let accepted = (0..12).find_map(|_| { s.step_tick(); cue(&s,760,680) })
            .expect("Watercourse produces nearby accepted transfers");
        assert_eq!(accepted.tick,s.world.tick);
        assert!(s.world.last_inland_cascades().iter().any(|e|e.amount == accepted.amount));
        let save = s.snapshot().unwrap();
        assert_eq!(cue(&s,760,680),Some(accepted));
        assert_eq!(cue(&s,0,680),None);
        assert_eq!(cue(&s,1,1),None);
        assert!(world_atlas::toggle(&mut s));
        assert_eq!(cue(&s,760,680),None);
        assert_eq!(s.snapshot().unwrap(),save);
        let reopened = ApotheosisSession::restore(&save,true).unwrap();
        assert_eq!(cue(&reopened,760,680),None);
    }
}
