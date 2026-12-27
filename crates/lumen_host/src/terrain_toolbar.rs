//! Procedural LUMEN foreground toolbar. Each emitted solid quad uses flag zero.

pub const TOOLBAR_MAX_QUADS: usize = 888;
use demiurge_core::{biome_field::Biome, sim_clock::SimRate};

/// Rendering-only sentinel: the terrain palette owns the active brush.
pub(crate) const NO_QUICK_TOOL: u8 = u8::MAX;

pub const TOOL_COUNT: u8 = 15;
pub const ACTION_TIME: u8 = 7;
pub const TOOL_STEP: u8 = 4;
pub const TOOL_GRAZER: u8 = 5;
pub const TOOL_PROWLER: u8 = 6;
pub const TOOL_RAIN: u8 = 8;
pub const TOOL_IGNITE: u8 = 9;
pub const TOOL_CAMP: u8 = 10;
/// Momentary file-picker action; never a selected world brush.
pub const ACTION_BACKUP: u8 = 11;
pub const TOOL_DRAIN: u8 = 12;
pub const TOOL_METEOR: u8 = 13;
pub const TOOL_QUENCH: u8 = 14;

pub(crate) fn is_selectable(tool: u8) -> bool {
    tool < TOOL_COUNT && !matches!(tool, ACTION_TIME | ACTION_BACKUP)
}
const COUNT: usize = TOOL_COUNT as usize;
const EDGE: [f32; 4] = [0.31, 0.30, 0.39, 1.0];
const PANEL: [f32; 4] = [0.062, 0.075, 0.10, 1.0];
const INACTIVE: [f32; 4] = [0.22, 0.26, 0.31, 1.0];
const BUTTON: [f32; 4] = [0.10, 0.13, 0.17, 1.0];
const AMBER: [f32; 4] = [0.97, 0.69, 0.30, 1.0];
const ACTIVE: [f32; 4] = [0.21, 0.15, 0.11, 1.0];
const LABEL: [f32; 4] = [0.86, 0.91, 0.94, 1.0];
const NAMES: [&[u8]; COUNT] = [b"PAN", b"WATER", b"FOREST", b"LAVA", b"STEP", b"GRAZER", b"PROWLER", b"TIME", b"RAIN", b"IGNITE", b"CAMP", b"BACKUP", b"DRAIN", b"METEOR", b"Q"];
const SHORT_NAMES: [&[u8]; COUNT] = [b"PAN", b"WTR", b"FOR", b"LVA", b"STP", b"GRZ", b"PRW", b"CLK", b"RAN", b"IGN", b"CMP", b"BAK", b"DRN", b"MET", b"Q"];
const COLORS: [[f32; 4]; COUNT] = [
    [0.80, 0.90, 0.96, 1.0], [0.35, 0.78, 0.98, 1.0],
    [0.48, 0.85, 0.52, 1.0], [1.00, 0.46, 0.24, 1.0],
    [1.00, 0.75, 0.40, 1.0], [0.94, 0.82, 0.54, 1.0],
    [0.87, 0.60, 0.87, 1.0], [0.51, 0.81, 0.85, 1.0],
    [0.54, 0.84, 1.00, 1.0], [1.00, 0.66, 0.32, 1.0], [0.87, 0.71, 0.52, 1.0],
    [0.60, 0.83, 0.89, 1.0], [0.51, 0.96, 0.78, 1.0], [1.0, 0.61, 0.48, 1.0], [0.64, 0.92, 1.0, 1.0],
];
const ICONS: [[u16; 9]; COUNT] = [
    [16,56,16,146,511,146,16,56,16],             // pan arrows
    [16,56,124,222,222,511,511,254,124],         // water droplet
    [16,56,124,56,124,254,124,511,56],           // conifer
    [18,64,40,108,124,222,206,455,511],         // erupting volcano
    [1,129,193,225,241,225,193,129,1],          // advance one step: arrow and stop line
    [18,21,23,31,127,254,510,330,330],         // horned grazer profile
    [0,5,7,15,31,255,510,146,292],             // long-tailed prowler profile
    [124,130,273,273,285,257,257,130,124],      // clock face
    [0b000111000, 0b001111100, 0b011111110,    // cloud, air gap, slanted raindrops
     0b111111111, 0b011111110, 0b000000000,
     0b010010010, 0b100100100, 0b001001000],
    [0b000010000, 0b000011000, 0b000111000,    // flame with an open core
     0b010111010, 0b011111110, 0b111101111,
     0b111000111, 0b011000110, 0b001111100],
    [0b000010000, 0b000111000, 0b001111100,    // pitched canvas tent
     0b011111110, 0b111101111, 0b011000110,
     0b011000110, 0b011000110, 0b110000011],
    [0b000010000, 0b000010000, 0b010010010,    // down arrow into an archive tray
     0b001010100, 0b000111000, 0b000010000,
     0b100000001, 0b100000001, 0b111111111],
    [0b111111111, 0b011111110, 0b001111100,    // funnel with drops below its outlet
     0b000111000, 0b000010000, 0b000010000,
     0b000000000, 0b001010100, 0b000101000],
    [0b100010000, 0b010100000, 0b001010000,    // diagonal streak into a hot rock
     0b001101000, 0b000111100, 0b000101110,
     0b000111111, 0b000011110, 0b000001100],
    [16,16,16,16,511,16,16,16,16],            // cold pulse
];

