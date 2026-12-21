//! The left encoder over a list (journal/D-069): round
//! when the list is on one screen, scrolling or not, stopping at either end
//! when the screen shows it a page at a time, so that a detent past the
//! last page never swaps the whole screen for the first; stopping too for
//! a view it scrolls without picking a line (`REPLACE`'s links), and for a
//! list of names the right encoder steps through (`ENC CHORD`).

/// What a detent past either end of a list does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    /// Back to the other end: the whole list is on one screen.
    Round,
    /// Nothing: the list spans pages, or is a view scrolled.
    Stop,
}

/// A list the left encoder walks: its length and what its ends do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Walk {
    /// Lines in the list.
    len: usize,
    /// What a detent past either end does.
    ends: Ends,
}

impl Walk {
    /// A list on one screen, all of it in view or scrolling under a title:
    /// it goes round.
    #[must_use]
    pub const fn round(len: usize) -> Self {
        Self {
            len,
            ends: Ends::Round,
        }
    }

    /// A view the left encoder scrolls, picking no line (`REPLACE`'s links),
    /// or a list of names the right encoder steps through: it stops at
    /// either end, since going round would swap what is in view for the
    /// first, with no highlight to follow, and a fast turn would land
    /// anywhere.
    #[must_use]
    pub const fn stopping(len: usize) -> Self {
        Self {
            len,
            ends: Ends::Stop,
        }
    }

    /// A list the screen shows `pages` at a time: round on one page,
    /// stopping at either end across more.
    #[must_use]
    pub const fn paged(len: usize, pages: usize) -> Self {
        Self {
            len,
            ends: if pages > 1 { Ends::Stop } else { Ends::Round },
        }
    }

    /// The line `detents` from `at`, an `at` past the end counting as the
    /// last line; the first of an empty list.
    #[must_use]
    pub fn moved(self, at: usize, detents: i32) -> usize {
        let Ok(len) = i32::try_from(self.len) else {
            return at;
        };
        if len == 0 {
            return 0;
        }
        let at = i32::try_from(at).unwrap_or(0).min(len - 1);
        let to = match self.ends {
            Ends::Round => at.saturating_add(detents).rem_euclid(len),
            Ends::Stop => at.saturating_add(detents).clamp(0, len - 1),
        };
        usize::try_from(to).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::Walk;

    #[test]
    fn a_list_on_one_screen_goes_round() {
        let walk = Walk::round(5);
        assert_eq!(walk.moved(0, -1), 4);
        assert_eq!(walk.moved(4, 1), 0);
        assert_eq!(walk.moved(3, 7), 0);
        assert_eq!(Walk::paged(4, 1).moved(0, -1), 3, "a single page");
    }

    #[test]
    fn a_paged_list_stops_at_either_end() {
        let walk = Walk::paged(9, 3);
        assert_eq!(walk.moved(0, -1), 0);
        assert_eq!(walk.moved(8, 1), 8);
        assert_eq!(walk.moved(2, 100), 8);
        assert_eq!(walk.moved(6, -100), 0);
        assert_eq!(walk.moved(3, 2), 5);
    }

    #[test]
    fn a_view_stops_at_either_end() {
        let walk = Walk::stopping(3);
        assert_eq!(walk.moved(0, -1), 0);
        assert_eq!(walk.moved(2, 1), 2);
        assert_eq!(walk.moved(1, 1), 2);
        assert_eq!(walk.moved(5, -1), 1, "from the last row, rows having gone");
    }

    #[test]
    fn an_empty_list_stays_on_its_first_line() {
        assert_eq!(Walk::round(0).moved(0, 3), 0);
        assert_eq!(Walk::paged(0, 2).moved(0, -3), 0);
    }

    #[test]
    fn a_line_past_the_end_comes_back_into_the_list() {
        assert_eq!(Walk::paged(4, 2).moved(9, 0), 3);
        assert_eq!(Walk::round(4).moved(9, 1), 0);
    }
}
