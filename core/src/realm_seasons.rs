//! Pure realm calendar. All time comes from the authoritative world tick.
pub const SEASON_TICKS: u64 = 96;
const LEGACY_PHASE_TICKS: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    LegacyCool,
    LegacyWarm,
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LegacyCool => "Cool phase",
            Self::LegacyWarm => "Warm phase",
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Autumn => "Autumn",
            Self::Winter => "Winter",
        }
    }

    pub const fn temperature_shift(self) -> i16 {
        match self {
            Self::LegacyCool => -6,
            Self::LegacyWarm => 6,
            Self::Spring => 2,
            Self::Summer => 12,
            Self::Autumn => -3,
            Self::Winter => -18,
        }
    }

    pub const fn uses_farm_calendar(self) -> bool {
        !matches!(self, Self::LegacyCool | Self::LegacyWarm)
    }

    /// Operational farms keep ripe crops during winter but do not advance growth.
    pub const fn farm_growth_interval(self) -> Option<u64> {
        match self {
            Self::Summer => Some(4),
            Self::Autumn => Some(10),
            Self::Winter => None,
            _ => Some(6),
        }
    }

    pub const fn wetland_renewal_interval(self) -> Option<u64> {
        match self {
            Self::Winter => None,
            Self::Autumn => Some(16),
            _ => Some(8),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeasonState {
    pub season: Season,
    /// Realm age in completed years plus one. Manual season turns never
    /// advance or rewind this age, even when they cross a calendar wrap.
    pub year: u64,
    pub remaining_ticks: u16,
}

pub const fn season_at(tick: u64, code: u8) -> Option<SeasonState> {
    if code < 2 {
        let warm = (tick / LEGACY_PHASE_TICKS + code as u64) % 2 != 0;
        return Some(SeasonState {
            season: if warm { Season::LegacyWarm } else { Season::LegacyCool },
            year: tick / (LEGACY_PHASE_TICKS * 2) + 1,
            remaining_ticks: (LEGACY_PHASE_TICKS - tick % LEGACY_PHASE_TICKS) as u16,
        });
    }
    if code > 5 { return None; }
    let season = match (tick / SEASON_TICKS + (code - 2) as u64) % 4 {
        0 => Season::Spring,
        1 => Season::Summer,
        2 => Season::Autumn,
        _ => Season::Winter,
    };
    Some(SeasonState {
        season,
        year: tick / (4 * SEASON_TICKS) + 1,
        remaining_ticks: (SEASON_TICKS - tick % SEASON_TICKS) as u16,
    })
}

/// Advance one quarter at the current phase progress. Explicitly turning a
/// legacy season enters calendar mode: prior warm → autumn, cool → spring.
pub const fn turn_season(tick: u64, code: u8) -> Option<u8> {
    if code >= 2 && code <= 5 { return Some(2 + (code - 1) % 4); }
    let Some(state) = season_at(tick, code) else { return None; };
    let desired = match state.season { Season::LegacyWarm => 2, _ => 0 };
    let quarter = (tick / SEASON_TICKS % 4) as u8;
    Some(2 + (desired + 4 - quarter) % 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries_manual_wrap_and_legacy_temperature_are_exact() {
        for (i,s) in [Season::Spring,Season::Summer,Season::Autumn,Season::Winter].into_iter().enumerate() {
            let start = i as u64 * SEASON_TICKS;
            assert_eq!(season_at(start,2).unwrap().season,s);
            assert_eq!(season_at(start+95,2).unwrap().remaining_ticks,1);
        }
        assert_eq!(season_at(384,2),Some(SeasonState {season:Season::Spring,year:2,remaining_ticks:96}));
        let phase=284;
        let mut code=2;
        for wanted in [Season::Winter,Season::Spring,Season::Summer,Season::Autumn] {
            code=turn_season(phase,code).unwrap();
            let state=season_at(phase,code).unwrap();
            assert_eq!(state.season,wanted);
            assert_eq!((state.year,state.remaining_ticks),(1,4));
        }
        for tick in [0,119,120,239,240,u64::MAX] {
            for code in 0..=1 {
                let expected=((tick/120+u64::from(code))%2) as i16*12-6;
                assert_eq!(season_at(tick,code).unwrap().season.temperature_shift(),expected);
                let turned=season_at(tick,turn_season(tick,code).unwrap()).unwrap().season;
                assert_eq!(turned,if expected == 6 {Season::Autumn} else {Season::Spring});
            }
            assert!(season_at(tick,6).is_none() && turn_season(tick,99).is_none());
        }
    }
}