#[derive(Clone, Copy, Debug)]
struct Rect { x0: i32, y0: i32, x1: i32, y1: i32 }
impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x0 as f32 && x < self.x1 as f32 && y >= self.y0 as f32 && y < self.y1 as f32
    }
    fn inset(self, n: i32) -> Self {
        Self { x0:self.x0+n, y0:self.y0+n, x1:self.x1-n, y1:self.y1-n }
    }
}

struct Layout { panel: Rect, buttons: [Rect; COUNT], bw: i32, bh: i32 }
fn layout(w: i32, h: i32) -> Option<Layout> {
    if !(128..=65_536).contains(&w) || !(110..=65_536).contains(&h) { return None; }
    let short = w.min(h);
    let (edge, pad, gap) = if w < 360 || h < 120 { (4, 3, 3) } else {
        ((short/30).clamp(5,28), (short/78).clamp(4,15), (short/88).clamp(3,14))
    };
    let inner_width = (w-2*edge).min(940) - 2*pad;
    let wide_bw = (inner_width-(COUNT as i32-1)*gap) / COUNT as i32;
    // Keep the old tools and Drain available together without a hidden mode.
    // In compact portrait, the old two rows stay in their original places;
    // Drain and Meteor share the top row. Very short windows stay two rows.
    let compact = wide_bw < 48 && h >= 288;
    let count = if wide_bw >= 48 { COUNT as i32 } else if compact { 6 } else if inner_width >= 128 { 8 } else { 7 };
    let rows = (COUNT as i32 + count - 1) / count;
    let gaps = (count-1)*gap;
    let bw = (inner_width - gaps) / count;
    let bh = (short*11/100).clamp(49,117).min((h-edge-2*pad-(rows-1)*gap)/rows);
    let pw = 2*pad + count*bw + gaps;
    let x0 = (w-pw)/2;
    let y1 = h-edge;
    if bw < 13 { return None; }
    let y0 = y1-rows*bh-(rows-1)*gap-2*pad;
    let panel = Rect { x0, y0, x1:x0+pw, y1 };
    let buttons = core::array::from_fn(|i| {
        let i=i as i32;
        let (row, col, row_count) = if compact {
            if i >= i32::from(TOOL_DRAIN) {
                (0,i-i32::from(TOOL_DRAIN),COUNT as i32-i32::from(TOOL_DRAIN))
            } else { (i/count+1,i%count,count) }
        } else {
            let row = i / count;
            (row, i % count, count.min(COUNT as i32 - row * count))
        };
        let row_width=row_count*bw+(row_count-1)*gap;
        // Keep Drain's previous centered hit target; new powers extend to
        // its right without displacing the twelve established buttons.
        let x0=if compact && i >= i32::from(TOOL_DRAIN) {
            let offset = if i == i32::from(TOOL_QUENCH) { -1 } else { i-i32::from(TOOL_DRAIN) };
            (w-bw)/2+offset*(bw+gap)
        } else { (w-row_width)/2+col*(bw+gap) };
        let y0=panel.y0+pad+row*(bh+gap);
        Rect { x0, y0, x1:x0+bw, y1:y0+bh }
    });
    Some(Layout { panel, buttons, bw, bh })
}

/// Some(None) consumes a touch in toolbar padding or a gap.
/// None denotes a playfield touch or invalid input.
pub fn hit(width: i32, height: i32, x: f32, y: f32) -> Option<Option<u8>> {
    let l=layout(width,height)?;
    if !x.is_finite() || !y.is_finite() || !l.panel.contains(x,y) { return None; }
    Some(l.buttons.iter().position(|b|b.contains(x,y)).map(|i|i as u8))
}

struct Writer<'a> { out: Option<&'a mut [[f32;16]]>, count: usize }
impl Writer<'_> {
    fn solid(&mut self, q: Rect, [r,g,b,a]: [f32;4]) {
        if let Some(out)=self.out.as_deref_mut() {
            out[self.count]=[q.x0 as f32,q.y0 as f32,q.x1 as f32,q.y1 as f32,
                0.,0.,0.,0.,r,g,b,a,r,g,b,a];
        }
        self.count+=1;
    }
    // Batch horizontal runs, then extend identical neighboring rows vertically.
    fn pattern(&mut self,x0:i32,y0:i32,scale:i32,width:u8,rows:&[u16],color:[f32;4]) {
        let bit=1u16 << (width-1);
        let mut row = 0;
        while row < rows.len() {
            let first_row = row;
            let mask = rows[row];
            row += 1;
            while row < rows.len() && rows[row] == mask { row += 1; }
            let mut x = 0;
            while x < width {
                if mask & (bit>>x) == 0 { x += 1; continue; }
                let first = x;
                while x < width && mask & (bit>>x) != 0 { x += 1; }
                self.solid(Rect{
                    x0:x0+i32::from(first)*scale, y0:y0+first_row as i32*scale,
                    x1:x0+i32::from(x)*scale, y1:y0+row as i32*scale
                },color);
            }
        }
    }
}

