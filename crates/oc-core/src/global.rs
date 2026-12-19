//! The global settings page (journal/D-054): what belongs to the module, not
//! to an applet. Opened by a long press of `down`, closed the same way or by
//! the menu chord, like the routing page by `up`.
//!
//! A screen of the engine that owns the display without owning the outputs:
//! every applet keeps running behind it. The left encoder picks a line, going
//! round, and the right one's click acts on it: on `CLOCK & SHARED PARAMETERS`, the first
//! because it is used often, opens the shared sources
//! (journal/D-new-shared-sources), on `PATCH SAVE/LOAD` the module's patches
//! (journal/D-060), on `PATCH RESET`, clicked twice, empties every slot
//! (revision of 2026-12-06), on `SETUP` opens the system
//! settings, which left the app menu for this page, on `CALIBRATE` the
//! calibration wizard, which left `SETUP` for it (revision of 2026-12-05),
//! on `SCREENSAVER` starts the screensaver (journal/D-070),
//! on `EXIT` closes the page, quicker than a long `down`; so does the left
//! encoder's click, wherever it is (journal/D-new-encoder-switches).

use crate::buttons::ButtonEvents;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, draw_title, row_highlight, scroll_track};
use crate::gfx::{Ink, Point};
use crate::platform::Button;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// Title, at the left of the top row.
const TITLE: &str = "GLOBAL";

/// Where a line's name starts, right of the scroll track: a pixel nearer than
/// on the engine's other pages, for the longest name to end on the screen's last column.
const TEXT_INSET: i32 = LIST_LEFT + 1;

/// One line of the page, top to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalLine {
    /// Opens the shared sources, the module's clock among them
    /// (journal/D-new-shared-sources).
    Shared,
    /// Opens the patch page (journal/D-060).
    Patches,
    /// Puts the module back as it starts without a patch, after `SURE?`
    /// (journal/D-060, revision of 2026-12-05).
    Reset,
    /// Opens the system settings (journal/D-026), the trigger delay among
    /// them (journal/D-053).
    Setup,
    /// Opens the calibration wizard (journal/D-027).
    Calibrate,
    /// Starts the screensaver (journal/D-070).
    Screensaver,
    /// Closes the page, back to the applet.
    Exit,
}

impl GlobalLine {
    /// Every line, in screen order.
    pub const ALL: [Self; 7] = [
        Self::Shared,
        Self::Patches,
        Self::Reset,
        Self::Setup,
        Self::Calibrate,
        Self::Screensaver,
        Self::Exit,
    ];

    /// Its name on the page.
    const fn label(self) -> &'static str {
        match self {
            Self::Shared => "CLOCK & SHARED PARAMETERS",
            Self::Patches => "PATCH SAVE/LOAD",
            Self::Reset => "PATCH RESET",
            Self::Setup => "SETUP",
            Self::Calibrate => "CALIBRATE",
            Self::Screensaver => "SCREENSAVER",
            Self::Exit => "EXIT",
        }
    }
}

/// What the page asks the engine to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalOutcome {
    /// `CLOCK & SHARED PARAMETERS` was clicked: open the shared sources.
    OpenShared,
    /// `PATCH SAVE/LOAD` was clicked: open the patch page.
    OpenPatches,
    /// `PATCH RESET` was clicked twice: empty every slot (journal/D-060,
    /// revision of 2026-12-06).
    ResetPatch,
    /// `SETUP` was clicked: open the system settings.
    OpenSetup,
    /// `CALIBRATE` was clicked: open the calibration wizard.
    OpenCalibration,
    /// `SCREENSAVER` was clicked: start the screensaver.
    StartScreensaver,
    /// `EXIT` was clicked, or the page left: back to the applet.
    Exit,
}

/// The global settings page.
#[derive(Debug, Clone, Copy, Default)]
pub struct GlobalPage {
    cursor: usize,
    /// Whether `PATCH RESET` waits for its second click.
    armed: bool,
}

