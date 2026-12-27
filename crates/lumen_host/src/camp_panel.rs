//! Small, read-only camp HUD drawn with the existing Vulkan solid-quad path.

pub(crate) const MAX_QUADS: usize = 380;
const CELLS_W: i32 = 88;
const WILDLIFE_H: i32 = 34;
const SURVEY_H: i32 = 20;
pub(crate) const MAX_SURVEY_QUADS: usize = 200;
const CAMP_H: i32 = 49;
use demiurge_core::settlement::{CampCondition, FounderMeals, MAX_HOUSES, WOOD_PER_HOUSE};
const BORDER: [f32; 4] = [0.67, 0.53, 0.31, 1.0];
const PANEL: [f32; 4] = [0.042, 0.057, 0.073, 1.0];
const LABEL: [f32; 4] = [0.72, 0.78, 0.82, 1.0];
const VALUE: [f32; 4] = [1.0, 0.94, 0.79, 1.0];
const SAFE: [f32; 4] = [0.49, 0.91, 0.73, 1.0];
const HAZARD: [f32; 4] = [1.0, 0.67, 0.48, 1.0];
const TOOL_HINT: [f32; 4] = [0.77, 0.92, 1.0, 1.0];

#[derive(Clone, Copy)]
struct Layout {
    x: i32,
    y: i32,
    scale: i32,
}

impl Layout {
    fn new(width: i32, height: i32, cells_h: i32) -> Option<Self> {
        if !(288..=65_536).contains(&width) || !(220..=65_536).contains(&height) {
            return None;
        }
        // Use the short side as well as the width: a wide, short landscape
        // display must retain room for the world and the bottom toolbar.
        let scale = ((width - 24) / CELLS_W)
            .min((height / 2 - 12) / cells_h)
            .clamp(2, 6);
        let x = (width - CELLS_W * scale) / 2;
        let y = (width.min(height) / 30).clamp(9, 28);
        Some(Self { x, y, scale })
    }

    fn pt(self, x: i32, y: i32) -> (i32, i32) {
        (self.x + x * self.scale, self.y + y * self.scale)
    }
}

pub(crate) fn contains(width: i32, height: i32, x: f32, y: f32) -> bool {
    contains_card(width, height, x, y, CAMP_H)
}

pub(crate) fn contains_wildlife(width: i32, height: i32, x: f32, y: f32) -> bool {
    contains_card(width, height, x, y, WILDLIFE_H)
}

pub(crate) fn survey_supported(width: i32, height: i32) -> bool {
    Layout::new(width, height, SURVEY_H).is_some()
}

pub(crate) fn contains_survey(width: i32, height: i32, x: f32, y: f32) -> bool {
    contains_card(width, height, x, y, SURVEY_H)
}

fn contains_card(width: i32, height: i32, x: f32, y: f32, cells_h: i32) -> bool {
    let Some(l) = Layout::new(width, height, cells_h) else {
        return false;
    };
    let (right, bottom) = l.pt(CELLS_W, cells_h);
    x >= l.x as f32 && x < right as f32 && y >= l.y as f32 && y < bottom as f32
}

struct Writer<'a> {
    layout: Layout,
    out: Option<&'a mut [[f32; 16]]>,
    count: usize,
}

impl Writer<'_> {
    fn quad(&mut self, [left, top, right, bottom]: [i32; 4], [r, g, b, a]: [f32; 4]) {
        if let Some(out) = self.out.as_deref_mut() {
            out[self.count] = [
                left as f32, top as f32, right as f32, bottom as f32, 0., 0., 0., 0., r, g, b, a,
                r, g, b, a,
            ];
        }
        self.count += 1;
    }

    fn cells(&mut self, x: i32, y: i32, width: i32, height: i32, rgba: [f32; 4]) {
        let (left, top) = self.layout.pt(x, y);
        let (right, bottom) = self.layout.pt(x + width, y + height);
        self.quad([left, top, right, bottom], rgba);
    }

    fn word(&mut self, x: i32, y: i32, word: &[u8], rgba: [f32; 4]) {
        for (i, &letter) in word.iter().enumerate() {
            let left = x + i as i32 * 4;
            // For these dense digits, grouping the side stems first gives
            // the same five rows in fewer, non-overlapping rectangles.
            let strokes: &[[i32; 4]] = match letter {
                b'6' => &[[0,0,3,1],[0,1,1,3],[1,2,1,1],[2,2,1,2],[0,4,3,1]],
                b'8' => &[[0,0,3,1],[0,1,1,3],[1,2,1,1],[2,1,1,3],[0,4,3,1]],
                b'9' => &[[0,0,3,1],[0,1,1,2],[1,2,1,1],[2,1,1,3],[0,4,3,1]],
                _ => &[],
            };
            if !strokes.is_empty() {
                for &[dx, dy, width, height] in strokes {
                    self.cells(left + dx, y + dy, width, height, rgba);
                }
                continue;
            }
            let rows = glyph(letter).map(runs);
            for (row, mask) in rows.into_iter().enumerate() {
                // Coalesce identical horizontal strokes on adjacent rows.
                // This retains the exact bitmap while keeping the HUD budget low.
                let prev = row.checked_sub(1).map_or(0, |j| rows[j]);
                for bit in 0..6 {
                    let flag = 1 << bit;
                    if (mask & !prev & flag) == 0 {
                        continue;
                    }
                    let mut end = row + 1;
                    while end < rows.len() && rows[end] & flag != 0 {
                        end += 1;
                    }
                    let (offset, width) = [(0, 1), (1, 1), (2, 1), (0, 2), (1, 2), (0, 3)][bit];
                    self.cells(left + offset, y + row as i32, width, (end - row) as i32, rgba);
                }
            }
        }
    }

    fn number(&mut self, right: i32, y: i32, value: u16) {
        let mut number = [0; 5];
        let mut value = value;
        let mut first = number.len();
        loop {
            first -= 1;
            number[first] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        let digits = &number[first..];
        self.word(right - digits.len() as i32 * 4 + 1, y, digits, VALUE);
    }
}

