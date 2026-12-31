//! Seasonal dressing, not weather simulation. Uses existing painterly oak
//! assets and solid LUMEN leaf flecks; no atlas or persistence changes.
use crate::painterly_atlas::PainterlySprite;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RealmSeason { Spring, Summer, Autumn, Winter }

/// The caller chooses the season using the authoritative world calendar.
/// Grade only temperate oak foliage; keep jungle, snow peaks and other
/// biomes in their established palettes. Existing day/night still applies.
pub(crate) fn canopy_rgb(
    season: RealmSeason, temperate: bool, sprite: PainterlySprite, daylight: f32,
    cell: [usize;2],
) -> [f32;3] {
    let g = daylight.clamp(0.,1.);
    if sprite != PainterlySprite::OakGrove || !temperate { return [g;3]; }
    let warm = (hash(cell) & 7) as f32 / 7.;
    let tint = match season {
        RealmSeason::Spring => [0.90+0.06*warm,1.,0.90+0.05*warm],
        RealmSeason::Summer => [1.,1.,1.],
        RealmSeason::Autumn => [1.,0.63+0.12*warm,0.49+0.08*warm],
        RealmSeason::Winter => [0.92,0.79+0.07*warm,0.95],
    };
    tint.map(|v| v*g)
}

fn hash([x,y]:[usize;2])->u32 {
    let n=(x as u32).wrapping_mul(0x9e37_79b1)^(y as u32).wrapping_mul(0x85eb_ca77);
    (n^(n>>15)).wrapping_mul(0xc2b2_ae35).rotate_left(13)
}

/// Only call beside a genuine, visible temperate OakGrove after the caller's
/// dry-ground/fire/felling checks. Returns the number of appended quads.
/// Solid leaf scales remain below one tenth of a tile and do not suggest
/// ground pickup items, ice, flooding, or new snow. Use the same y-sort list.
pub(crate) fn queue_autumn_litter(
    season: RealmSeason, cell: [usize;2], foot:[f32;2], pitch:f32, daylight:f32,
    quads_used:&mut usize, quads:&mut Vec<(f32,[f32;16],i32)>,
)->usize {
    if season!=RealmSeason::Autumn || !(16.0..=320.0).contains(&pitch)
        || *quads_used>45 || !daylight.is_finite()
        || !foot.into_iter().all(f32::is_finite) { return 0; }
    let h=hash(cell);
    if h%3!=0 { return 0; }
    let light=daylight.clamp(0.,1.);
    for i in 0..3 {
        let v=h.rotate_left(i*11);
        let u=(v&15) as f32 / 15.;
        let f=((v>>7)&15) as f32 / 15.;
        let sx=foot[0]+pitch*(u-0.5)*0.84;
        let sy=foot[1]+pitch*(0.05+f*0.08);
        let w=pitch*(0.048+0.043*f);
        let q=pitch*(0.025+0.024*u);
        let [r,g,b]=if i==0 {[0.70,0.37,0.15]} else if i==1 {[0.84,0.58,0.23]} else {[0.56,0.24,0.13]};
        let (r,g,b)=(r*light,g*light,b*light);
        let a=0.81;
        quads.push((sy,[sx-w,sy-q,sx+w,sy+q,0.,0.,1.,1.,r,g,b,a,r,g,b,a],0));
    }
    *quads_used+=3;
    3
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_temperate_oaks_change_grade() {
        let s=PainterlySprite::OakGrove;
        assert_eq!(canopy_rgb(RealmSeason::Summer,true,s,0.77,[18,23]),[0.77;3]);
        assert_eq!(canopy_rgb(RealmSeason::Autumn,false,s,0.77,[18,23]),[0.77;3]);
        assert_eq!(canopy_rgb(RealmSeason::Winter,true,PainterlySprite::AlpineSpruce,0.77,[18,23]),[0.77;3]);
        for season in [RealmSeason::Spring,RealmSeason::Autumn,RealmSeason::Winter] {
            assert_ne!(canopy_rgb(season,true,s,1.,[18,23]),[1.;3]);
        }
    }
    #[test]
    fn litter_is_autumn_only_sparse_and_bounded() {
        let mut q=Vec::new();let mut n=0;
        assert_eq!(queue_autumn_litter(RealmSeason::Winter,[0,0],[96.,96.],32.,1.,&mut n,&mut q),0);
        assert_eq!(queue_autumn_litter(RealmSeason::Autumn,[0,0],[96.,96.],32.,1.,&mut n,&mut q),3);
        for x in 1..300 {queue_autumn_litter(RealmSeason::Autumn,[x,0],[96.,96.],32.,1.,&mut n,&mut q);}
        assert_eq!((n,q.len()),(48,48));
    }
}
