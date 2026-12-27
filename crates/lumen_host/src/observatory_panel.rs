//! CIVILIZATION OBSERVATORY — Compact, Fold-friendly procedural HUD for inspecting
//! autonomous multi-settlement POLIS state and individual HOMINIS inhabitants.
//!
//! Zero external art or fonts. Reuses DEMIURGE's procedural bitmap glyph aesthetic
//! and guarantees readable geometry from compact Cover screens `(288×220)` through
//! unfolded Fold displays `(2076×2152)`.

use demiurge_core::civilization::{
    CivilizationState,
    architekton::BuildingStage,
    hominis::{Inhabitant, MAX_CITIZEN_ENERGY, MAX_CITIZEN_HEALTH, MAX_CITIZEN_HUNGER, MemoryBank},
    ids::{InhabitantId, SettlementId},
    polis::{SettlementState, SettlementStatus},
};

pub const MAX_OBSERVATORY_QUADS: usize = 720;
const CELLS_W: i32 = 104;
const SETTLEMENT_H: i32 = 62;
const CITIZEN_H: i32 = 54;

const BORDER: [f32; 4] = [0.74, 0.59, 0.34, 1.0];
const CITIZEN_BORDER: [f32; 4] = [0.42, 0.80, 0.86, 1.0];
const PANEL: [f32; 4] = [0.045, 0.058, 0.078, 0.96];
const TAB_BG: [f32; 4] = [0.09, 0.12, 0.16, 1.0];
const TAB_ACTIVE: [f32; 4] = [0.22, 0.30, 0.38, 1.0];
const DIVIDER: [f32; 4] = [0.20, 0.26, 0.30, 1.0];
const LABEL: [f32; 4] = [0.70, 0.77, 0.83, 1.0];
const VALUE: [f32; 4] = [1.0, 0.94, 0.79, 1.0];
const SAFE: [f32; 4] = [0.49, 0.91, 0.73, 1.0];
const HAZARD: [f32; 4] = [1.0, 0.65, 0.45, 1.0];
const TOOL_HINT: [f32; 4] = [0.77, 0.92, 1.0, 1.0];
const ACCENT: [f32; 4] = [0.95, 0.82, 0.46, 1.0];
const BAR_BG: [f32; 4] = [0.14, 0.18, 0.22, 1.0];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObservatoryTab {
    #[default]
    Overview = 0,
    Econ = 1,
    Politics = 2,
    History = 3,
}

impl ObservatoryTab {
    pub const ALL: [Self; 4] = [Self::Overview, Self::Econ, Self::Politics, Self::History];

    pub fn label(self) -> &'static [u8] {
        match self {
            Self::Overview => b"MAIN",
            Self::Econ => b"ECON",
            Self::Politics => b"POLIT",
            Self::History => b"HIST",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservatoryHit {
    SwitchTab(ObservatoryTab),
    CycleSettlement,
    Dismiss,
}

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
        let y = (width.min(height) / 30).clamp(8, 26);
        let toolbar_top = crate::terrain_toolbar::panel_top_y(width, height)?;
        // At very short sizes, the 2x card would overlap the toolbar's
        // consumed area (including its gaps). Keep the usual scale unless
        // the real toolbar geometry requires a smaller integer glyph scale.
        let preferred = ((width - 20) / CELLS_W)
            .min((height / 2 - 10) / cells_h)
            .clamp(2, 5);
        let scale = preferred.min((toolbar_top - y - 4) / cells_h);
        if scale < 1 {
            return None;
        }
        let x = (width - CELLS_W * scale) / 2;
        Some(Self { x, y, scale })
    }

    fn pt(self, cx: i32, cy: i32) -> (i32, i32) {
        (self.x + cx * self.scale, self.y + cy * self.scale)
    }

    fn contains_rect(self, cx: i32, cy: i32, cw: i32, ch: i32, px: f32, py: f32) -> bool {
        let (l, t) = self.pt(cx, cy);
        let (r, b) = self.pt(cx + cw, cy + ch);
        px >= l as f32 && px < r as f32 && py >= t as f32 && py < b as f32
    }
}