const fn runs(row: u8) -> u8 {
    // Bits index the six possible contiguous horizontal strokes, inclusive of
    // the disconnected left and right pixels in binary pattern 101.
    [0, 4, 2, 16, 1, 5, 8, 32][row as usize]
}

const fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'0' | b'O' => [7, 5, 5, 5, 7],
        b'1' | b'I' => [7, 2, 2, 2, 7],
        b'2' => [7, 1, 7, 4, 7],
        b'3' => [7, 1, 7, 1, 7],
        b'4' => [5, 5, 7, 1, 1],
        b'5' | b'S' => [7, 4, 7, 1, 7],
        b'6' => [7, 4, 7, 5, 7],
        b'7' => [7, 1, 2, 2, 2],
        b'8' => [7, 5, 7, 5, 7],
        b'9' => [7, 5, 7, 1, 7],
        b'A' => [2, 5, 7, 5, 5],
        b'B' => [6, 5, 6, 5, 6],
        b'C' => [7, 4, 4, 4, 7],
        b'D' => [6, 5, 5, 5, 6],
        b'E' => [7, 4, 6, 4, 7],
        b'F' => [7, 4, 6, 4, 4],
        b'G' => [7, 4, 5, 5, 7],
        b'H' => [5, 5, 7, 5, 5],
        b'K' => [5, 6, 4, 6, 5],
        b'L' => [4, 4, 4, 4, 7],
        b'M' => [5, 7, 7, 5, 5],
        b'N' => [5, 7, 7, 7, 5],
        b'P' => [6, 5, 6, 4, 4],
        b'R' => [6, 5, 6, 5, 5],
        b'T' => [7, 2, 2, 2, 2],
        b'U' => [5, 5, 5, 5, 7],
        b'V' => [5, 5, 5, 5, 2],
        b'W' => [5, 5, 7, 7, 5],
        b'X' => [5, 5, 2, 5, 5],
        b'Y' => [5, 5, 2, 2, 2],
        b'Z' => [7, 1, 2, 4, 7],
        b'+' => [0, 2, 7, 2, 0],
        b'-' => [0, 0, 7, 0, 0],
        b'/' => [1, 1, 2, 4, 4],
        _ => [0; 5],
    }
}

const HAZARDS: [&[u8]; 8] = [
    b"FLOODED", b"FIRE", b"LAVA", b"FOOD EMPTY", b"CAMP EMPTY",
    b"NO STOCKS", b"ROUTE CUT", b"NO FORAGE",
];

fn supply_label(supply: demiurge_core::settlement::CampSupply) -> &'static [u8] {
    use demiurge_core::settlement::CampSupply::*;
    match supply {
        Open(_) => b"ROUTE OPEN",
        NoStock => b"NO STOCK",
        FloodCut => b"FLOOD CUT",
        RouteCut => b"ROUTE CUT",
        ShelterCap => b"HOMES FULL",
        FoodFirst => b"FOOD FIRST",
        SiteUnsafe => b"UNSAFE",
        NoResidents => b"NO PEOPLE",
        Unavailable => b"NO DATA",
    }
}

/// Point to an existing tool, not a promised remedy or an alternate input target.
fn drain_hint(status: &[u8], traces: Option<demiurge_core::settlement::CampSupplyTraces>) -> Option<&'static [u8]> {
    use demiurge_core::settlement::CampSupply::FloodCut;
    if status == b"FLOODED" {
        Some(b"USE DRAIN")
    } else if matches!(status, b"CAMP SAFE" | b"HEAT HOLD") && traces.is_some_and(|t| t.food == FloodCut || t.wood == FloodCut) {
        Some(b"DRAIN PATH")
    } else {
        None
    }
}

/// A flooded camp only has a ration path when the authoritative supplier
/// trace actually returns one and the same camp cannot work timber.
fn wet_rations(status: &[u8], traces: Option<demiurge_core::settlement::CampSupplyTraces>) -> bool {
    use demiurge_core::settlement::CampSupply::{Open, SiteUnsafe};
    status == b"FLOODED" && traces.is_some_and(|t| matches!(t.food, Open(_)) && t.wood == SiteUnsafe)
}