fn letter(c:u8)->[u16;7] {
    match c {
        b'A'=>[14,17,17,31,17,17,17], b'B'=>[30,17,17,30,17,17,30], b'C'=>[14,17,16,16,16,17,14], b'D'=>[30,17,17,17,17,17,30], b'E'=>[31,16,16,30,16,16,31],
        b'F'=>[31,16,16,30,16,16,16], b'H'=>[17,17,17,31,17,17,17], b'K'=>[17,18,20,24,20,18,17], b'L'=>[16,16,16,16,16,16,31],
        b'N'=>[17,25,25,21,19,19,17], b'O'=>[14,17,17,17,17,17,14],
        b'P'=>[30,17,17,30,16,16,16], b'R'=>[30,17,17,30,20,18,17],
        b'S'=>[15,16,16,14,1,1,30], b'T'=>[31,4,4,4,4,4,4],
        b'G'=>[14,17,16,23,17,17,15], b'Z'=>[31,1,2,4,8,16,31],
        b'V'=>[17,17,17,17,17,10,4], b'W'=>[17,17,17,21,21,21,10],
        b'I'=>[14,4,4,4,4,4,14], b'M'=>[17,27,21,21,17,17,17],
        b'Q'=>[14,17,17,17,21,18,13], b'U'=>[17,17,17,17,17,17,14], b'X'=>[17,17,10,4,10,17,17],
        b'0'=>[14,17,19,21,25,17,14], b'1'=>[4,12,4,4,4,4,14], b'2'=>[14,17,1,2,4,8,31], b'5'=>[31,16,30,1,1,17,14],
        _=>[0;7],
    }
}

fn emit(l:&Layout, selected:u8, rate:Option<SimRate>, p:&mut Writer<'_>) {
    p.solid(l.panel,EDGE);
    p.solid(l.panel.inset(1),PANEL);
    for (i,&b) in l.buttons.iter().enumerate() {
        let time=i==usize::from(ACTION_TIME);
        let selected_tool=!time && i==usize::from(selected);
        let on=if time { rate.is_some_and(|r| r != SimRate::Paused) } else { selected_tool };
        let name: &[u8] = if time {
            match rate {
                None => b"TIME",
                Some(SimRate::Paused) => b"PAUSE",
                Some(SimRate::X1) => b"1X",
                Some(SimRate::X2) => b"2X",
                Some(SimRate::X5) => b"5X",
                Some(SimRate::Fast) => b"FAST",
            }
        } else { NAMES[i] };
        // Fit each actual tool name (or current clock rate), rather than sizing
        // every label to PROWLER. Keep two pixels of glyph stroke where space
        // allows without shrinking the icon below 18 px on roomy buttons.
        let label_gap=(l.bh/14).clamp(3,7);
        let glyph_height_limit=(l.bh-19-label_gap)/7;
        let fit=|label:&[u8]| ((l.bw-6)/(label.len() as i32 * 6-1))
            .min(glyph_height_limit).clamp(0,3);
        let name=if fit(name)==0 && !time {SHORT_NAMES[i]} else {name};
        let name_width=name.len() as i32 * 6-1;
        let letters=fit(name);
        let text_height=letters*7;
        let gap=if letters>0 {label_gap} else {0};
        let icon=((l.bw-10)/9).min((l.bh-text_height-gap-10)/9).clamp(1,6);
        let border=if on {(l.bh/28).clamp(2,4)} else {1};
        p.solid(b,if on {AMBER} else {INACTIVE});
        p.solid(b.inset(border),if on {ACTIVE} else {BUTTON});
        let y=b.y0+(l.bh-9*icon-gap-text_height)/2;
        p.pattern(b.x0+(l.bw-9*icon)/2,y,icon,9,&ICONS[i],COLORS[i]);
        if letters>0 {
            let label_width=name_width*letters;
            let x=b.x0+(l.bw-label_width)/2;
            for (j,&ch) in name.iter().enumerate() {
                p.pattern(x+j as i32*6*letters,y+9*icon+gap,letters,5,&letter(ch),
                    if on {AMBER} else {LABEL});
            }
        }
    }
}

// The added Paint chip never splits, shifts, or overlaps an existing button.
fn paint_chip(width: i32, height: i32, selected: u8) -> Option<Rect> {
    if (!(1..=3).contains(&selected) && selected != NO_QUICK_TOOL) || width < 220 || height < 220 { return None; }
    let l = layout(width, height)?;
    let right_power = l.buttons[usize::from(TOOL_METEOR)];
    let (x0, y0, bw, bh) = if right_power.y1 <= l.buttons[0].y0 {
        (right_power.x1 + 3, right_power.y0, l.bw.max(44), l.bh)
    } else {
        let bw = l.bw.clamp(48, 68);
        (l.panel.x1 - bw, l.panel.y0 - 51, bw, 48)
    };
    (x0 >= 0 && x0 + bw <= width && y0 >= 0 && y0 + bh <= height).then_some(Rect {
        x0, y0, x1: x0 + bw, y1: y0 + bh,
    })
}

