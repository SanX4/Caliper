//! Notices that the timer runs while nobody is at the computer.

use std::time::Duration;

/// How often to look for somebody coming back.
const LOOK: Duration = Duration::from_secs(10);
/// After a longer gap the computer slept, and that time was not booked.
const SLEPT_MS: i64 = 150_000;

/// Time the timer ran with nobody there.
#[derive(Debug, Default)]
pub struct Idle {
    away_ms: Option<i64>,
    seen_ms: i64,
}

impl Idle {
    /// `untouched_ms`: since the last key or mouse movement. Returns how soon to
    /// look again and, once somebody is back, how long they were away.
    pub fn look(&mut self, now_ms: i64, untouched_ms: i64, limit_ms: i64) -> (Duration, Option<i64>) {
        let gap = now_ms - std::mem::replace(&mut self.seen_ms, now_ms);
        let limit = Duration::from_millis((limit_ms - untouched_ms).max(1000) as u64);
        match (untouched_ms >= limit_ms, &mut self.away_ms) {
            (true, None) => {
                self.away_ms = Some(untouched_ms.min(limit_ms + LOOK.as_millis() as i64));
                (LOOK, None)
            }
            (true, Some(away)) => {
                if gap <= SLEPT_MS {
                    *away += gap;
                }
                (LOOK, None)
            }
            (false, away) => (limit, away.take()),
        }
    }

    pub fn forget(&mut self) {
        self.away_ms = None;
    }
}

/// Since the last key or mouse movement, anywhere in Windows.
pub fn untouched_ms() -> i64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dwTime) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MIN: i64 = 60_000;

    #[test]
    fn time_away_is_measured() {
        let mut idle = Idle::default();
        assert_eq!(idle.look(0, 0, 5 * MIN), (Duration::from_secs(300), None));
        assert_eq!(idle.look(5 * MIN, 5 * MIN, 5 * MIN), (LOOK, None));
        for i in 1..=60 {
            assert_eq!(idle.look(5 * MIN + i * 10_000, 5 * MIN + i * 10_000, 5 * MIN).1, None);
        }
        // Back after 15 minutes.
        assert_eq!(idle.look(15 * MIN + 10_000, 200, 5 * MIN).1, Some(15 * MIN));
        assert_eq!(idle.look(16 * MIN, 0, 5 * MIN).1, None);
    }

    #[test]
    fn sleep_does_not_count() {
        let mut idle = Idle::default();
        idle.look(0, 5 * MIN, 5 * MIN);
        idle.look(120 * MIN, 125 * MIN, 5 * MIN);
        assert_eq!(idle.look(121 * MIN, 0, 5 * MIN).1, Some(5 * MIN));
    }
}