/// Compare available timber to the existing automatic shelter cost. This
/// says nothing about next-tick access, food, safety, or completion.
fn next_home(population: u8, houses: u8, wood: u16) -> (&'static [u8], Option<u16>) {
    if houses >= MAX_HOUSES { return (b"HOMES FULL", None); }
    if population == 0 { return (b"NO PEOPLE", None); }
    match WOOD_PER_HOUSE.saturating_sub(wood) {
        0 => (b"HOME WOOD READY", None),
        missing => (b"WOOD TO HOME", Some(missing)),
    }
}

/// Shelter placement is the authoritative camp site, not the decorative
/// sprite offsets. Food/wood may change before an actual construction tick.
fn shelter_site(condition: CampCondition, houses: u8) -> (&'static [u8], [f32; 4]) {
    use CampCondition::*;
    if houses >= MAX_HOUSES { return (b"", LABEL); } // HOMES FULL already occupies the timber row
    match condition {
        Flooded => (b"SITE WET", HAZARD),
        Fire => (b"SITE FIRE", HAZARD),
        Lava => (b"SITE LAVA", HAZARD),
        Empty => (b"NO CREW", HAZARD),
        Unavailable => (b"NO DATA", LABEL),
        Safe | StoresEmpty | NoStocks | RouteCut => (b"SITE OPEN", SAFE),
    }
}

fn draw(w: &mut Writer<'_>, population: u8, houses: u8, food: u16, wood: u16, status: &[u8],
    traces: Option<demiurge_core::settlement::CampSupplyTraces>, placement: CampCondition, growth_meals: Option<u16>, founder_gap: Option<FounderMeals>, population_change: i8) {
    let l = w.layout;
    let (right, bottom) = l.pt(CELLS_W, CAMP_H);
    w.quad([l.x, l.y, right, bottom], BORDER);
    w.quad([l.x + 1, l.y + 1, right - 1, bottom - 1], PANEL);
    w.cells(43, 3, 1, 13, [0.22, 0.27, 0.28, 1.0]);
    w.cells(4, 17, 80, 1, [0.22, 0.27, 0.28, 1.0]);
    for (x, y, right, label, value) in [
        (4, 3, 39, &b"POP"[..], u16::from(population)),
        (47, 3, 84, &b"HOMES"[..], u16::from(houses)),
        (4, 10, 39, &b"FOOD"[..], food),
        (47, 10, 84, &b"WOOD"[..], wood),
    ] {
        w.word(x, y, label, LABEL);
        w.number(right, y, value);
    }
    // The middle of the POP row is free: keep the current total and all
    // warnings visible. A signed figure is the last completed camp tick.
    if population_change != 0 {
        let count = population_change.unsigned_abs();
        let (sign, color) = if population_change > 0 { (b'+', SAFE) } else { (b'-', HAZARD) };
        let digits = [sign, b'0' + count / 10, b'0' + count % 10];
        if count < 10 {
            w.word(20, 3, &[sign, digits[2]], color);
        } else {
            w.word(20, 3, &digits, color);
        }
    }
    if let Some(traces) = traces {
        use demiurge_core::settlement::CampSupply;
        for (x, supply, rgba) in [(4, traces.food, crate::camp_routes::FOOD), (47, traces.wood, crate::camp_routes::WOOD)] {
            let color = if matches!(supply, CampSupply::Open(_)) { rgba } else { HAZARD };
            w.word(x, 20, supply_label(supply), color);
        }
    }
    let rations = wet_rations(status, traces);
    let hint = if rations { Some(&b"DRAIN"[..]) } else { drain_hint(status, traces) };
    let (status, color) = if rations {
        (&b"WET RATIONS"[..], HAZARD)
    } else if status == b"HEAT HOLD" || HAZARDS.contains(&status) {
        (status, HAZARD)
    } else {
        (&b"CAMP SAFE"[..], SAFE)
    };
    let cells = status.len() + hint.map_or(0, |text| text.len() + 2);
    let center = (CELLS_W - (cells as i32 * 4 - 1)) / 2;
    w.word(center, 27, status, color);
    if let Some(text) = hint {
        w.word(center + (status.len() as i32 + 2) * 4, 27, text, TOOL_HINT);
    }
    w.cells(4, 33, 80, 1, [0.22, 0.27, 0.28, 1.0]);
    let (label, deficit) = next_home(population, houses, wood);
    w.word(4, 35, label, LABEL);
    if let Some(missing) = deficit { w.number(84, 35, missing); }
    let (site, site_color) = shelter_site(placement, houses);
    w.word(4, 42, site, site_color);
    if let Some(founders) = founder_gap {
        if founders.missing == 0 {
            w.word(44, 42, b"CAMP READY", SAFE);
        } else {
            w.word(44, 42, if founders.water_cut { b"WATER CUT" } else { b"MEAL GAP" }, HAZARD);
            w.number(84, 42, founders.missing);
        }
    } else if let Some(required) = growth_meals {
        let gap = required.saturating_sub(food);
        if gap == 0 {
            w.word(44, 42, b"FOOD SET", SAFE);
        } else {
            w.word(44, 42, b"FOOD GAP", HAZARD);
            w.number(84, 42, gap);
        }
    }
}

pub(crate) const MAX_WILDLIFE_QUADS: usize = 320;
use crate::region_wildlife::HeatExposure;