pub(crate) fn hit_paint_chip(width: i32, height: i32, selected: u8, x: f32, y: f32) -> bool {
    paint_chip(width, height, selected).is_some_and(|b| b.contains(x, y))
}

fn emit_paint_chip(b: Rect, radius: u8, biome: Option<Biome>, writer: &mut Writer<'_>) {
    writer.solid(b, AMBER);
    writer.solid(b.inset(1), BUTTON);
    let bw = b.x1 - b.x0;
    let bh = b.y1 - b.y0;
    let upper: &[u8] = match biome {
        None => b"PAINT",
        Some(Biome::DeepOcean) => b"DEEP",
        Some(Biome::Shallows) => b"SHOAL",
        Some(Biome::Sand) => b"SAND",
        Some(Biome::Grass) => b"GRASS",
        Some(Biome::Forest) => b"FOREST",
        Some(Biome::Hills) => b"HILLS",
        Some(Biome::Mountain) => b"MOUNT",
        Some(Biome::Snow) => b"SNOW",
        Some(Biome::Lava) => b"LAVA",
    };
    let upper_width = upper.len() as i32 * 6 - 1;
    let label = [b'R', b'0' + radius];
    let top = b.y0 + (bh - 25) / 2;
    for (i, &ch) in upper.iter().enumerate() {
        writer.pattern(b.x0 + (bw - upper_width) / 2 + i as i32 * 6, top, 1, 5, &letter(ch), LABEL);
    }
    for (i, &ch) in label.iter().enumerate() {
        writer.pattern(b.x0 + (bw - 22) / 2 + i as i32 * 12, top + 11, 2, 5, &letter(ch), AMBER);
    }
}

pub(crate) fn paint_chip_quads(width: i32, height: i32, selected: u8, radius: u8, biome: Option<Biome>) -> usize {
    let Some(b) = paint_chip(width, height, selected) else { return 0; };
    let mut writer = Writer { out: None, count: 0 };
    emit_paint_chip(b, radius, biome, &mut writer);
    writer.count
}

pub(crate) fn compose_paint_chip(width: i32, height: i32, selected: u8, radius: u8, biome: Option<Biome>,
    out: &mut [[f32;16]]) -> usize {
    let Some(b) = paint_chip(width, height, selected) else { return 0; };
    if out.len() < paint_chip_quads(width, height, selected, radius, biome) { return 0; }
    let mut writer = Writer { out: Some(out), count: 0 };
    emit_paint_chip(b, radius, biome, &mut writer);
    writer.count
}

fn meteor_guide(width: i32, height: i32, active_lab: bool) -> Option<(Rect, i32, &'static [u8])> {
    guide_layout(width, height, if active_lab { b"AIM INSIDE AMBER LAB" } else { b"TAP MAP TO STRIKE" })
}

fn guide_layout(width: i32, height: i32, words: &'static [u8]) -> Option<(Rect, i32, &'static [u8])> {
    let l = layout(width, height)?;
    let available = l.panel.x1 - l.panel.x0;
    let text_cells = words.len() as i32 * 6 - 1;
    let scale = ((available - 16) / text_cells).clamp(0, 3);
    if scale < 2 { return None; }
    let w = text_cells * scale + 16;
    let x0 = (width - w) / 2;
    let y1 = l.panel.y0 - 5;
    let y0 = y1 - 7 * scale - 12;
    // Don't crowd the map or the top inspectors in short landscape windows.
    if y0 < height / 2 { return None; }
    Some((Rect { x0, y0, x1: x0 + w, y1 }, scale, words))
}

pub(crate) fn hit_meteor_guide(width: i32, height: i32, active_lab: bool, x: f32, y: f32) -> bool {
    meteor_guide(width, height, active_lab).is_some_and(|(bounds, _, _)| bounds.contains(x, y))
}

/// Count or emit the same bounded solid quads. Passing no buffer never draws.
pub(crate) fn compose_meteor_guide(width: i32, height: i32, active_lab: bool,
    out: Option<&mut [[f32; 16]]>) -> usize
{
    compose_guide(meteor_guide(width, height, active_lab), out)
}

fn sow_guide(width:i32,height:i32)->Option<(Rect,i32,&'static [u8])> {
    let (r, scale, words)=guide_layout(width,height,b"SOW ARMED")?;
    let l=layout(width,height)?;
    (!l.buttons.iter().any(|b| r.x0<b.x1 && b.x0<r.x1 && r.y0<b.y1 && b.y0<r.y1))
        .then_some((r,scale,words))
}

pub(crate) fn hit_sow_guide(width:i32,height:i32,x:f32,y:f32)->bool {
    sow_guide(width,height).is_some_and(|(b,_,_)| b.contains(x,y))
}

