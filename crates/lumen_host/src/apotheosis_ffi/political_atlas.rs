//! Read-only Atlas view of the exact, loaded simulation claims. The pips
//! identify contact between different polities, not hostility or ownership area.
use super::{ApotheosisSession, DMR3_MAX_FG_QUADS, world_atlas};
use demiurge_core::civilization::ids::{PolityId, SettlementId};
use std::collections::{BTreeMap, BTreeSet};

const MAX_RUNS: usize = 384;
const MAX_PIPS: usize = 64;
const PIN_RESERVE: usize = 72;
type Point = (u16, u16);
type Color = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PoliticalOwner {
    Polity(PolityId),
    Independent(SettlementId),
}
#[derive(Clone, Copy)]
struct Banner {
    owner: PoliticalOwner,
    rgb: [u8; 3],
}
#[derive(Clone, Copy)]
struct Projection {
    origin: [f32; 2],
    size: [f32; 2],
    pitch: f32,
    side: u16,
}
impl Projection {
    fn clip(self, [l, t, r, b]: [f32; 4]) -> Option<[f32; 4]> {
        let [w, h] = self.size;
        let rect = [l.clamp(0.0, w), t.clamp(0.0, h), r.clamp(0.0, w), b.clamp(0.0, h)];
        (rect[2] > rect[0] && rect[3] > rect[1]).then_some(rect)
    }

