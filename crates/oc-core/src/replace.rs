//! The page `REPLACE` (journal/D-048, revision R5): opened by the
//! menu's click when the applet picked would replace one whose slot has
//! links, before anything is replaced. It lists the links, grouped by the
//! other instance, and offers three choices: `KEEP` replaces the applet and
//! leaves the others reading the slot, `UNPLUG` replaces it and unplugs
//! them, `CANCEL` changes nothing.
//!
//! Like the menu, a screen of the engine that owns the display without
//! owning the outputs: every applet keeps running behind it. The left
//! encoder scrolls the list, the right one picks a choice, stopping at the
//! ends, and its click confirms it, as it confirmed the menu's entry; the
//! left one's click cancels, as the menu chord does
//! (journal/D-new-encoder-switches).

use core::fmt::Write as _;

use crate::apps::{AppHost, AppId, Other, Wire};
use crate::buttons::ButtonEvents;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, draw_title, scroll_track, scroll_window};
use crate::gfx::{Ink, Point, fill_rect};
use crate::platform::Button;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// First screen row of the list, right under the title.
const FIRST_ROW: i32 = 1;

/// Rows of the list: what the hint and the choices leave.
const LIST_ROWS: usize = 5;

/// The row of the hint, which says what the choice picked does.
const HINT_ROW: i32 = 6;

/// The row of the choices, the last.
const CHOICE_ROW: i32 = 7;

/// Where an instance's row starts, right of the scroll bar.
const TEXT_INSET: i32 = LIST_LEFT + 2;

/// What the top right corner says, in inverse video: why the page is up.
const BADGE: &str = "LINKED";

/// The space either side of the badge's text, inside its band.
const BADGE_PAD: i32 = 1;

/// The gap between a link's columns, in pixels.
const COLUMN_GAP: i32 = 4;

/// The arrow between a link's ends.
const ARROW_WIDTH: i32 = 10;

/// The width of a choice's cell: a third of the screen.
const CELL: i32 = WIDTH_I32 / 3;

/// What the page may do, left to right on its last row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Replace the applet; the others' links to the slot stay, and read the
    /// new applet's ports of the same rank.
    Keep,
    /// Replace the applet and unplug the others' links to the slot.
    Unplug,
    /// Replace nothing.
    Cancel,
}

impl Choice {
    /// Every choice, in screen order.
    pub const ALL: [Self; 3] = [Self::Keep, Self::Unplug, Self::Cancel];

    /// Its name on the page.
    const fn label(self) -> &'static str {
        match self {
            Self::Keep => "KEEP",
            Self::Unplug => "UNPLUG",
            Self::Cancel => "CANCEL",
        }
    }

    /// What it does, on the row above the choices, `read` whether another
    /// instance reads the slot. The links the applet reads itself go with
    /// it whatever the choice: when nothing reads it, `KEEP` and `UNPLUG`
    /// do the same, and say so.
    const fn hint(self, read: bool) -> &'static str {
        match (self, read) {
            (Self::Keep, true) => "LINKS TO IT KEPT",
            (Self::Unplug, true) => "LINKS TO IT UNPLUGGED",
            (Self::Keep | Self::Unplug, false) => "ITS INPUTS GO WITH IT",
            (Self::Cancel, _) => "NOTHING CHANGES",
        }
    }

    /// Its place on the row.
    const fn index(self) -> usize {
        match self {
            Self::Keep => 0,
            Self::Unplug => 1,
            Self::Cancel => 2,
        }
    }
}

/// One row of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    /// The other end of the links below: an instance, or a shared source.
    Other(Other),
    /// A link to it.
    Wire(Wire),
}

/// The rows the slot at `position` lists: each other instance, or shared
/// source, it has a link with, then those links. [`AppHost::wires`] gives
/// them one other at a time.
fn rows(host: &AppHost, position: usize) -> impl Iterator<Item = Row> + '_ {
    let mut last = None;
    host.wires(position).flat_map(move |wire| {
        let header = (last != Some(wire.other)).then_some(Row::Other(wire.other));
        last = Some(wire.other);
        header.into_iter().chain(core::iter::once(Row::Wire(wire)))
    })
}