pub(crate) fn compose_sow_guide(width:i32,height:i32,out:Option<&mut [[f32;16]]>)->usize {
    compose_guide(sow_guide(width,height),out)
}

fn compose_guide(layout:Option<(Rect,i32,&[u8])>,out:Option<&mut [[f32;16]]>)->usize {
    let Some((b, scale, words)) = layout else { return 0; };
    let emit = |p: &mut Writer<'_>| {
        p.solid(b, AMBER);
        p.solid(b.inset(1), PANEL);
        for (i, &ch) in words.iter().enumerate() {
            p.pattern(b.x0 + 8 + i as i32 * 6 * scale, b.y0 + 6, scale, 5, &letter(ch), LABEL);
        }
    };
    let mut count = Writer { out: None, count: 0 };
    emit(&mut count);
    if let Some(out) = out {
        if out.len() < count.count { return 0; }
        emit(&mut Writer { out: Some(out), count: 0 });
    }
    count.count
}

pub(crate) fn quad_count(width:i32,height:i32,selected:u8,rate:Option<SimRate>)->usize {
    let Some(l)=layout(width,height) else {return 0};
    if !is_selectable(selected) && selected != NO_QUICK_TOOL {return 0;}
    let mut size=Writer {out:None,count:0};
    emit(&l,selected,rate,&mut size);
    if size.count>TOOLBAR_MAX_QUADS {0} else {size.count}
}