/// Interactive hit-testing for the Settlement Observatory card.
pub fn hit_settlement_observatory(
    width: i32,
    height: i32,
    px: f32,
    py: f32,
    has_multiple_settlements: bool,
) -> Option<ObservatoryHit> {
    let l = Layout::new(width, height, SETTLEMENT_H)?;
    if !l.contains_rect(0, 0, CELLS_W, SETTLEMENT_H, px, py) {
        return None;
    }
    if has_multiple_settlements && l.contains_rect(80, 2, 21, 9, px, py) {
        return Some(ObservatoryHit::CycleSettlement);
    }
    for (i, &tab) in ObservatoryTab::ALL.iter().enumerate() {
        let tx = 3 + i as i32 * 25;
        if l.contains_rect(tx, 12, 24, 9, px, py) {
            return Some(ObservatoryHit::SwitchTab(tab));
        }
    }
    Some(ObservatoryHit::Dismiss)
}

pub fn contains_citizen_observatory(width: i32, height: i32, px: f32, py: f32) -> bool {
    Layout::new(width, height, CITIZEN_H)
        .is_some_and(|l| l.contains_rect(0, 0, CELLS_W, CITIZEN_H, px, py))
}

struct Writer<'a> {
    layout: Layout,
    out: Option<&'a mut [[f32; 16]]>,
    count: usize,
    limit: usize,
}

impl Writer<'_> {
    fn quad(&mut self, [l, t, r, b]: [i32; 4], [cr, cg, cb, ca]: [f32; 4]) {
        if self.count >= self.limit { return; }
        if let Some(out) = self.out.as_deref_mut() {
            out[self.count] = [
                l as f32, t as f32, r as f32, b as f32, 0.0, 0.0, 0.0, 0.0,
                cr, cg, cb, ca, cr, cg, cb, ca,
            ];
        }
        self.count += 1;
    }

    fn cells(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: [f32; 4]) {
        let (l, t) = self.layout.pt(x, y);
        let (r, b) = self.layout.pt(x + w, y + h);
        self.quad([l, t, r, b], rgba);
    }

    fn word(&mut self, x: i32, y: i32, word: &[u8], rgba: [f32; 4]) {
        // Adjacent identical rows can share the same rectangle without
        // changing any glyph pixels. This keeps the card within the mobile
        // critical lane even beside the full-size toolbar.
        for (i, &ch) in word.iter().enumerate() {
            if self.count >= self.limit { break; }
            let left = x + i as i32 * 4;
            if left + 3 > CELLS_W - 2 { break; }
            let rows = glyph(ch);
            let mut row = 0;
            while row < rows.len() {
                let start_row = row;
                let mask = rows[row];
                row += 1;
                while row < rows.len() && rows[row] == mask { row += 1; }
                if mask == 0 { continue; }
                let mut col = 0i32;
                while col < 3 {
                    let bit = 1u8 << (2 - col);
                    if (mask & bit) != 0 {
                        let start = col;
                        while col < 3 && (mask & (1u8 << (2 - col))) != 0 {
                            col += 1;
                        }
                        self.cells(left + start, y + start_row as i32, col - start,
                            (row - start_row) as i32, rgba);
                    } else {
                        col += 1;
                    }
                }
            }
        }
    }

    fn word_clipped(&mut self, x: i32, y: i32, word: &[u8], max_chars: usize, rgba: [f32; 4]) {
        let n = word.len().min(max_chars);
        self.word(x, y, &word[..n], rgba);
    }

    fn number_right(&mut self, right: i32, y: i32, mut value: u32, rgba: [f32; 4]) {
        let mut buf = [0u8; 10];
        let mut pos = buf.len();
        loop {
            pos -= 1;
            buf[pos] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 { break; }
        }
        let digits = &buf[pos..];
        let start_x = right - digits.len() as i32 * 4 + 1;
        self.word(start_x.max(2), y, digits, rgba);
    }

    fn bar(&mut self, x: i32, y: i32, w: i32, h: i32, value: u8, max_v: u8, fill: [f32; 4]) {
        self.cells(x, y, w, h, BAR_BG);
        if max_v == 0 { return; }
        let filled = ((u32::from(value.min(max_v)) * w as u32) / u32::from(max_v)) as i32;
        if filled > 0 {
            self.cells(x, y, filled, h, fill);
        }
    }
}

const fn glyph(c: u8) -> [u8; 5] {
    let ch = if c >= b'a' && c <= b'z' { c - 32 } else { c };
    match ch {
        b'0' | b'O' => [7, 5, 5, 5, 7],
        b'1' => [2, 6, 2, 2, 7],
        b'I' => [7, 2, 2, 2, 7],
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
        b'J' => [1, 1, 1, 5, 7],
        b'K' => [5, 6, 4, 6, 5],
        b'L' => [4, 4, 4, 4, 7],
        b'M' => [5, 7, 7, 5, 5],
        b'N' => [5, 7, 7, 7, 5],
        b'P' => [6, 5, 6, 4, 4],
        b'Q' => [7, 5, 5, 7, 1],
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
        b'#' => [5, 7, 5, 7, 5],
        b':' => [0, 2, 0, 2, 0],
        _ => [0; 5],
    }
}

