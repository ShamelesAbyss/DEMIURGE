//! Presentation of shallow cascades from the last tick's real inland transfer
//! receipts. A slope without an accepted transfer never draws a rapid.
use demiurge_core::omnisphere::InlandCascade;
const MAX_EDGES: usize = 12;
const MAX_CELLS: usize = 16_384;
const STEPS: [(isize, isize); 4] = [(1,0), (0,1), (-1,0), (0,-1)];

pub(crate) struct CascadeGrid<'a> {
    pub water: &'a [u8],
    pub elevation: &'a [u8],
    pub heads: &'a [i32],
    pub protected: &'a [bool],
    pub terrain: &'a [u8],
    pub cols: usize,
    pub rows: usize,
}

impl CascadeGrid<'_> {
    fn adjacent(&self, i: usize, (dx,dy): (isize,isize)) -> Option<usize> {
        let x = (i % self.cols).checked_add_signed(dx)?;
        let y = (i / self.cols).checked_add_signed(dy)?;
        (x < self.cols && y < self.rows).then_some(y * self.cols + x)
    }

    fn inland(&self, i: usize) -> bool {
        matches!(self.water[i], 1|3) && !self.protected[i] && self.terrain[i] != 132
            && STEPS.iter().all(|&step| self.adjacent(i,step).is_some_and(|j|
                self.water[j] != 2 && self.terrain[j] != 132))
    }

    fn visible_edge(&self, i: usize, j: usize) -> bool {
        self.inland(i) && self.inland(j)
            && (self.water[i] == 3 || self.water[j] == 3)
            && (7..=20).contains(&self.elevation[i].saturating_sub(self.elevation[j]))
            && self.heads[i] > self.heads[j]
    }

}

/// Capped to 84 solid quads, no atlas/ABI additions or new draw pass. Native detail only.
pub(crate) fn emit_cascades(
    g: CascadeGrid<'_>, flows: &[InlandCascade], origin: [f32;2], pitch: f32, world: [usize;2],
    phase: f32, daylight: f32, floats: &mut Vec<f32>, flags: &mut Vec<i32>
) -> usize {
    let n = g.water.len();
    if g.cols.checked_mul(g.rows) != Some(n) || !(1..=MAX_CELLS).contains(&n)
        || [g.elevation.len(),g.heads.len(),g.protected.len(),g.terrain.len()] != [n;4]
        || !(16.0..=320.0).contains(&pitch) || !phase.is_finite() || !daylight.is_finite()
        || !origin.iter().all(|v| v.is_finite() && v.abs()<1e7)
        || flags.len().checked_mul(16) != Some(floats.len())
    { return 0; }
    let light = 0.45 + 0.55 * daylight.clamp(0.,1.);
    let mut count = 0;
    for edge in flows.iter().take(96) {
        let local = |(x,y): (u16,u16)| {
            let x = usize::from(x).checked_sub(world[0])?;
            let y = usize::from(y).checked_sub(world[1])?;
            (x < g.cols && y < g.rows).then_some((x,y))
        };
        let (Some((x,y)), Some((u,v))) = (local(edge.from), local(edge.to)) else { continue; };
        let (dx,dy) = (u as isize - x as isize, v as isize - y as isize);
        if !STEPS.contains(&(dx,dy)) || edge.amount == 0
            || !g.visible_edge(y*g.cols+x, v*g.cols+u) { continue; }
        let flow_tint = 0.60 + 0.40 * (f32::from(edge.amount) / 16.0).clamp(0.0,1.0);
        let (dx,dy)=(dx as f32,dy as f32);
        let mx = x as f32 + 0.5 + 0.5*dx;
        let my = y as f32 + 0.5 + 0.5*dy;
        let mut draw = |a: f32, b: f32, u: f32, v: f32, rgb:[f32;3], alpha:f32| {
            let (x0,y0)=(mx+dx*a-dy*u,my+dy*a+dx*u);
            let (x1,y1)=(mx+dx*b-dy*v,my+dy*b+dx*v);
            let [r,g,b]=rgb.map(|c| c*light);
            let alpha = alpha * flow_tint;
            floats.extend_from_slice(&[
                origin[0]+pitch*x0.min(x1),origin[1]+pitch*y0.min(y1),
                origin[0]+pitch*x0.max(x1),origin[1]+pitch*y0.max(y1),
                0.,0.,1.,1., r,g,b,alpha,r,g,b,alpha
            ]);
            flags.push(0);
        };
        draw(-0.32,0.34,-0.32,0.32,[0.16,0.56,0.64],0.55);
        draw(-0.10,0.08,-0.34,0.34,[0.60,0.90,0.90],0.48);
        let offset = ((x.wrapping_add(world[0]).wrapping_mul(17)
                       ^ y.wrapping_add(world[1]).wrapping_mul(31)) % 13) as f32 / 13.;
        for j in 0..3 {
            let t = (phase.rem_euclid(20.)*1.15 + offset + j as f32*0.31).fract();
            let a = -0.27 + t*0.53;
            let u = -0.22 + j as f32*0.19;
            draw(a,a+0.09,u,u+0.072,[0.79,0.97,0.96],0.27+0.47*(4.*t*(1.-t)));
        }
        draw(0.28,0.43,-0.24,0.25,[0.55,0.89,0.90],0.32);
        draw(0.38,0.48,-0.14,0.16,[0.71,0.96,0.94],0.23);
        count += 1;
        if count == MAX_EDGES { break; }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verifies_user_shaped_step_and_rejects_reversed_head_coast_ice_and_hazard() {
        let h = |m| {
            let mut water=[0;25]; let mut elev=[100;25]; let mut head=[100;25];
            let mut terrain=[35;25]; let mut protection=[false;25];
            water[12]=3; water[17]=3; elev[12]=113; head[12]=121; head[17]=108;
            match m {1=>head[17]=129,2=>water[18]=2,3=>terrain[17]=132,
                4=>protection[12]=true,5=>water[17]=4,6=>elev[12]=103,_=>{ }};
            let render = |phase| {
                let mut f=Vec::new(); let mut flags=Vec::new();
                let g = CascadeGrid{water:&water,elevation:&elev,heads:&head,
                    protected:&protection,terrain:&terrain,cols:5,rows:5};
                let confirmed = [InlandCascade { from:(12,12), to:(12,13), amount:8 }];
                let edges = if m == 7 { &confirmed[..0] } else { &confirmed[..] };
                let n=emit_cascades(g,edges,[0.,0.],32.,[10,10],phase,1.,&mut f,&mut flags);
                (n,f,flags)
            };
            (render(0.),render(0.37))
        };
        let ((n,a,flags),(_,b,_))=h(0);
        assert_eq!(n,1); assert_eq!(flags,[0;7]); assert_ne!(a,b);
        assert!(a.chunks_exact(16).all(|q| q[0]>=64. && q[2]<=96. && q[1]>=64. && q[3]<=128.));
        for reject in 1..=7 { assert_eq!(h(reject).0.0,0); }
    }
}