/// Returns zero and leaves the destination untouched on invalid or short input.
pub fn compose(width:i32,height:i32,selected:u8,rate:Option<SimRate>,out:&mut [[f32;16]])->usize {
    let Some(l)=layout(width,height) else {return 0};
    if !is_selectable(selected) && selected != NO_QUICK_TOOL {return 0;}
    let mut size=Writer {out:None,count:0};
    emit(&l,selected,rate,&mut size);
    if size.count>TOOLBAR_MAX_QUADS || out.len()<size.count {return 0;}
    let mut writer=Writer {out:Some(out),count:0};
    emit(&l,selected,rate,&mut writer);
    writer.count
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sow_guide_never_intercepts_existing_toolbar_buttons() {
        for (w,h) in [(220,288),(288,640),(320,240),(588,1174),(1076,1635),(2076,2152),(2400,320)] {
            if let Some((r,_,_))=sow_guide(w,h) {
                assert!(compose_sow_guide(w,h,None)>2);
                for y in r.y0..r.y1 {
                    for x in r.x0..r.x1 {
                        assert!(hit_sow_guide(w,h,x as f32,y as f32));
                        assert!(hit(w,h,x as f32,y as f32).is_none());
                    }
                }
            }
        }
        assert!(compose_sow_guide(588,1174,None)>2);
        assert_eq!(compose_sow_guide(1,1,None),0);
    }

    fn border(b:Rect)->[f32;4] {[b.x0 as f32,b.y0 as f32,b.x1 as f32,b.y1 as f32]}

    #[test]
    fn paint_chip_retains_all_existing_hit_rectangles_and_stays_in_bounds() {
        for (w,h) in [(220,288),(288,640),(320,240),(588,1174),(1076,1635),(2076,2152),(2400,320)] {
            let l = layout(w,h).unwrap();
            let chip = paint_chip(w,h,1).unwrap();
            let x = (chip.x0+chip.x1) as f32 / 2.;
            let y = (chip.y0+chip.y1) as f32 / 2.;
            assert!(hit_paint_chip(w,h,1,x,y));
            assert!(!hit_paint_chip(w,h,0,x,y));
            for (i,b) in l.buttons.iter().enumerate() {
                assert!(chip.x1 <= b.x0 || chip.x0 >= b.x1 || chip.y1 <= b.y0 || chip.y0 >= b.y1);
                assert_eq!(hit(w,h,(b.x0+b.x1) as f32/2.,(b.y0+b.y1) as f32/2.),Some(Some(i as u8)));
            }
            let mut a = [[0.;16];100];
            let mut b = a;
            let n = compose_paint_chip(w,h,1,1,None,&mut a);
            assert_eq!(n, paint_chip_quads(w,h,1,1,None));
            assert!(n > 10);
            let m = compose_paint_chip(w,h,1,2,None,&mut b);
            assert_ne!(&a[..n],&b[..m]);
            assert!(a[..n].iter().all(|q| q[0]>=0. && q[1]>=0. && q[2]<=w as f32 && q[3]<=h as f32));
        }
    }

    #[test]
    fn selected_label_fits_its_button_without_changing_hit_rectangles() {
        let sizes=[(288,640),(320,240),(2076,2152),(128,110)];
        for (w,h) in sizes {
            let l=layout(w,h).unwrap();
            for tool in 0..TOOL_COUNT {
                if !is_selectable(tool) { continue; }
                let mut out=[[0.;16];TOOLBAR_MAX_QUADS];
                let n=compose(w,h,tool,None,&mut out);
                assert!(n>0 && n<=TOOLBAR_MAX_QUADS);
                let b=l.buttons[usize::from(tool)];
                assert_eq!(hit(w,h,(b.x0+b.x1) as f32*0.5,(b.y0+b.y1) as f32*0.5),Some(Some(tool)));
                let inside=out[..n].iter().filter(|q|q[8..12]==AMBER && q[..4]!=border(b));
                for q in inside { assert!(q[0]>b.x0 as f32 && q[1]>b.y0 as f32 && q[2]<b.x1 as f32 && q[3]<b.y1 as f32); }
                let mut short=[[42.;16];10];
                assert_eq!(compose(w,h,tool,None,&mut short),0);
                assert_eq!(short,[[42.;16];10]);
            }
        }
    }

    #[test]
    fn compact_and_expanded_tools_keep_legible_labels_inside_same_targets() {
        for (w,h) in [(288,640),(320,640),(1076,1635),(2076,2152)] {
            let l=layout(w,h).unwrap();
            for selected in [TOOL_RAIN,TOOL_DRAIN] {
                let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
                let n=compose(w,h,selected,Some(SimRate::X2),&mut quads);
                assert!((1..=TOOLBAR_MAX_QUADS).contains(&n));
                for (i,&b) in l.buttons.iter().enumerate() {
                    let col=if i as u8==selected || i as u8==ACTION_TIME {AMBER} else {LABEL};
                    let glyphs=quads[..n].iter().filter(|q|q[8..12]==col
                        && q[0]>b.x0 as f32 && q[1]>b.y0 as f32
                        && q[2]<b.x1 as f32 && q[3]<b.y1 as f32).collect::<Vec<_>>();
                    assert!(!glyphs.is_empty(),"{w}x{h}: unlabeled {}",i);
                    if i==0 || i as u8==ACTION_TIME {
                        assert!(glyphs.iter().all(|q|q[2]-q[0]>=2. && q[3]-q[1]>=2.),
                            "{w}x{h}: PAN/clock should remain two-pixel minimum");
                    }
                    assert_eq!(hit(w,h,(b.x0+b.x1) as f32/2.,(b.y0+b.y1) as f32/2.),Some(Some(i as u8)));
                }
                assert_eq!(hit(w,h,l.panel.x0 as f32,l.panel.y0 as f32),Some(None));
                assert_eq!(hit(w,h,l.panel.x0 as f32,l.panel.y0 as f32-1.),None);
            }
        }
    }

    #[test]
    fn vertical_run_batching_keeps_the_exact_bitmap() {
        let rows = [0b101, 0b101, 0b000, 0b000, 0b111];
        let mut quads = [[0.;16]; 20];
        let mut p = Writer { out:Some(&mut quads), count:0 };
        p.pattern(2, 7, 2, 3, &rows, LABEL);
        let used = p.count;
        assert_eq!(used, 3);
        for (y, mask) in rows.iter().enumerate() {
            for x in 0..3 {
                let px = (3 + x*2) as f32;
                let py = (8 + y*2) as f32;
                let drawn = quads[..used].iter().filter(|q|
                    q[0] <= px && px < q[2] && q[1] <= py && py < q[3]).count();
                assert_eq!(drawn, usize::from((mask & (0b100 >> x)) != 0));
            }
        }
    }

    #[test]
    fn responsive_touch_targets_are_the_actual_drawn_buttons() {
        for (w,h) in [(128,110),(320,640),(1080,2400),(2400,1800),(65536,65536)] {
            let l=layout(w,h).unwrap();
            assert!(l.panel.x0>=0 && l.panel.x1<=w && l.panel.y0>=0 && l.panel.y1<=h);
            let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
            let n=compose(w,h,2,None,&mut quads);
            assert!((1..=TOOLBAR_MAX_QUADS).contains(&n));
            for (i,&b) in l.buttons.iter().enumerate() {
                let x=(b.x0+b.x1) as f32*0.5;
                let y=(b.y0+b.y1) as f32*0.5;
                assert_eq!(hit(w,h,x,y),Some(Some(i as u8)));
                let color=if i==2 {AMBER} else {INACTIVE};
                assert!(quads[..n].iter().any(|q|q[..4]==border(b)&&q[8..12]==color));
            }
            for q in &quads[..n] {
                assert!(q[0]>=0. && q[0]<q[2] && q[2]<=w as f32);
                assert!(q[1]>=0. && q[1]<q[3] && q[3]<=h as f32);
                assert_eq!(q[4..8],[0.;4]);
                assert_eq!(q[8..12],q[12..16]);
            }
        }
    }

    #[test]
    fn gaps_padding_and_edges_are_half_open() {
        let l=layout(720,1600).unwrap();
        let y=l.buttons[0].y0 as f32;
        for i in 0..COUNT {
            let y=l.buttons[i].y0 as f32;
            let x=l.buttons[i].x1 as f32;
            assert_eq!(hit(720,1600,x-0.1,y),Some(Some(i as u8)));
            assert_eq!(hit(720,1600,x,y),Some(None));
        }
        assert_eq!(hit(720,1600,l.panel.x0 as f32,l.panel.y0 as f32),Some(None));
        assert_eq!(hit(720,1600,l.panel.x0 as f32,l.panel.y1 as f32),None);
        assert_eq!(hit(720,1600,f32::NAN,y),None);
        assert_eq!(hit(0,1600,0.,y),None);
    }

    #[test]
    fn step_has_a_roomy_hit_target_and_its_own_icon() {
        for (w,h) in [(320,640),(588,1174),(2400,1800)] {
            let l=layout(w,h).unwrap();
            let b=l.buttons[4];
            assert!(b.x1-b.x0>=48 && b.y1-b.y0>=48);
            assert_eq!(NAMES[4],b"STEP");
            assert!(ICONS[..4].iter().all(|icon| *icon!=ICONS[4]));
            let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
            let n=compose(w,h,4,None,&mut quads);
            assert!((1..=TOOLBAR_MAX_QUADS).contains(&n));
            assert!(quads[..n].iter().any(|q| {
                q[8..12]==COLORS[4] && q[0]>=b.x0 as f32 && q[2]<=b.x1 as f32
                    && q[1]>=b.y0 as f32 && q[3]<=b.y1 as f32
            }));
        }
    }

    #[test]
    fn spawn_powers_have_distinct_icons_and_roomy_targets_in_both_layouts() {
        for (w,h) in [(320,640), (1080,2340)] {
            let l=layout(w,h).unwrap();
            for i in 5..=6 {
                let b=l.buttons[i];
                assert!(b.x1-b.x0>=48 && b.y1-b.y0>=48);
                let center=((b.x0+b.x1) as f32*0.5,(b.y0+b.y1) as f32*0.5);
                assert_eq!(hit(w,h,center.0,center.1),Some(Some(i as u8)));
                let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
                let n=compose(w,h,i as u8,None,&mut quads);
                assert!(quads[..n].iter().any(|q|q[..4]==border(b)&&q[8..12]==AMBER));
                assert!(quads[..n].iter().any(|q|q[8..12]==COLORS[i]));
                assert!(ICONS[..i].iter().all(|icon| *icon!=ICONS[i]));
            }
        }
    }

    #[test]
    fn weather_tools_have_distinct_art_and_roomy_targets_in_both_layouts() {
        for (w,h) in [(320,640), (588,1174), (600,110), (1080,2340), (2076,2152)] {
            let l=layout(w,h).unwrap();
            for tool in [TOOL_RAIN, TOOL_IGNITE] {
                let i=usize::from(tool);
                let b=l.buttons[i];
                assert!(b.x1-b.x0>=48 && b.y1-b.y0>=48);
                assert_eq!(hit(w,h,(b.x0+b.x1) as f32/2.,(b.y0+b.y1) as f32/2.),
                    Some(Some(tool)));
                let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
                let n=compose(w,h,tool,Some(SimRate::Paused),&mut quads);
                assert!(quads[..n].iter().any(|q|q[..4]==border(b)&&q[8..12]==AMBER));
                assert!(quads[..n].iter().any(|q|q[8..12]==COLORS[i]));
            }
        }
        for (left,right) in [(TOOL_RAIN,1), (TOOL_IGNITE,3), (TOOL_RAIN,TOOL_IGNITE)] {
            let differing_pixels: u32 = ICONS[usize::from(left)].iter()
                .zip(ICONS[usize::from(right)]).map(|(a,b)|(a^b).count_ones()).sum();
            assert!(differing_pixels>=18);
        }
        assert_eq!(ICONS[usize::from(TOOL_RAIN)][5],0);
        assert_eq!(ICONS[usize::from(TOOL_IGNITE)][6]&0b000111000,0);
    }

    #[test]
    fn camp_has_a_distinct_roomy_target_and_procedural_art() {
        let i=usize::from(TOOL_CAMP);
        assert_eq!(NAMES[i], b"CAMP");
        assert!(ICONS[..i].iter().all(|icon| *icon != ICONS[i]));
        for (w,h) in [(320,640),(599,1200),(600,110),(600,600),(640,640),(1076,2340),(2076,2152)] {
            let l=layout(w,h).unwrap();
            let b=l.buttons[i];
            assert!(b.x1-b.x0>=48 && b.y1-b.y0>=48);
            assert_eq!(hit(w,h,(b.x0+b.x1) as f32/2.,(b.y0+b.y1) as f32/2.),
                Some(Some(TOOL_CAMP)));
            let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
            let n=compose(w,h,TOOL_CAMP,Some(SimRate::Paused),&mut quads);
            assert!(quads[..n].iter().any(|q|q[..4]==border(b)&&q[8..12]==AMBER));
            assert!(quads[..n].iter().any(|q|q[8..12]==COLORS[i]
                && q[0]>=b.x0 as f32 && q[2]<=b.x1 as f32
                && q[1]>=b.y0 as f32 && q[3]<=b.y1 as f32));
        }
    }

    #[test]
    fn backup_stays_an_unselected_action_in_all_layouts() {
        let i = usize::from(ACTION_BACKUP);
        assert_eq!(i, 11);
        assert_eq!(NAMES[i], b"BACKUP");
        assert!(!is_selectable(ACTION_BACKUP));
        assert!(ICONS[..i].iter().all(|icon| *icon != ICONS[i]));
        assert!(NAMES[i].iter().all(|&ch| letter(ch).iter().any(|&row| row != 0)));
        for (w, h) in [(320,640), (588,1174), (600,110), (1080,2340), (2076,2152)] {
            let l = layout(w, h).unwrap();
            let b = l.buttons[i];
            assert!(b.x1-b.x0 >= 48 && b.y1-b.y0 >= 48);
            assert_eq!(hit(w,h,(b.x0+b.x1) as f32/2.,(b.y0+b.y1) as f32/2.),
                Some(Some(ACTION_BACKUP)));
            let mut quads = [[0.;16];TOOLBAR_MAX_QUADS];
            let n = compose(w,h,TOOL_CAMP,Some(SimRate::Paused),&mut quads);
            assert!(quads[..n].iter().any(|q| q[..4]==border(b) && q[8..12]==INACTIVE));
            assert!(quads[..n].iter().any(|q| q[8..12]==LABEL
                && q[0]>=b.x0 as f32 && q[2]<=b.x1 as f32
                && q[1]>=b.y0 as f32 && q[3]<=b.y1 as f32));
            assert_eq!(quad_count(w,h,ACTION_BACKUP,None), 0);
            assert_eq!(compose(w,h,ACTION_BACKUP,None,&mut quads), 0);
        }
    }

    #[test]
    fn drain_label_and_icon_are_distinct_and_every_tool_remains_reachable() {
        let i = usize::from(TOOL_DRAIN);
        assert_eq!(NAMES[i], b"DRAIN");
        assert!(NAMES[i].iter().all(|&c| letter(c) != [0;7]));
        assert!(ICONS[..i].iter().all(|x| *x != ICONS[i]));
        for (w,h) in [(320,640), (588,1174), (600,110), (900,320), (1076,1631), (2076,2152)] {
            let l = layout(w,h).unwrap();
            let mut quads = [[0.;16];TOOLBAR_MAX_QUADS];
            let n = compose(w,h,TOOL_DRAIN,Some(SimRate::Paused),&mut quads);
            assert!(n > 0);
            if w <= 588 {
                assert!(l.buttons[i].y1 < l.buttons[0].y0);
                assert_eq!(l.buttons[0].y0, l.buttons[5].y0);
                assert_eq!(l.buttons[6].y0, l.buttons[11].y0);
            }
            for (tool,b) in l.buttons.iter().enumerate() {
                assert!(b.x1-b.x0>=48 && b.y1-b.y0>=48);
                assert_eq!(hit(w,h,(b.x0+b.x1) as f32/2.,(b.y0+b.y1) as f32/2.),
                    Some(Some(tool as u8)));
            }
            assert!(quads[..n].iter().any(|q| q[..4]==border(l.buttons[i]) && q[8..12]==AMBER));
            assert!(quads[..n].iter().any(|q| q[8..12]==COLORS[i]));
        }
    }

    #[test]
    fn toolbar_remains_bounded_in_every_clock_mode() {
        for (w,h) in [(128,110),(320,640),(599,1200),(600,1200),(1080,2340),(2076,2152)] {
            for rate in [None,Some(SimRate::Paused),Some(SimRate::X1),
                Some(SimRate::X2),Some(SimRate::X5),Some(SimRate::Fast)] {
                let l=layout(w,h).unwrap();
                let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
                let n=compose(w,h,TOOL_CAMP,rate,&mut quads);
                assert!((1..=TOOLBAR_MAX_QUADS).contains(&n));
                assert!(quads[..n].iter().all(|q|q[0]>=l.panel.x0 as f32 && q[2]<=l.panel.x1 as f32
                    && q[1]>=l.panel.y0 as f32 && q[3]<=l.panel.y1 as f32));
            }
        }
    }

    #[test]
    fn malformed_or_short_output_is_untouched() {
        let mut marker=[[-7.;16];1];
        assert_eq!(compose(720,1600,1,None,&mut marker),0);
        assert_eq!(compose(720,1600,TOOL_COUNT,None,&mut marker),0);
        assert_eq!(compose(0,1600,1,None,&mut marker),0);
        assert_eq!(marker,[[-7.;16];1]);
        let mut all=[[0.;16];TOOLBAR_MAX_QUADS];
        let n=compose(720,1600,1,None,&mut all);
        assert!(n>1);
        assert_eq!(compose(720,1600,1,None,&mut all[..n]),n);
    }

    #[test]
    fn every_tool_has_an_amber_active_border() {
        let l=layout(1080,2340).unwrap();
        let mut quads=[[0.;16];TOOLBAR_MAX_QUADS];
        for active in (0..COUNT).filter(|i| is_selectable(*i as u8)) {
            let n=compose(1080,2340,active as u8,None,&mut quads);
            assert!(quads[..n].iter().any(|q|q[..4]==border(l.buttons[active])&&q[8..12]==AMBER));
        }
    }
}