impl GlobalPage {
    /// A page with its first line picked.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cursor: 0,
            armed: false,
        }
    }

    /// Opens on the first line.
    pub const fn open(&mut self) {
        self.cursor = 0;
        self.armed = false;
    }

    /// Whether `PATCH RESET` waits for its second click.
    #[must_use]
    pub const fn armed(&self) -> bool {
        self.armed
    }

    /// The line picked.
    #[must_use]
    pub const fn line(&self) -> GlobalLine {
        GlobalLine::ALL[self.cursor]
    }

    /// Feeds one tick of panel input: the left encoder picks a line, its
    /// click leaves, the right one's acts on the line. `PATCH RESET` asks first, as the patch
    /// page's `DEL` does: a turn of either encoder thinks better of it.
    pub fn update(&mut self, buttons: &ButtonEvents, deltas: [i8; 2]) -> Option<GlobalOutcome> {
        if deltas != [0, 0] {
            self.armed = false;
        }
        // On one screen: round, `EXIT` a detent back from the first line
        // (journal/D-069).
        self.cursor = Walk::round(GlobalLine::ALL.len()).moved(self.cursor, i32::from(deltas[0]));
        if buttons.pressed(Button::LeftEncoder) {
            return Some(GlobalOutcome::Exit);
        }
        if !buttons.pressed(Button::RightEncoder) {
            return None;
        }
        match self.line() {
            GlobalLine::Patches => Some(GlobalOutcome::OpenPatches),
            GlobalLine::Reset if !self.armed => {
                self.armed = true;
                None
            }
            GlobalLine::Reset => {
                self.armed = false;
                Some(GlobalOutcome::ResetPatch)
            }
            GlobalLine::Shared => Some(GlobalOutcome::OpenShared),
            GlobalLine::Setup => Some(GlobalOutcome::OpenSetup),
            GlobalLine::Calibrate => Some(GlobalOutcome::OpenCalibration),
            GlobalLine::Screensaver => Some(GlobalOutcome::StartScreensaver),
            GlobalLine::Exit => Some(GlobalOutcome::Exit),
        }
    }

    /// Draws the title and a line per entry, the one picked in inverse
    /// video.
    pub fn render(&self, frame: &mut FrameBuffer) {
        frame.clear();
        draw_title(frame, TITLE);
        let lines = i32::try_from(GlobalLine::ALL.len()).unwrap_or(1);
        scroll_track(frame, 0, ROW_HEIGHT, SCROLL_WIDTH, lines * ROW_HEIGHT);
        for (row, (index, line)) in (1..).zip(GlobalLine::ALL.into_iter().enumerate()) {
            let top = row * ROW_HEIGHT;
            let picked = index == self.cursor;
            if picked {
                row_highlight(frame, top, ROW_HEIGHT, Ink::Lit);
            }
            let style = if picked {
                TextStyle::dark(&FONT_5X8)
            } else {
                TextStyle::lit(&FONT_5X8)
            };
            text::draw(
                frame,
                line.label(),
                Point::new(TEXT_INSET, top),
                style.proportional(),
            );
            if picked && self.armed {
                text::draw(
                    frame,
                    "SURE?",
                    Point::new(WIDTH_I32 - 2, top),
                    style.aligned(Alignment::Right),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GlobalLine, GlobalOutcome, GlobalPage, TEXT_INSET};
    use crate::buttons::ButtonEvents;
    use crate::framebuffer::{FrameBuffer, WIDTH_I32};
    use crate::text::fonts::FONT_5X8;

    #[test]
    fn the_left_encoder_goes_round_the_page() {
        let mut page = GlobalPage::new();
        assert_eq!(page.update(&ButtonEvents::default(), [-1, 2]), None);
        assert_eq!(
            page.line(),
            GlobalLine::Exit,
            "back from the first, the last"
        );
        page.update(&ButtonEvents::default(), [1, 0]);
        assert_eq!(page.line(), GlobalLine::Shared, "past the last, the first");
        page.update(&ButtonEvents::default(), [8, 0]);
        assert_eq!(page.line(), GlobalLine::Patches, "round once more");
    }

    #[test]
    fn patch_reset_asks_first_and_a_turn_thinks_better_of_it() {
        let click = crate::testing::press(crate::platform::Button::RightEncoder);
        let mut page = GlobalPage::new();
        page.update(&ButtonEvents::default(), [2, 0]);
        assert_eq!(page.line(), GlobalLine::Reset);
        assert_eq!(page.update(&click, [0, 0]), None);
        assert!(page.armed(), "SURE?");
        page.update(&ButtonEvents::default(), [0, 1]);
        assert!(!page.armed());
        assert_eq!(page.update(&click, [0, 0]), None);
        assert_eq!(page.update(&click, [0, 0]), Some(GlobalOutcome::ResetPatch));
        let mut frame = FrameBuffer::new();
        page.update(&click, [0, 0]);
        page.render(&mut frame);
        assert!(frame.lit_pixels() > 0);
    }

    #[test]
    fn the_right_switch_opens_and_the_left_one_leaves() {
        use crate::platform::Button;
        let mut page = GlobalPage::new();
        assert_eq!(
            page.update(&crate::testing::press(Button::RightEncoder), [0, 0]),
            Some(GlobalOutcome::OpenShared),
            "the sources, used often, are the first"
        );
        assert_eq!(
            page.update(&crate::testing::press(Button::LeftEncoder), [0, 0]),
            Some(GlobalOutcome::Exit),
            "from any line"
        );
        page.update(&ButtonEvents::default(), [-1, 0]);
        assert_eq!(
            page.line(),
            GlobalLine::Exit,
            "a detent back from the first"
        );
        assert_eq!(
            page.update(&crate::testing::press(Button::RightEncoder), [0, 0]),
            Some(GlobalOutcome::Exit)
        );
    }

    #[test]
    fn screensaver_starts_on_a_click() {
        let mut page = GlobalPage::new();
        page.update(&ButtonEvents::default(), [-2, 0]);
        assert_eq!(page.line(), GlobalLine::Screensaver, "just above EXIT");
        assert_eq!(
            page.update(
                &crate::testing::press(crate::platform::Button::RightEncoder),
                [0, 0]
            ),
            Some(GlobalOutcome::StartScreensaver)
        );
    }

    #[test]
    fn the_page_draws() {
        let mut frame = FrameBuffer::new();
        GlobalPage::new().render(&mut frame);
        assert!(frame.lit_pixels() > 0);
    }

    #[test]
    fn every_name_fits_the_screen() {
        for line in GlobalLine::ALL {
            let end = TEXT_INSET + FONT_5X8.proportional_width_of(line.label());
            assert!(end <= WIDTH_I32, "{} ends at {end}", line.label());
        }
    }
}
