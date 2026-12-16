//! The writer's clock (`specs/001-entries` FR-007 to FR-009; research R5): the time a write is stamped
//! with, when the copy has one, and the time against which an entry's stamp is held to the future
//! bound. merkv never reads a clock to decide which of two entries wins.

use std::time::{SystemTime, UNIX_EPOCH};

/// 2026-01-01T00:00:00Z in microseconds since 1970: below it, a system clock is taken as unset.
const SET_FROM: u64 = 1_767_225_600_000_000;

/// A source of the time, in microseconds since 1970, or none when the copy does not know it.
pub trait Clock: Send + Sync + 'static {
    /// The time now, or none: a copy with no time stamps from its own clock alone and holds no entry
    /// to the future bound.
    fn now(&self) -> Option<u64>;
}

/// The system's clock, which gives none for a time before 2026-01-01: a board with no clock of its
/// own starts near 1970 until it is set, and a time that low is no time. An application whose clock
/// knows when it is synchronised plugs in its own instead.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    /// Reads the system's clock, and gives none while it is before 2026.
    fn now(&self) -> Option<u64> {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let micros = u64::try_from(since.as_micros()).ok()?;
        (micros >= SET_FROM).then_some(micros)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test machine's clock is set, so the system clock gives a time after 2026.
    #[test]
    fn the_system_clock_gives_a_set_time() {
        assert!(SystemClock.now().is_some_and(|now| now >= SET_FROM));
    }
}