#[derive(Clone, Copy)]
pub(crate) enum WildlifeFoodCue {
    Forage(u16),
    AdjacentPrey(u16),
}

fn draw_wildlife(w: &mut Writer<'_>, id: demiurge_core::wildlife_grid::AnimalId,
    animal: Option<demiurge_core::wildlife_grid::Animal>, heat: Option<HeatExposure>, food: Option<WildlifeFoodCue>) {
    use demiurge_core::wildlife_grid::{MAX_ENERGY, Species};
    let l = w.layout;
    let (right, bottom) = l.pt(CELLS_W, WILDLIFE_H);
    let cyan = [0.38, 0.83, 0.85, 1.0];
    w.quad([l.x, l.y, right, bottom], cyan);
    w.quad([l.x + 1, l.y + 1, right - 1, bottom - 1], PANEL);
    let heading: &[u8] = match animal.map(|a| a.species) {
        Some(Species::Grazer) => b"GRAZER",
        Some(Species::Predator) => b"PROWLER",
        None => b"WILDLIFE",
    };
    w.word(4, 2, heading, cyan);
    w.word(76, 2, b"ID", LABEL);
    if let (Some(_), Some(heat)) = (animal, heat) {
        let text: &[u8] = match heat {
            HeatExposure::OnTile => b"HOT TILE",
            HeatExposure::Adjacent => b"HEAT NEAR",
        };
        w.word(36, 2, text, HAZARD);
    }

    let mut digits = [0; 20]; // Full u64, no truncation/wrapping.
    let mut pos = digits.len();
    let mut value = id.0;
    loop {
        pos -= 1;
        digits[pos] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 { break; }
    }
    w.word(4, 9, &digits[pos..], VALUE);
    w.cells(4, 15, 80, 1, [0.22, 0.27, 0.28, 1.0]);
    if let Some(a) = animal {
        w.word(4, 18, b"ENERGY", LABEL);
        w.number(58, 18, a.energy);
        w.word(63, 18, b"/", LABEL);
        w.number(83, 18, MAX_ENERGY);
        let food_row = match (a.species, food) {
            (Species::Grazer, Some(WildlifeFoodCue::Forage(amount))) => Some((&b"FORAGE"[..], amount)),
            (Species::Predator, Some(WildlifeFoodCue::AdjacentPrey(amount))) => Some((&b"ADJ PREY"[..], amount)),
            _ => None,
        };
        if let Some((label,amount)) = food_row {
            // Reuse the coordinate row and existing card/hit geometry.
            w.word(4, 26, b"X", LABEL);
            w.number(19, 26, a.x);
            w.word(24, 26, b"Y", LABEL);
            w.number(39, 26, a.y);
            w.cells(43, 25, 1, 7, [0.22, 0.27, 0.28, 1.0]);
            w.word(47, 26, label, TOOL_HINT);
            w.number(84, 26, amount);
        } else {
            w.word(4, 26, b"TILE X", LABEL);
            w.number(39, 26, a.x);
            w.word(47, 26, b"Y", LABEL);
            w.number(83, 26, a.y);
        }
    } else {
        w.word(4, 22, b"NO LONGER PRESENT", HAZARD);
    }
}

/// Same native, solid-quad foreground packet as the Camp inspector. Counts
/// first so a partial panel cannot appear in an insufficient buffer.
pub(crate) fn compose_wildlife(
    width: i32, height: i32, id: demiurge_core::wildlife_grid::AnimalId,
    animal: Option<demiurge_core::wildlife_grid::Animal>, heat: Option<HeatExposure>,
    food: Option<WildlifeFoodCue>, out: &mut [[f32; 16]],
) -> usize {
    let Some(layout) = Layout::new(width, height, WILDLIFE_H) else { return 0; };
    let mut count = Writer { layout, out: None, count: 0 };
    draw_wildlife(&mut count, id, animal, heat, food);
    if count.count > MAX_WILDLIFE_QUADS || count.count > out.len() { return 0; }
    let mut writer = Writer { layout, out: Some(out), count: 0 };
    draw_wildlife(&mut writer, id, animal, heat, food);
    writer.count
}