    fn screen(self, x: f32, y: f32) -> (f32, f32) {
        (self.origin[0] + x * self.pitch, self.origin[1] + y * self.pitch)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct PoliticalAtlasStats {
    pub claims: usize,
    pub external_contacts: usize,
    pub visible_runs: usize,
    pub contact_pips: usize,
    pub truncated: bool,
}

fn banner_index(s: &ApotheosisSession) -> BTreeMap<SettlementId, Banner> {
    let civ = s.kingdoms.civilization();
    let polities: BTreeMap<_, _> = civ.polities.iter().map(|p| (p.id, p.heraldry.primary_rgb)).collect();
    civ.polis.iter().map(|town| {
        let (owner, rgb) = town.polity_id.and_then(|id| polities.get(&id).map(|rgb| (PoliticalOwner::Polity(id), *rgb)))
            .unwrap_or((PoliticalOwner::Independent(town.id), town.heraldry.primary_rgb));
        (town.id, Banner { owner, rgb })
    }).collect()
}

// Claims arrive in the TerritoryMap's (x,y) ordering. Coalescing is
// vertical, only through contiguous cells of the exact same settlement.
fn draw_plan(
    projection: Projection,
    claims: impl Iterator<Item = (Point, SettlementId)>,
    owner_at: impl Fn(Point) -> Option<SettlementId>,
    banners: &BTreeMap<SettlementId, Banner>,
    budget: usize,
    mut draw: impl FnMut([f32; 4], Color),
) -> PoliticalAtlasStats {
    let mut stats = PoliticalAtlasStats::default();
    let pip_budget = MAX_PIPS.min(budget / 4);
    let run_budget = MAX_RUNS.min(budget.saturating_sub(pip_budget));
    let mut pips = BTreeSet::new();
    let mut run = None::<(u16, u16, u16, SettlementId, [u8; 3])>;
    let mut draw_run = |run: (u16, u16, u16, SettlementId, [u8;3]), stats: &mut PoliticalAtlasStats| {
        let (x, first, last, _, rgb) = run;
        let (l, t) = projection.screen(f32::from(x), f32::from(first));
        let (r, b) = projection.screen(f32::from(x) + 1.0, f32::from(last) + 1.0);
        let Some(rect) = projection.clip([l, t, r, b]) else { return; };
        if stats.visible_runs >= run_budget {
            stats.truncated = true;
            return;
        }
        let [r, g, b] = rgb.map(|v| f32::from(v) / 255.0);
        draw(rect, [r, g, b, if projection.pitch >= 1.0 { 0.42 } else { 0.30 }]);
        stats.visible_runs += 1;
    };
    for ((x, y), sid) in claims {
        if x >= projection.side || y >= projection.side { continue; }
        let Some(banner) = banners.get(&sid) else { continue; };
        stats.claims += 1;
        if let Some((rx, first, last, prior, rgb)) = run
            && rx == x && prior == sid && last.checked_add(1) == Some(y)
        {
            run = Some((x, first, y, sid, rgb));
        } else {
            if let Some(old) = run { draw_run(old, &mut stats); }
            run = Some((x, y, y, sid, banner.rgb));
        }
        // Each E/S edge is visited once, with checked world coordinates.
        let x1 = x.checked_add(1).filter(|&x| x < projection.side);
        let y1 = y.checked_add(1).filter(|&y| y < projection.side);
        for (next, ox, oy) in [(x1.map(|nx| (nx, y)), 1.0, 0.5), (y1.map(|ny| (x, ny)), 0.5, 1.0)] {
            let other = next.and_then(&owner_at).and_then(|id| banners.get(&id));
            if !other.is_some_and(|neighbor| neighbor.owner != banner.owner) { continue; }
            stats.external_contacts += 1;
            let (px, py) = projection.screen(f32::from(x) + ox, f32::from(y) + oy);
            if !(0.0..projection.size[0]).contains(&px) || !(0.0..projection.size[1]).contains(&py) { continue; }
            // One pip per 3px bucket; retain the exact first contact position,
            // never paint the bucket as political ownership.
            let key = ((px / 3.0) as u16, (py / 3.0) as u16);
            let candidate = (key, px.to_bits(), py.to_bits());
            // Ordered keys with a bounded first-contact lookup.
            if pips.range((key, 0, 0)..=(key, u32::MAX, u32::MAX)).next().is_some() { continue; }
            if pips.len() < pip_budget { pips.insert(candidate); } else { stats.truncated = true; }
        }
    }
    if let Some(old) = run { draw_run(old, &mut stats); }
    for (_, x, y) in pips {
        let (x, y) = (f32::from_bits(x), f32::from_bits(y));
        if let Some(rect) = projection.clip([x - 0.85, y - 0.85, x + 0.85, y + 0.85]) {
            draw(rect, [0.97, 0.93, 0.82, 0.86]);
            stats.contact_pips += 1;
        }
    }
    stats
}

fn plan(s: &ApotheosisSession, w: u32, h: u32, budget: usize, draw: impl FnMut([f32; 4], Color)) -> PoliticalAtlasStats {
    if !world_atlas::is_open(s) || !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
        return PoliticalAtlasStats::default();
    }
    let pitch = s.view_pitch(w, h);
    let (x, y) = s.view_center(w, h);
    let size = [w as f32, h as f32];
    let projection = Projection { size, pitch, side: s.world.side(),
        origin: [size[0] * 0.5 - x * pitch, size[1] * 0.5 - y * pitch] };
    let territory = &s.kingdoms.civilization().territory;
    draw_plan(projection, territory.iter().map(|(&tile, claim)| (tile, claim.owner)),
        |(x, y)| territory.owner_at(x, y), &banner_index(s), budget, draw)
}

pub(super) fn emit(s: &ApotheosisSession, w: u32, h: u32, floats: &mut Vec<f32>, flags: &mut Vec<i32>) -> PoliticalAtlasStats {
    if flags.len().checked_mul(16) != Some(floats.len()) { return PoliticalAtlasStats::default(); }
    let budget = DMR3_MAX_FG_QUADS.saturating_sub(flags.len()).saturating_sub(PIN_RESERVE);
    plan(s, w, h, budget, |rect, color| {
        floats.extend_from_slice(&rect);
        floats.extend_from_slice(&[0.0, 0.0, 1.0, 1.0]);
        floats.extend_from_slice(&color);
        floats.extend_from_slice(&color);
        flags.push(0);
    })
}

pub(super) fn summary(s: &ApotheosisSession, w: u32, h: u32) -> String {
    if !world_atlas::is_open(s) { return String::new(); }
    let p = plan(s, w, h, MAX_RUNS + MAX_PIPS, |_, _| {});
    format!("{} claimed tiles · {} cross-polity contact edges · {} map marks{}",
        p.claims, p.external_contacts, p.visible_runs + p.contact_pips,
        if p.truncated { " (display capped)" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use demiurge_core::living_kingdoms::river_scenario;

    fn banners() -> BTreeMap<SettlementId, Banner> {
        [(1, 8, [230, 62, 60]), (2, 8, [230, 62, 60]), (3, 9, [62, 180, 220])]
            .into_iter().map(|(site, polity, rgb)| (SettlementId(site), Banner {
                owner: PoliticalOwner::Polity(PolityId(polity)), rgb,
            })).collect()
    }

    #[test]
    fn exact_runs_leave_holes_and_only_count_cross_polity_cardinal_contacts() {
        let tiles: BTreeMap<_, _> = [
            ((0, 0), 1), ((0, 1), 1), ((0, 3), 1),
            ((1, 1), 2), ((1, 2), 3), ((2, 3), 3),
        ].into_iter().map(|(p, id)| (p, SettlementId(id))).collect();
        let mut entries = Vec::new();
        let p = Projection { side: 256, origin: [0.0, 0.0], size: [20.0, 20.0], pitch: 4.0 };
        let stats = draw_plan(p, tiles.iter().map(|(&a, &b)| (a, b)), |t| tiles.get(&t).copied(),
            &banners(), 100, |rect, color| entries.push((rect, color)));
        assert_eq!(stats, PoliticalAtlasStats { claims: 6, external_contacts: 1,
            visible_runs: 5, contact_pips: 1, truncated: false });
        assert_eq!(entries[0].0, [0.0, 0.0, 4.0, 8.0]);
        assert_eq!(entries[1].0, [0.0, 12.0, 4.0, 16.0]);
        assert_eq!(entries[0].1, entries[2].1); // Two settlements of the same polity.
        assert_ne!(entries[2].1, entries[3].1);
    }

    #[test]
    fn titanic_sparse_and_budgeted_edges_never_wrap_or_fill_a_mixed_screen_bin() {
        let tiles: BTreeMap<_, _> = [
            ((0, 4), 1), ((8190, 4), 1), ((8191, 4), 3), ((8191, 5), 3),
        ].into_iter().map(|(p, id)| (p, SettlementId(id))).collect();
        let p = Projection { side: 8192, origin: [0.0, 0.0], size: [1024.0, 1024.0], pitch: 0.125 };
        let run = |budget| {
            let mut entries = Vec::new();
            let stats = draw_plan(p, tiles.iter().map(|(&a, &b)| (a, b)), |t| tiles.get(&t).copied(),
                &banners(), budget, |rect, _| entries.push(rect));
            (stats, entries)
        };
        let (all, entries) = run(MAX_RUNS + MAX_PIPS);
        assert_eq!(all, PoliticalAtlasStats { claims: 4, external_contacts: 1,
            visible_runs: 3, contact_pips: 1, truncated: false });
        assert_eq!(entries[1][2] - entries[1][0], 0.125);
        assert_eq!(entries[1][2], entries[2][0]);
        assert_eq!(entries[2][2], 1024.0);
        let (capped, entries) = run(1);
        assert_eq!((capped.claims, capped.external_contacts, capped.truncated), (4, 1, true));
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn actual_river_realm_uses_current_territory_and_leaves_save_and_pins_unchanged() {
        let (world, kingdoms) = river_scenario::build().unwrap();
        let mut s = ApotheosisSession::new(world.settings.clone()).unwrap();
        s.world = world;
        s.kingdoms = kingdoms;
        s.kingdoms.refresh_territory(&s.world);
        let expected = s.kingdoms.civilization().territory.len();
        assert!(expected > 0);
        let before = s.snapshot().unwrap();
        assert!(world_atlas::toggle(&mut s));
        let places = world_atlas::snapshot(&s);
        let mut floats = Vec::new();
        let mut flags = Vec::new();
        let stats = emit(&s, 2076, 2152, &mut floats, &mut flags);
        assert_eq!(stats.claims, expected);
        assert!(!flags.is_empty());
        assert!(flags.len() <= MAX_RUNS + MAX_PIPS);
        assert!(summary(&s, 2076, 2152).starts_with(&format!("{expected} claimed tiles")));
        let mut tight_flags = vec![0; DMR3_MAX_FG_QUADS - PIN_RESERVE + 1];
        let mut tight_floats = vec![0.0; tight_flags.len() * 16];
        let tight = emit(&s, 2076, 2152, &mut tight_floats, &mut tight_flags);
        assert_eq!((tight.visible_runs, tight.contact_pips, tight.truncated), (0, 0, true));
        assert_eq!(world_atlas::snapshot(&s), places);
        assert_eq!(s.snapshot().unwrap(), before);
    }
}