/// The page `REPLACE`.
#[derive(Debug, Clone, Copy)]
pub struct ReplacePage {
    /// The applet the menu picked.
    target: AppId,
    choice: Choice,
    /// The first row of the list shown.
    first: usize,
}

impl Default for ReplacePage {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplacePage {
    /// A page for nothing yet, `CANCEL` picked.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            target: AppId::Nothing,
            choice: Choice::Cancel,
            first: 0,
        }
    }

    /// Opens on the top of the list for `target`, with `CANCEL` picked: the
    /// click that opened the page was the menu's, and a second by habit
    /// must change nothing.
    pub const fn open(&mut self, target: AppId) {
        *self = Self {
            target,
            choice: Choice::Cancel,
            first: 0,
        };
    }

    /// The applet the menu picked.
    #[must_use]
    pub const fn target(&self) -> AppId {
        self.target
    }

    /// The choice picked.
    #[must_use]
    pub const fn choice(&self) -> Choice {
        self.choice
    }

    /// Feeds one tick of panel input for the slot with the focus of `host`:
    /// the left encoder scrolls, the right one picks, stopping at the ends,
    /// and its click confirms the choice picked; the left one's is `CANCEL`.
    pub fn update(
        &mut self,
        buttons: &ButtonEvents,
        deltas: [i8; 2],
        host: &AppHost,
    ) -> Option<Choice> {
        // The first row shown, `0..=last`: a view, stopping at the ends
        // (journal/D-069).
        let last = rows(host, host.focus()).count().saturating_sub(LIST_ROWS);
        self.first = Walk::stopping(last + 1).moved(self.first, i32::from(deltas[0]));
        self.choice = Choice::ALL[step(self.choice.index(), deltas[1], Choice::ALL.len() - 1)];
        if buttons.pressed(Button::LeftEncoder) {
            return Some(Choice::Cancel);
        }
        buttons.pressed(Button::RightEncoder).then_some(self.choice)
    }

    /// Draws the title, the links of the slot with the focus of `host`, the
    /// hint and the choices.
    pub fn render(&self, frame: &mut FrameBuffer, host: &AppHost) {
        frame.clear();
        let position = host.focus();
        draw_title(frame, title(host.current(), self.target).as_str());
        let badge = badge_left();
        fill_rect(frame, badge, 0, WIDTH_I32 - badge, ROW_HEIGHT, Ink::Lit);
        text::draw(
            frame,
            BADGE,
            Point::new(badge + BADGE_PAD, 0),
            TextStyle::dark(&FONT_5X8).proportional(),
        );
        self.render_list(frame, host, position);
        text::draw(
            frame,
            self.choice
                .hint(host.wires(position).any(|wire| wire.own.is_port())),
            Point::new(WIDTH_I32 / 2, HINT_ROW * ROW_HEIGHT),
            TextStyle::lit(&FONT_5X8)
                .proportional()
                .aligned(Alignment::Center),
        );
        for (cell, choice) in (0..).zip(Choice::ALL) {
            let left = cell * CELL;
            let top = CHOICE_ROW * ROW_HEIGHT;
            let style = if choice == self.choice {
                fill_rect(frame, left + 1, top, CELL - 2, ROW_HEIGHT, Ink::Lit);
                TextStyle::dark(&FONT_5X8)
            } else {
                TextStyle::lit(&FONT_5X8)
            };
            text::draw(
                frame,
                choice.label(),
                Point::new(left + CELL / 2, top),
                style.proportional().aligned(Alignment::Center),
            );
        }
    }

    /// Draws the list's scroll bar and the rows in view.
    fn render_list(&self, frame: &mut FrameBuffer, host: &AppHost, position: usize) {
        let len = rows(host, position).count();
        let first = self.first.min(len.saturating_sub(LIST_ROWS));
        let height = i32::try_from(LIST_ROWS).unwrap_or(1) * ROW_HEIGHT;
        if len > LIST_ROWS {
            scroll_window(
                frame,
                0,
                FIRST_ROW * ROW_HEIGHT,
                SCROLL_WIDTH,
                height,
                first,
                LIST_ROWS,
                len,
            );
        } else {
            let shown = i32::try_from(len.max(1)).unwrap_or(1);
            scroll_track(
                frame,
                0,
                FIRST_ROW * ROW_HEIGHT,
                SCROLL_WIDTH,
                shown * ROW_HEIGHT,
            );
        }
        // The arrows in one column right of the longest own end, so that
        // every link reads the same way whatever the names.
        let longest = host
            .wires(position)
            .map(|wire| FONT_5X8.proportional_width_of(wire.own.name(host, Other::Slot(position))))
            .max()
            .unwrap_or(0);
        let arrow_column = TEXT_INSET + longest + COLUMN_GAP;
        let theirs_column = arrow_column + ARROW_WIDTH + COLUMN_GAP;
        let style = TextStyle::lit(&FONT_5X8);
        for (row, line) in (FIRST_ROW..).zip(rows(host, position).skip(first).take(LIST_ROWS)) {
            let top = row * ROW_HEIGHT;
            match line {
                // Over the other's ends, so that its name reads with them:
                // `1:ENTROPIC` above `RANDOM`; moved left if it would pass
                // the right edge.
                Row::Other(other) => {
                    let mut name = TextBuf::<16>::new();
                    let _ = match other {
                        Other::Slot(slot) => {
                            let app = host.at(slot).map_or("--", |app| app.name());
                            write!(name, "{}:{app}", slot + 1)
                        }
                        Other::Shared(source) => name.write_str(source.name()),
                    };
                    let width = FONT_5X8.proportional_width_of(name.as_str());
                    let left = theirs_column.min(WIDTH_I32 - width).max(TEXT_INSET);
                    text::draw(
                        frame,
                        name.as_str(),
                        Point::new(left, top),
                        style.proportional(),
                    );
                }
                Row::Wire(wire) => {
                    let arrow = if wire.own.is_port() { "->" } else { "<-" };
                    text::draw(
                        frame,
                        wire.own.name(host, Other::Slot(position)),
                        Point::new(TEXT_INSET, top),
                        style.proportional(),
                    );
                    text::draw(frame, arrow, Point::new(arrow_column, top), style);
                    text::draw(
                        frame,
                        wire.theirs.name(host, wire.other),
                        Point::new(theirs_column, top),
                        style.proportional(),
                    );
                }
            }
        }
    }
}