/// One compact optional card. Terrain identity comes from the caller's
/// base biome, never from an atlas decoration ID.
pub(crate) fn compose_survey(
    width: i32, height: i32, x: u16, y: u16, biome: demiurge_core::biome_field::Biome,
    water: Option<u16>, elevation: Option<u8>, out: &mut [[f32;16]],
) -> usize {
    use demiurge_core::biome_field::Biome;
    let Some(l) = Layout::new(width, height, SURVEY_H) else { return 0; };
    let label: &[u8] = match biome {
        Biome::DeepOcean => b"DEEP OCEAN",
        Biome::Shallows => b"SHALLOWS",
        Biome::Sand => b"SAND",
        Biome::Grass => b"GRASS",
        Biome::Forest => b"FOREST",
        Biome::Hills => b"HILLS",
        Biome::Mountain => b"MOUNTAIN",
        Biome::Snow => b"SNOW",
        Biome::Lava => b"LAVA",
    };
    let draw = |w: &mut Writer<'_>, elevation: Option<u8>| {
        let (right,bottom) = l.pt(CELLS_W, SURVEY_H);
        w.quad([l.x,l.y,right,bottom],BORDER);
        w.quad([l.x+1,l.y+1,right-1,bottom-1],PANEL);
        w.word(4,2,b"BASE BIOME",LABEL);
        w.word(46,2,label,VALUE);
        if let (Some(water),Some(elevation)) = (water,elevation) {
            w.word(4,8,b"X",LABEL);
            w.number(19,8,x);
            w.word(24,8,b"Y",LABEL);
            w.number(39,8,y);
            w.word(44,8,b"WATER",TOOL_HINT);
            w.number(84,8,water);
            w.word(4,14,b"ELEV",LABEL);
            w.number(39,14,u16::from(elevation));
        } else {
            w.cells(4,9,80,1,[0.22,0.27,0.28,1.0]);
            w.word(4,12,b"X",LABEL);
            w.number(19,12,x);
            w.word(24,12,b"Y",LABEL);
            w.number(39,12,y);
            if let Some(water) = water {
                w.word(44,12,b"WATER",TOOL_HINT);
                w.number(84,12,water);
            } else {
                w.word(44,12,b"OUT OF LAB",LABEL);
            }
        }
    };
    let mut count = Writer { layout:l, out:None, count:0 };
    let cap = MAX_SURVEY_QUADS.min(out.len());
    let mut shown = elevation.filter(|_| water.is_some());
    draw(&mut count,shown);
    if shown.is_some() && count.count>cap {
        shown = None;
        count.count = 0;
        draw(&mut count,shown);
    }
    if count.count>cap { return 0; }
    draw(&mut Writer { layout:l, out:Some(out), count:0 },shown);
    count.count
}

/// Solid Lumen quads only. Return 0 for a viewport or buffer too small,
/// leaving the caller's buffer unchanged.
pub(crate) fn compose_supply(
    width: i32,
    height: i32,
    population: u8,
    houses: u8,
    food: u16,
    wood: u16,
    status: &[u8],
    traces: Option<demiurge_core::settlement::CampSupplyTraces>,
    placement: CampCondition,
    growth_meals: Option<u16>,
    founder_gap: Option<FounderMeals>,
    population_change: i8,
    out: &mut [[f32; 16]],
) -> usize {
    let Some(layout) = Layout::new(width, height, CAMP_H) else {
        return 0;
    };
    let mut count = Writer { layout, out: None, count: 0 };
    draw(&mut count, population, houses, food, wood, status, traces, placement, growth_meals, founder_gap, population_change);
    let limit = MAX_QUADS.min(out.len());
    let population_change = if count.count > limit && population_change != 0 {
        // Keep warnings and resource data even when the shared packet has
        // room for the original card but not the optional tick badge.
        count.count = 0;
        draw(&mut count, population, houses, food, wood, status, traces, placement, growth_meals, founder_gap, 0);
        0
    } else { population_change };
    let founder_gap = if count.count > limit && founder_gap.is_some() {
        // The preview is useful, but never at the cost of the original
        // hazard/status, routes, or resource rows in a tight shared packet.
        count.count = 0;
        draw(&mut count, population, houses, food, wood, status, traces, placement, growth_meals, None, population_change);
        None
    } else { founder_gap };
    if count.count > limit { return 0; }
    let mut writer = Writer { layout, out: Some(out), count: 0 };
    draw(&mut writer, population, houses, food, wood, status, traces, placement, growth_meals, founder_gap, population_change);
    writer.count
}