fn settlement_condition_label(s: &SettlementState) -> (&'static [u8], [f32; 4], bool) {
    if matches!(s.status, SettlementStatus::Abandoned { .. }) || s.population_count == 0 {
        return (b"ABANDONED", HAZARD, false);
    }
    if s.risk.site_flooded {
        return (b"FLOODED", HAZARD, true);
    }
    if s.risk.site_burning || s.risk.adjacent_heat {
        return (b"FIRE RISK", HAZARD, false);
    }
    if s.risk.site_lava {
        return (b"LAVA RISK", HAZARD, false);
    }
    if s.famine_ticks > 0 {
        return (b"FAMINE", HAZARD, false);
    }
    if s.prosperity_ticks > 0 {
        return (b"PROSPER", SAFE, false);
    }
    if s.inventory.food >= u32::from(s.population_count).saturating_mul(2) {
        (b"GROWING", SAFE, false)
    } else {
        (b"STABLE", VALUE, false)
    }
}

/// Composes the Settlement Observatory panel for the specified settlement and tab.
pub fn compose_settlement_observatory(
    width: i32,
    height: i32,
    civ: &CivilizationState,
    sid: SettlementId,
    tab: ObservatoryTab,
    out: &mut [[f32; 16]],
) -> usize {
    let Some(l) = Layout::new(width, height, SETTLEMENT_H) else { return 0; };
    let Some(s) = civ.polis.get(sid) else { return 0; };
    let limit = out.len().min(MAX_OBSERVATORY_QUADS);
    let mut w = Writer { layout: l, out: Some(out), count: 0, limit };

    let (right, bottom) = l.pt(CELLS_W, SETTLEMENT_H);
    w.quad([l.x, l.y, right, bottom], BORDER);
    w.quad([l.x + 1, l.y + 1, right - 1, bottom - 1], PANEL);

    // Heraldic swatch + Settlement procedural name + optional NEXT button.
    let [pr, pg, pb] = s.heraldry.primary_rgb;
    let [sr, sg, sb] = s.heraldry.secondary_rgb;
    w.cells(3, 3, 5, 7, [pr as f32 / 255.0, pg as f32 / 255.0, pb as f32 / 255.0, 1.0]);
    w.cells(4, 5, 3, 3, [sr as f32 / 255.0, sg as f32 / 255.0, sb as f32 / 255.0, 1.0]);
    w.word_clipped(10, 4, s.name.as_bytes(), 12, VALUE);

    let rank_label = s
        .polity_id
        .and_then(|pid| civ.polities.iter().find(|p| p.id == pid))
        .map(|p| p.rank.label())
        .unwrap_or(s.tier.label());
    if civ.polis.len() >= 2 {
        w.word_clipped(60, 4, rank_label, 4, ACCENT);
        w.cells(80, 2, 21, 9, TAB_ACTIVE);
        w.word(83, 4, b"NEXT", TOOL_HINT);
    } else {
        w.word_clipped(64, 4, rank_label, 9, ACCENT);
    }

    // 4 interactive tabs.
    for (i, &t) in ObservatoryTab::ALL.iter().enumerate() {
        let tx = 3 + i as i32 * 25;
        let active = t == tab;
        w.cells(tx, 12, 24, 9, if active { TAB_ACTIVE } else { TAB_BG });
        w.word(tx + 2, 14, t.label(), if active { VALUE } else { LABEL });
    }
    w.cells(3, 22, CELLS_W - 6, 1, DIVIDER);

    match tab {
        ObservatoryTab::Overview => {
            let (cond, cond_col, flooded) = settlement_condition_label(s);
            w.word(4, 25, b"POP", LABEL);
            w.number_right(32, 25, u32::from(s.population_count), VALUE);
            w.word(35, 25, b"/", LABEL);
            w.number_right(50, 25, u32::from(s.housing_capacity), VALUE);
            w.word(56, 25, b"S", LABEL);
            w.number_right(100, 25, s.id.0, ACCENT);

            w.word(4, 33, b"FOOD", LABEL);
            w.number_right(46, 33, s.inventory.food, VALUE);
            w.word(54, 33, b"WOOD", LABEL);
            w.number_right(100, 33, s.inventory.wood, VALUE);

            w.word(4, 41, b"STNE", LABEL);
            w.number_right(46, 41, s.inventory.stone, VALUE);
            w.word(54, 41, b"AI", LABEL);
            w.word(70, 41, if civ.neural_enabled { b"LOGOS" } else { b"CONV" }, TOOL_HINT);

            w.cells(3, 49, CELLS_W - 6, 1, DIVIDER);
            w.word(4, 52, cond, cond_col);
            if flooded {
                w.word(64, 52, b"USE DRAIN", TOOL_HINT);
            } else {
                w.word(54, 52, b"T", LABEL);
                w.number_right(100, 52, (civ.tick & 0xffff_ffff) as u32, LABEL);
            }
        }
        ObservatoryTab::Econ => {
            w.word(4, 25, b"ORE", LABEL);
            w.number_right(34, 25, s.inventory.ore, VALUE);
            w.word(38, 25, b"TLS", LABEL);
            w.number_right(66, 25, s.inventory.tools, VALUE);
            w.word(70, 25, b"GDS", LABEL);
            w.number_right(100, 25, s.inventory.goods, VALUE);

            w.word(4, 33, b"F+", LABEL);
            w.number_right(38, 33, s.stats.food_produced, SAFE);
            w.word(44, 33, b"F-", LABEL);
            w.number_right(78, 33, s.stats.food_consumed, HAZARD);

            let complete = civ
                .buildings
                .iter()
                .filter(|b| b.settlement_id == sid && b.stage == BuildingStage::Complete)
                .count() as u32;
            let sites = civ
                .buildings
                .iter()
                .filter(|b| {
                    b.settlement_id == sid
                        && matches!(b.stage, BuildingStage::Foundation | BuildingStage::Framing)
                })
                .count() as u32;
            let ruined = civ
                .buildings
                .iter()
                .filter(|b| {
                    b.settlement_id == sid
                        && matches!(b.stage, BuildingStage::Damaged | BuildingStage::Abandoned)
                })
                .count() as u32;
            w.word(4, 41, b"BLD", LABEL);
            w.number_right(34, 41, complete, VALUE);
            w.word(38, 41, b"SIT", LABEL);
            w.number_right(66, 41, sites, TOOL_HINT);
            w.word(70, 41, b"DMG", LABEL);
            w.number_right(100, 41, ruined, HAZARD);

            w.cells(3, 49, CELLS_W - 6, 1, DIVIDER);
            w.word(4, 52, b"CAP", LABEL);
            w.number_right(36, 52, s.storage_capacity, VALUE);
            w.word(44, 52, b"SPL", LABEL);
            w.number_right(78, 52, s.stats.food_spoiled, HAZARD);
        }
        ObservatoryTab::Politics => {
            let polity = s
                .polity_id
                .and_then(|pid| civ.polities.iter().find(|p| p.id == pid));
            let pname = polity.map_or(&b"NONE"[..], |p| p.name.as_bytes());
            w.word(4, 25, b"PLY", LABEL);
            w.word_clipped(20, 25, pname, 11, VALUE);

            let leader_name = s
                .leader
                .and_then(|lid| civ.inhabitants.iter().find(|c| c.id == lid))
                .map_or(&b"VACANT"[..], |c| c.name.as_bytes());
            w.word(4, 33, b"LDR", LABEL);
            w.word_clipped(20, 33, leader_name, 10, ACCENT);

            let tiles = civ.territory.tile_count_for(sid) as u32;
            w.word(4, 41, b"LAND", LABEL);
            w.number_right(40, 41, tiles, VALUE);
            w.word(48, 41, b"R", LABEL);
            w.number_right(68, 41, u32::from(s.influence_radius), VALUE);

            w.cells(3, 49, CELLS_W - 6, 1, DIVIDER);
            let rels = civ.diplomacy.for_settlement(sid);
            if let Some(rel) = rels.first() {
                let other = rel.other(sid).unwrap_or(sid);
                let col = if rel.treaty.is_peaceful() {
                    SAFE
                } else if rel.treaty.is_hostile() {
                    HAZARD
                } else {
                    LABEL
                };
                w.word(4, 52, b"S", LABEL);
                w.number_right(18, 52, other.0, VALUE);
                w.word_clipped(24, 52, rel.treaty.label(), 8, col);
                w.word(62, 52, b"TRD", LABEL);
                w.number_right(100, 52, rel.trade_volume, VALUE);
            } else {
                w.word(4, 52, b"NO TREATIES", LABEL);
            }
        }
        ObservatoryTab::History => {
            let mut shown = 0usize;
            let iter = civ
                .chronicle
                .recent_events()
                .iter()
                .rev()
                .chain(civ.chronicle.epoch_events().iter().rev())
                .filter(|e| e.primary_settlement == Some(sid) || e.secondary_settlement == Some(sid));
            for ev in iter {
                if shown >= 3 { break; }
                let row_y = 26 + shown as i32 * 9;
                w.word(4, row_y, b"T", LABEL);
                w.number_right(26, row_y, (ev.tick & 0xffff_ffff) as u32, ACCENT);
                w.word_clipped(30, row_y, ev.kind.label(), 11, VALUE);
                w.number_right(100, row_y, ev.value, SAFE);
                shown += 1;
            }
            if shown == 0 {
                w.word(4, 34, b"NO EVENTS", LABEL);
            }
            w.cells(3, 49, CELLS_W - 6, 1, DIVIDER);
            w.word(4, 52, b"ALL EVTS", LABEL);
            w.number_right(100, 52, civ.chronicle.total_len() as u32, VALUE);
        }
    }

    w.count
}