/// The title: the applet replaced, then the one picked, `RATCHET>TONE`.
fn title(current: AppId, target: AppId) -> TextBuf<32> {
    let mut title = TextBuf::<32>::new();
    let _ = write!(title, "{}>{}", current.name(), target.name());
    title
}

/// Where the badge's band starts: its text and padding from the right edge.
fn badge_left() -> i32 {
    WIDTH_I32 - FONT_5X8.proportional_width_of(BADGE) - 2 * BADGE_PAD
}

/// `index` moved by `delta`, kept between 0 and `last`.
fn step(index: usize, delta: i8, last: usize) -> usize {
    let last = i32::try_from(last).unwrap_or(0);
    let moved = i32::try_from(index).unwrap_or(0) + i32::from(delta);
    usize::try_from(moved.clamp(0, last)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{Choice, LIST_ROWS, ReplacePage, Row, rows};
    use crate::apps::{AppHost, AppId, End, InputSource, Other, Wire};
    use crate::buttons::ButtonEvents;
    use crate::framebuffer::FrameBuffer;
    use crate::platform::Button;

    /// `RATCHET` in slot 0, with the focus, its `BURST` clocking `MELODY`
    /// in slot 1 and `RATCHET` in slot 2, its own `CLOCK` reading slot 1's
    /// `GATE`.
    fn linked() -> AppHost {
        let mut host = AppHost::new();
        host.select(AppId::Ratchet);
        host.select_at(1, AppId::Melody);
        host.select_at(2, AppId::Ratchet);
        let burst = InputSource::Lane { slot: 0, port: 1 };
        host.set_input(1, 0, burst).unwrap();
        host.set_input(2, 0, burst).unwrap();
        host.set_input(0, 0, InputSource::Lane { slot: 1, port: 3 })
            .unwrap();
        host
    }

    #[test]
    fn the_links_are_grouped_by_the_other_instance() {
        let host = linked();
        let wire = |slot, own, theirs| {
            let other = Other::Slot(slot);
            Row::Wire(Wire { other, own, theirs })
        };
        let expected = [
            Row::Other(Other::Slot(1)),
            wire(1, End::Port(1), End::Input(0)),
            wire(1, End::Input(0), End::Port(3)),
            Row::Other(Other::Slot(2)),
            wire(2, End::Port(1), End::Input(0)),
        ];
        assert!(rows(&host, 0).eq(expected));
        assert_eq!(End::Port(1).name(&host, Other::Slot(0)), "BURST");
        assert_eq!(End::Input(0).name(&host, Other::Slot(1)), "CLOCK");
        assert_eq!(End::Port(3).name(&host, Other::Slot(1)), "GATE");
        assert_eq!(
            End::Port(3).name(&host, Other::Slot(0)),
            "--",
            "RATCHET has two"
        );
    }

    #[test]
    fn the_left_encoder_scrolls_within_the_list() {
        let mut host = linked();
        let mut page = ReplacePage::new();
        page.open(AppId::Tone);
        page.update(&ButtonEvents::default(), [9, 0], &host);
        assert_eq!(page.first, 0, "five rows fit: nothing to scroll");
        // `MELODY` in slot 3 too, clocked and reset by `BURST`: eight rows.
        host.select_at(3, AppId::Melody);
        let burst = InputSource::Lane { slot: 0, port: 1 };
        host.set_input(3, 0, burst).unwrap();
        host.set_input(3, 1, burst).unwrap();
        assert_eq!(rows(&host, 0).count(), LIST_ROWS + 3);
        page.update(&ButtonEvents::default(), [9, 0], &host);
        assert_eq!(page.first, 3, "the last row at the bottom");
        page.update(&ButtonEvents::default(), [-1, 0], &host);
        assert_eq!(page.first, 2);
        page.update(&ButtonEvents::default(), [-9, 0], &host);
        assert_eq!(page.first, 0);
    }

    #[test]
    fn the_right_click_confirms_the_choice_picked() {
        let host = linked();
        let mut page = ReplacePage::new();
        page.open(AppId::Tone);
        let click = crate::testing::press(Button::RightEncoder);
        assert_eq!(page.update(&click, [0, 0], &host), Some(Choice::Cancel));
        assert_eq!(page.update(&click, [0, -1], &host), Some(Choice::Unplug));
        assert_eq!(
            page.update(&crate::testing::press(Button::LeftEncoder), [0, -1], &host),
            Some(Choice::Cancel),
            "the left click leaves, whatever is picked"
        );
        assert_eq!(page.choice(), Choice::Keep);
    }

    #[test]
    fn every_title_leaves_room_for_the_badge() {
        use super::{badge_left, title};
        use crate::gfx::controls::TITLE_LEFT;
        use crate::text::fonts::FONT_5X8;
        // The same applet picked again replaces nothing: no page.
        for current in AppId::ALL {
            for target in AppId::ALL.into_iter().filter(|&target| target != current) {
                let width = FONT_5X8.proportional_width_of(title(current, target).as_str());
                assert!(
                    TITLE_LEFT + width < badge_left() - 1,
                    "{current:?} > {target:?}"
                );
            }
        }
    }

    #[test]
    fn the_page_draws_its_rows_and_choices() {
        let host = linked();
        let mut page = ReplacePage::new();
        page.open(AppId::Tone);
        let mut frame = FrameBuffer::new();
        page.render(&mut frame, &host);
        let lit_in = |top: i32| (0..128).any(|x| (top..top + 8).any(|y| frame.pixel(x, y)));
        for row in 0..8 {
            assert!(lit_in(row * 8), "row {row} drawn");
        }
    }
}