#[cfg(test)]
fn compose(width: i32, height: i32, population: u8, houses: u8, food: u16, wood: u16, status: &[u8], out: &mut [[f32; 16]]) -> usize {
    compose_supply(width, height, population, houses, food, wood, status, None, CampCondition::Safe, None, None, 0, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn founder_meals_never_evict_the_existing_compact_camp_card() {
        use demiurge_core::settlement::{CampSupply::NoResidents, CampSupplyTraces};
        let mut base = [[0.;16];MAX_QUADS];
        let traces = Some(CampSupplyTraces {food:NoResidents,wood:NoResidents});
        let n = compose_supply(288,220,0,3,0,96,b"CAMP EMPTY",traces,CampCondition::Empty,None,None,0,&mut base);
        let mut full = base;
        let built = compose_supply(288,220,0,3,0,96,b"CAMP EMPTY",traces,CampCondition::Empty,None,Some(FounderMeals {missing:0,water_cut:false}),0,&mut full);
        assert!(n > 0 && built > n && built <= MAX_QUADS);
        for waters in [false,true] {
            let preview = Some(FounderMeals {missing:1,water_cut:waters});
            let mut tight = [[-1.;16];MAX_QUADS];
            let limited = compose_supply(288,220,0,3,0,96,b"CAMP EMPTY",traces,CampCondition::Empty,None,preview,0,&mut tight[..n]);
            assert_eq!(limited,n);
            assert_eq!(tight[..n],base[..n]);
            assert_eq!(tight[n],[-1.;16]);
        }
        let mut wet = base;
        let w = compose_supply(288,220,0,3,0,96,b"CAMP EMPTY",traces,CampCondition::Empty,None,Some(FounderMeals {missing:1,water_cut:true}),0,&mut wet);
        assert!(w > n && w <= MAX_QUADS);
        assert_ne!(wet,full);
    }

    #[test]
    fn home_timber_caption_is_exact_and_has_no_build_prediction() {
        assert_eq!(next_home(2, 0, 0), (&b"WOOD TO HOME"[..], Some(WOOD_PER_HOUSE)));
        assert_eq!(next_home(2, 1, WOOD_PER_HOUSE - 1), (&b"WOOD TO HOME"[..], Some(1)));
        assert_eq!(next_home(2, 1, WOOD_PER_HOUSE), (&b"HOME WOOD READY"[..], None));
        assert_eq!(next_home(2, MAX_HOUSES, 2), (&b"HOMES FULL"[..], None));
        assert_eq!(next_home(0, 0, 2), (&b"NO PEOPLE"[..], None));
        let layout = Layout::new(288, 220, CAMP_H).unwrap();
        let (_, row) = layout.pt(0, 35);
        let mut a = [[0.;16]; MAX_QUADS];
        let mut b = a;
        let na = compose(288, 220, 2, 0, 0, 0, b"FOOD EMPTY", &mut a);
        let nb = compose(288, 220, 2, 0, 0, 4, b"FOOD EMPTY", &mut b);
        assert!(na > 0 && nb > 0);
        let timber_digits = |q: &[f32;16]| q[0] > layout.pt(76, 0).0 as f32
            && q[1] >= row as f32 && q[8..12] == VALUE;
        let a_digits = a[..na].iter().filter(|q| timber_digits(q)).collect::<Vec<_>>();
        let b_digits = b[..nb].iter().filter(|q| timber_digits(q)).collect::<Vec<_>>();
        assert!(!a_digits.is_empty() && !b_digits.is_empty());
        assert_ne!(a_digits,b_digits);
        assert!(contains(288, 220, layout.pt(2, 0).0 as f32, row as f32));
        assert!(!contains_wildlife(288, 220, layout.pt(2, 0).0 as f32, row as f32));
    }

    #[test]
    fn site_hint_does_not_confuse_missing_stock_with_blocked_ground() {
        use CampCondition::*;
        for condition in [Safe, StoresEmpty, NoStocks, RouteCut] {
            assert_eq!(shelter_site(condition, 0), (&b"SITE OPEN"[..], SAFE));
        }
        assert_eq!(shelter_site(Flooded, 0), (&b"SITE WET"[..], HAZARD));
        assert_eq!(shelter_site(Fire, 0), (&b"SITE FIRE"[..], HAZARD));
        assert_eq!(shelter_site(Lava, 0), (&b"SITE LAVA"[..], HAZARD));
        assert_eq!(shelter_site(Empty, 0), (&b"NO CREW"[..], HAZARD));
        assert_eq!(shelter_site(Safe, MAX_HOUSES), (&b""[..], LABEL));
        use demiurge_core::settlement::{CampSupply::{FloodCut, RouteCut as SupplyCut, NoStock, SiteUnsafe}, CampSupplyTraces};
        let mut out = [[0f32;16]; MAX_QUADS];
        for (houses, population) in [(0,2), (1,4), (2,6)] {
            for (status, placement) in [(b"CAMP SAFE".as_slice(), Safe), (b"FLOODED", Flooded),
                    (b"FIRE", Fire), (b"FOOD EMPTY", StoresEmpty), (b"ROUTE CUT", RouteCut)] {
                for a in [FloodCut, SupplyCut, NoStock, SiteUnsafe] {
                    for b in [FloodCut, SupplyCut, NoStock, SiteUnsafe] {
                        let n=compose_supply(288,220,population,houses,196,10,status,
                            Some(CampSupplyTraces {food:a,wood:b}),placement,Some(24),None,-2,&mut out);
                        assert!(n > 0 && n <= MAX_QUADS);
                    }
                }
            }
        }
    }

    #[test]
    fn wildlife_card_checks_full_width_id_and_atomic_buffer() {
        use demiurge_core::wildlife_grid::{Animal,AnimalId,Species};
        const MAX_ID:AnimalId=AnimalId(u64::MAX);
        let current=Animal { id:MAX_ID,species:Species::Predator,x:511,y:510,energy:100 };
        for (w,h) in [(288,220),(320,640),(1076,1631),(2076,2152),(2400,320)] {
            let mut out=[[0.;16];MAX_WILDLIFE_QUADS];
            let count=compose_wildlife(w,h,MAX_ID,Some(current),Some(HeatExposure::Adjacent),None,&mut out);
            assert!(count>100 && count<=MAX_WILDLIFE_QUADS);
            let panel=out[0];
            assert!(out[..count].iter().all(|q| q[0]>=panel[0] && q[1]>=panel[1] && q[2]<=panel[2] && q[3]<=panel[3]));
            assert!(out[..count].iter().all(|q| q[4..8]==[0.;4]));
            let mut short=[[55.;16];8];
            assert_eq!(compose_wildlife(w,h,MAX_ID,Some(current),Some(HeatExposure::Adjacent),None,&mut short),0);
            assert_eq!(short,[[55.;16];8]);
            let mut gone=[[0.;16];MAX_WILDLIFE_QUADS];
            let gone_count=compose_wildlife(w,h,MAX_ID,None,None,None,&mut gone);
            assert!(gone_count>0);
            assert_ne!(&out[..count],&gone[..gone_count]);
        }
    }

    #[test]
    fn compact_digit_strokes_preserve_every_ink_pixel_within_five_quads() {
        let layout=Layout{x:0,y:0,scale:1};
        for digit in b'0'..=b'9' {
            let mut out=[[0.;16];7];
            let mut writer=Writer{layout,out:Some(&mut out),count:0};
            writer.word(0,0,&[digit],VALUE);
            let n=writer.count;
            assert!((1..=5).contains(&n));
            for y in 0..5 {
                for x in 0..3 {
                    let actual=out[..n].iter().filter(|q| match_pixel(q,x,y)).count();
                    assert_eq!(actual,usize::from(glyph(digit)[y] & (4>>x)!=0));
                }
            }
        }
        fn match_pixel(q:&[f32;16],x:usize,y:usize)->bool {
            let (x,y)=(x as f32,y as f32);
            x>=q[0] && x<q[2] && y>=q[1] && y<q[3]
        }
    }

    #[test]
    fn survey_fields_fit_the_compact_card_and_short_buffers_are_atomic() {
        use demiurge_core::biome_field::Biome::*;
        for ch in b"BASE BIOME OUT OF LAB WATER DEEP OCEAN SHALLOWS SAND GRASS FOREST HILLS MOUNTAIN SNOW LAVA" {
            assert!(*ch == b' ' || glyph(*ch) != [0;5], "missing ASCII glyph {ch}");
        }
        for (w,h) in [(288,220),(588,1174),(1076,1631),(2076,2152),(2400,320)] {
            let mut quads=[[0.;16];MAX_SURVEY_QUADS];
            for biome in [DeepOcean,Shallows,Sand,Grass,Forest,Hills,Mountain,Snow,Lava] {
                for water in [None,Some(0),Some(u16::MAX)] {
                    let n=compose_survey(w,h,488,488,biome,water,None,&mut quads);
                    assert!(n>0 && n<=MAX_SURVEY_QUADS);
                    assert_eq!(quads[..n].iter().any(|q| q[8..12]==TOOL_HINT),water.is_some());
                    let p=quads[0];
                    assert!(quads[..n].iter().all(|q| q[0]>=p[0] && q[1]>=p[1] && q[2]<=p[2] && q[3]<=p[3]));
                    assert!(contains_survey(w,h,p[0],p[1]));
                    assert!(!contains_survey(w,h,p[2],p[3]));
                }
            }
            let mut too_short=[[77.;16];40];
            assert_eq!(compose_survey(w,h,1,2,Forest,Some(4),Some(88),&mut too_short),0);
            assert_eq!(too_short,[[77.;16];40]);
        }
    }

    #[test]
    fn live_forage_fits_existing_grazer_card_and_never_labels_predators() {
        use demiurge_core::wildlife_grid::{Animal,AnimalId,Species,MAX_FORAGE};
        let grazer=Animal{id:AnimalId(18_388_888_888_888_888_888),species:Species::Grazer,x:488,y:488,energy:88};
        let prowler=Animal{species:Species::Predator,..grazer};
        for (width,height) in [(288,220),(320,640),(1076,1631),(2076,2152),(2400,320)] {
            let mut full=[[0.;16];MAX_WILDLIFE_QUADS];
            let mut zero=[[0.;16];MAX_WILDLIFE_QUADS];
            let heat=Some(HeatExposure::Adjacent);
            let rich=compose_wildlife(width,height,grazer.id,Some(grazer),heat,Some(WildlifeFoodCue::Forage(MAX_FORAGE)),&mut full);
            let empty=compose_wildlife(width,height,grazer.id,Some(grazer),heat,Some(WildlifeFoodCue::Forage(0)),&mut zero);
            assert!(rich>0 && empty>0 && rich<=MAX_WILDLIFE_QUADS);
            assert_ne!(&full[..rich],&zero[..empty]);
            assert_eq!(full[0],zero[0]);
            assert!(full[..rich].iter().any(|q| q[8..12]==TOOL_HINT));
            let (x0,y0,x1,y1)=(full[0][0],full[0][1],full[0][2],full[0][3]);
            assert!(full[..rich].iter().all(|q| q[0]>=x0 && q[1]>=y0 && q[2]<=x1 && q[3]<=y1));
            assert!(contains_wildlife(width,height,x0,y0));
            assert!(!contains_wildlife(width,height,x1,y1));
            let n=compose_wildlife(width,height,prowler.id,Some(prowler),heat,None,&mut full);
            let n2=compose_wildlife(width,height,prowler.id,Some(prowler),heat,Some(WildlifeFoodCue::Forage(MAX_FORAGE)),&mut zero);
            assert_eq!(&full[..n],&zero[..n2]);
            let hunt=compose_wildlife(width,height,prowler.id,Some(prowler),heat,
                Some(WildlifeFoodCue::AdjacentPrey(4)),&mut full);
            assert!(hunt>0 && hunt<=MAX_WILDLIFE_QUADS);
            assert!(full[..hunt].iter().all(|q| q[0]>=x0 && q[1]>=y0 && q[2]<=x1 && q[3]<=y1));
            assert!(full[..hunt].iter().any(|q| q[8..12]==TOOL_HINT));
        }
    }

    #[test]
    fn solid_pixels_fit_compact_expanded_landscape_and_tiny_viewports() {
        for (width, height) in [(320, 640), (320, 240), (1076, 1631), (2076, 2152), (2400, 320)] {
            let mut quads = [[0.; 16]; MAX_QUADS];
            let mut captions = HAZARDS.to_vec();
            captions.push(b"CAMP SAFE");
            for caption in captions {
                let count = compose(width, height, 188, 188, 58_888, 58_888, caption, &mut quads);
                assert!(count > 70 && count <= MAX_QUADS);
                let panel = quads[0];
                assert!(contains(width, height, panel[0], panel[1]));
                assert!(!contains(width, height, panel[2], panel[3]));
                assert!(!contains(width, height, f32::NAN, panel[1]));
                for q in &quads[..count] {
                    assert!(0. <= q[0] && q[0] < q[2] && q[2] <= width as f32);
                    assert!(0. <= q[1] && q[1] < q[3] && q[3] <= height as f32);
                    assert_eq!(q[4..8], [0.; 4]);
                }
            }
        }
        assert_eq!(compose(280, 240, 0, 0, 0, 0, b"", &mut []), 0);
        assert!(!contains(320, 200, 160., 12.));
    }

    #[test]
    fn supply_captions_fit_width_and_foreground_budget() {
        use demiurge_core::settlement::{CampSupply::*, CampSupplyTraces};
        assert_eq!(supply_label(FoodFirst), b"FOOD FIRST");
        let options = [NoStock,FloodCut,RouteCut,ShelterCap,FoodFirst,SiteUnsafe,NoResidents,Unavailable];
        let mut quads = [[0.;16];MAX_QUADS];
        for a in options {
            for b in options {
                let count=compose_supply(288,220,8,3,196,196,b"CAMP SAFE",Some(CampSupplyTraces {food:a,wood:b}),CampCondition::Safe,Some(24),None,1,&mut quads);
                assert!(count>100 && count <= MAX_QUADS);
                let panel=quads[0];
                assert!(quads[..count].iter().all(|q| q[0]>=panel[0] && q[1]>=panel[1] && q[2]<=panel[2] && q[3]<=panel[3]));
            }
        }
    }

    #[test]
    fn drain_hint_requires_authoritative_flood_and_fits_stock_footer() {
        use demiurge_core::settlement::{CampSupply::*, CampSupplyTraces};
        let wet = Some(CampSupplyTraces { food: FloodCut, wood: RouteCut });
        let dry = Some(CampSupplyTraces { food: NoStock, wood: RouteCut });
        assert_eq!(drain_hint(b"FLOODED", None), Some(&b"USE DRAIN"[..]));
        assert_eq!(drain_hint(b"CAMP SAFE", wet), Some(&b"DRAIN PATH"[..]));
        assert_eq!(drain_hint(b"HEAT HOLD", wet), Some(&b"DRAIN PATH"[..]));
        assert_eq!(drain_hint(b"CAMP SAFE", dry), None);
        for status in [b"FIRE".as_slice(), b"LAVA", b"NO STOCKS", b"ROUTE CUT", b"UNKNOWN"] {
            assert_eq!(drain_hint(status, wet), None);
        }
        for (width,height) in [(288,220),(320,640),(1076,1635),(2076,2152),(2400,320)] {
            let mut out = [[0.;16]; MAX_QUADS];
            let size = compose_supply(width,height,188,188,58_888,58_888,b"CAMP SAFE",wet,CampCondition::Safe,Some(24),None,-8,&mut out);
            assert!(size > 0 && size <= MAX_QUADS);
            let panel = out[0];
            let layout = Layout::new(width,height,CAMP_H).unwrap();
            let (_, footer_y) = layout.pt(0,27);
            let hints = out[..size].iter().filter(|q| q[8..12] == TOOL_HINT).collect::<Vec<_>>();
            assert!(!hints.is_empty());
            assert!(hints.iter().all(|q|q[0]>panel[0] && q[1]>=footer_y as f32 && q[2]<panel[2] && q[3]<panel[3]));
        }
    }

    #[test]
    fn caption_and_values_change_the_quads_and_short_buffer_is_unchanged() {
        let mut safe = [[0.; 16]; MAX_QUADS];
        let mut flood = [[0.; 16]; MAX_QUADS];
        let before = compose(320, 640, 3, 1, 12, 8, b"CAMP SAFE", &mut safe);
        let after = compose(320, 640, 3, 1, 9, 8, b"FLOODED", &mut flood);
        assert!(before > 0 && after > 0);
        assert_ne!(&safe[..before], &flood[..after]);
        assert!(safe[..before].iter().any(|q| q[8..12] == SAFE));
        assert!(flood[..after].iter().any(|q| q[8..12] == HAZARD));
        let mut short = [[42.; 16]; 9];
        assert_eq!(compose(320, 640, 3, 1, 9, 8, b"FLOODED", &mut short), 0);
        assert_eq!(short, [[42.; 16]; 9]);
    }
}