/// Composes the Citizen Observatory card for an individual inhabitant.
pub fn compose_citizen_observatory(
    width: i32,
    height: i32,
    civ: &CivilizationState,
    cid: InhabitantId,
    citizen: Option<&Inhabitant>,
    out: &mut [[f32; 16]],
) -> usize {
    let Some(l) = Layout::new(width, height, CITIZEN_H) else { return 0; };
    let limit = out.len().min(MAX_OBSERVATORY_QUADS);
    let mut w = Writer { layout: l, out: Some(out), count: 0, limit };

    let (right, bottom) = l.pt(CELLS_W, CITIZEN_H);
    w.quad([l.x, l.y, right, bottom], CITIZEN_BORDER);
    w.quad([l.x + 1, l.y + 1, right - 1, bottom - 1], PANEL);

    let Some(c) = citizen else {
        w.word(4, 4, b"CITIZEN", CITIZEN_BORDER);
        w.word(42, 4, b"#", LABEL);
        w.number_right(98, 4, (cid.0 & 0xffff_ffff) as u32, VALUE);
        w.cells(3, 12, CELLS_W - 6, 1, DIVIDER);
        w.word(4, 24, b"NO LONGER PRESENT", HAZARD);
        return w.count;
    };

    w.word_clipped(4, 4, c.name.as_bytes(), 12, VALUE);
    w.word(58, 4, b"#", LABEL);
    w.number_right(100, 4, (c.id.0 & 0xffff_ffff) as u32, ACCENT);
    w.word_clipped(4, 12, c.occupation.label(), 10, CITIZEN_BORDER);
    w.word(54, 12, b"AGE", LABEL);
    w.number_right(100, 12, c.age_ticks, VALUE);
    w.cells(3, 19, CELLS_W - 6, 1, DIVIDER);

    // Health, Hunger (satiety inverted visually as fullness), and Energy bars.
    w.word(4, 22, b"HP", LABEL);
    w.bar(16, 22, 28, 4, c.health, MAX_CITIZEN_HEALTH, SAFE);
    w.word(50, 22, b"EN", LABEL);
    w.bar(62, 22, 36, 4, c.energy, MAX_CITIZEN_ENERGY, TOOL_HINT);

    w.word(4, 29, b"HG", LABEL);
    let hunger_col = if c.hunger >= 60 { HAZARD } else { ACCENT };
    w.bar(16, 29, 28, 4, c.hunger, MAX_CITIZEN_HUNGER, hunger_col);
    w.word(50, 29, b"BAG", LABEL);
    if let Some(kind) = c.carry.kind {
        if c.carry.amount > 0 {
            w.word_clipped(65, 29, kind.label(), 4, VALUE);
            w.number_right(100, 29, u32::from(c.carry.amount), VALUE);
        } else {
            w.word(65, 29, b"EMPTY", LABEL);
        }
    } else {
        w.word(65, 29, b"EMPTY", LABEL);
    }

    let mem_label: &[u8] = if c.memories.get(MemoryBank::HazardTile).is_some() {
        b"MEM:HAZ"
    } else if c.memories.get(MemoryBank::FoodSource).is_some() {
        b"MEM:FOOD"
    } else if c.memories.get(MemoryBank::TradeRoute).is_some() {
        b"MEM:TRD"
    } else if c.memories.get(MemoryBank::ResourceSite).is_some() {
        b"MEM:RES"
    } else {
        b"MEM:NONE"
    };
    w.word(4, 37, b"S", LABEL);
    w.number_right(18, 37, c.settlement_id.0, ACCENT);
    w.word(24, 37, b"G", LABEL);
    w.word_clipped(30, 37, c.goal.label(), 8, VALUE);
    w.word(66, 37, mem_label, LABEL);

    w.cells(3, 44, CELLS_W - 6, 1, DIVIDER);
    let mode_label: &[u8] = if civ.neural_enabled { b"LOGOS Q8" } else { b"CONV" };
    w.word(4, 47, mode_label, TOOL_HINT);
    w.word_clipped(46, 47, c.last_intent.label(), 10, SAFE);

    w.count
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::biome_field::Biome;
    use demiurge_core::civilization::surface_access::SingleRegionSurface;
    use demiurge_core::surface_region::SurfaceRegion;
    use demiurge_core::terrain_edits::TerrainEdits;

    #[test]
    fn observatory_fits_all_fold_and_phone_viewports_and_hit_tests_tabs() {
        let mut terrain = TerrainEdits::new(4507);
        terrain.paint((64..=79).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest).unwrap();
        terrain.paint((80..=95).flat_map(|y| (64..=95).map(move |x| (x, y))), Biome::Forest).unwrap();
        let region = SurfaceRegion::new(&terrain, 80, 80).unwrap();
        let surface = SingleRegionSurface::new(4507, &region);
        let mut civ = CivilizationState::new(4507);
        let s1 = civ.found_settlement(&surface, 74, 74, 4).unwrap();
        civ.found_settlement(&surface, 86, 86, 4).unwrap();
        let cid = civ.inhabitants[0].id;

        let mut quads = vec![[0.0f32; 16]; MAX_OBSERVATORY_QUADS];
        for (w, h) in [(288, 220), (288, 640), (320, 240), (588, 1174), (1080, 2340), (2076, 2152)] {
            let toolbar_y = crate::terrain_toolbar::panel_top_y(w, h).unwrap();
            assert!(crate::terrain_toolbar::hit(w, h, w as f32 / 2.0, toolbar_y as f32).is_some());
            for tab in ObservatoryTab::ALL {
                let n = compose_settlement_observatory(w, h, &civ, s1, tab, &mut quads);
                assert!(n > 10 && n <= MAX_OBSERVATORY_QUADS, "{w}x{h} {tab:?}: {n}");
                for q in &quads[..n] {
                    assert!(q[0] >= 0.0 && q[1] >= 0.0 && q[2] <= w as f32 && q[3] <= (toolbar_y - 4) as f32);
                    assert!(q[0] < q[2] && q[1] < q[3]);
                }
            }
            let cn = compose_citizen_observatory(w, h, &civ, cid, Some(&civ.inhabitants[0]), &mut quads);
            assert!(cn > 10 && cn <= MAX_OBSERVATORY_QUADS);
            assert!(quads[..cn].iter().all(|q| q[3] <= (toolbar_y - 4) as f32));
            let miss = compose_citizen_observatory(w, h, &civ, InhabitantId(9999), None, &mut quads);
            assert!(miss > 10 && miss <= MAX_OBSERVATORY_QUADS);
            assert!(quads[..miss].iter().all(|q| q[3] <= (toolbar_y - 4) as f32));

            let center_x = w as f32 / 2.0;
            assert_eq!(hit_settlement_observatory(w, h, center_x, toolbar_y as f32, true), None);
            assert!(!contains_citizen_observatory(w, h, center_x, toolbar_y as f32));
            let l = Layout::new(w, h, SETTLEMENT_H).unwrap();
            assert_eq!(l.scale, match (w, h) {
                (288, 220) | (320, 240) => 1,
                (288, 640) => 2,
                (2076, 2152) => 5,
                _ => l.scale,
            });
            let (nx, ny) = l.pt(90, 6);
            assert_eq!(hit_settlement_observatory(w, h, nx as f32, ny as f32, true), Some(ObservatoryHit::CycleSettlement));
            assert_eq!(hit_settlement_observatory(w, h, nx as f32, ny as f32, false), Some(ObservatoryHit::Dismiss));
            let (tx, ty) = l.pt(32, 16);
            assert_eq!(hit_settlement_observatory(w, h, tx as f32, ty as f32, true), Some(ObservatoryHit::SwitchTab(ObservatoryTab::Econ)));
        }
    }
}
