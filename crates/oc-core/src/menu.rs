//! The app picker, opened by holding `up` and `down` together. Its first
//! line, `-`, empties the slot; the system settings left it for the global
//! settings page (journal/D-054).
//!
//! Two columns, each with its scroll bar: the categories on the left half of
//! the screen, the apps of the highlighted one on the right
//! (journal/D-021, revision of 2026-11-26). The left encoder picks the
//! category, the right one the app in it; `up` and `down` step through every
//! entry, category after category, as the single list did; the right
//! encoder's click confirms, the left one's leaves the menu and launches
//! nothing (journal/D-new-encoder-switches).
//!
//! Like [`SplashScreen`](crate::splash::SplashScreen), this is a screen that
//! owns the display without owning the outputs: while it is up the running
//! applet keeps tracking its inputs and driving its jacks, and only the panel
//! and the framebuffer belong to the menu. Nothing here decides *when* the menu
//! opens or closes — that is [`Engine::tick`](crate::Engine)'s job — so this
//! module only knows how to move a highlight and draw two lists.

use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, draw_title, scroll_window};
use crate::gfx::{Ink, Point, fill_rect, hline};

use crate::apps::{AppId, Category};
use crate::buttons::ButtonEvents;
use crate::framebuffer::FrameBuffer;
use crate::framebuffer::{HEIGHT_I32, ROW_HEIGHT, ROWS, WIDTH_I32};
use crate::platform::{Button, ENCODERS};
use crate::text::fonts::{FONT_4X6, FONT_5X8};
use crate::text::{self, TextStyle};
use crate::walk::Walk;

/// Title shown above the lists.
///
/// A fixed string rather than [`crate::BANNER`]: the banner carries the crate
/// version, and this screen has a golden snapshot that should not churn every
/// time the version is bumped.
const TITLE: &str = "SELECT APP";

/// First screen row of the lists, right under the title; past the screen,
/// a list scrolls (journal/D-046).
const FIRST_ROW: i32 = 1;

/// Width of a column: half the screen.
const COLUMN: i32 = WIDTH_I32 / 2;

/// Left edge of the right column, where its scroll bar starts.
const RIGHT_COLUMN: i32 = COLUMN;

/// Width of the left column's highlight, from [`LIST_LEFT`]: it stops a pixel
/// short of the right column's scroll bar, so the two never touch.
const LEFT_HIGHLIGHT: i32 = COLUMN - LIST_LEFT - 1;

/// Width of the right column's highlight, from its [`LIST_LEFT`] to the
/// right edge of the screen.
const RIGHT_HIGHLIGHT: i32 = COLUMN - LIST_LEFT;

/// Horizontal padding of a list entry from its column's edge, so text does
/// not touch the highlight edge.
const TEXT_INSET: i32 = LIST_LEFT + 2;

/// The screen row that describes the highlighted app, the last: the
/// lists stop above it (journal/D-021, revision R7).
const SUMMARY_ROW: i32 = ROWS - 1;

/// Rows of entries between the title and the summary: past that, a list
/// scrolls.
const VISIBLE: usize = (SUMMARY_ROW - FIRST_ROW) as usize;

/// The entries: every app.
const ENTRIES: usize = AppId::ALL.len();

/// How many categories the left column lists.
const CATEGORIES: usize = Category::ALL.len();

/// The entries in the order of the menu: category after category, each
/// listing its apps in the order of [`AppId::ALL`], `-` first, alone in
/// [`Category::Empty`].
const ORDER: [MenuEntry; ENTRIES] = order();

/// Where each category starts in [`ORDER`]; the last element is the end of
/// the last category.
const STARTS: [usize; CATEGORIES + 1] = starts();

/// One line of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEntry {
    /// An applet to run in the place of the one with the focus;
    /// [`AppId::Nothing`] empties its slot (journal/D-046).
    App(AppId),
}

impl MenuEntry {
    /// The entry of rank `index` among the apps: the order the menu sorts
    /// by category.
    const fn declared(index: usize) -> Self {
        Self::App(AppId::ALL[index])
    }

    /// Its label.
    const fn label(self) -> &'static str {
        match self {
            Self::App(id) => id.name(),
        }
    }

    /// The category it is listed under.
    #[must_use]
    pub const fn category(self) -> Category {
        match self {
            Self::App(id) => id.category(),
        }
    }
}

/// Builds [`ORDER`]: a stable sort of the declared entries by category.
const fn order() -> [MenuEntry; ENTRIES] {
    let mut sorted = [MenuEntry::App(AppId::Nothing); ENTRIES];
    let mut filled = 0;
    let mut category = 0;
    while category < CATEGORIES {
        let mut index = 0;
        while index < ENTRIES {
            let entry = MenuEntry::declared(index);
            if entry.category().index() == category {
                sorted[filled] = entry;
                filled += 1;
            }
            index += 1;
        }
        category += 1;
    }
    sorted
}

/// Builds [`STARTS`] from [`ORDER`].
const fn starts() -> [usize; CATEGORIES + 1] {
    let mut starts = [ENTRIES; CATEGORIES + 1];
    let mut category = 0;
    let mut index = 0;
    while category < CATEGORIES {
        starts[category] = index;
        while index < ENTRIES && ORDER[index].category().index() == category {
            index += 1;
        }
        category += 1;
    }
    starts
}

/// Moves `index` by `steps` among `count` places, round: the left encoder's
/// column of categories and the right one's column of apps are each on one
/// screen (journal/D-069), and `up` / `down` go round
/// every entry as they go round the slots.
fn wrap(index: usize, steps: i32, count: usize) -> usize {
    Walk::round(count).moved(index, steps)
}

/// First item shown of a list of `total`, so that `selected` stays on
/// screen.
const fn first_visible(selected: usize, total: usize) -> usize {
    let last_start = total.saturating_sub(VISIBLE);
    let first = selected.saturating_sub(VISIBLE - 1);
    if first < last_start {
        first
    } else {
        last_start
    }
}

/// Draws one column from `x`: its scroll bar, the items in view, the one at
/// `selected` in inverse video over a band `highlight` pixels wide.
fn draw_column(
    frame: &mut FrameBuffer,
    x: i32,
    highlight: i32,
    total: usize,
    selected: usize,
    label: impl Fn(usize) -> &'static str,
) {
    let first = first_visible(selected, total);
    let rows = i32::try_from(VISIBLE).unwrap_or(1);
    scroll_window(
        frame,
        x,
        FIRST_ROW * ROW_HEIGHT,
        SCROLL_WIDTH,
        rows * ROW_HEIGHT,
        first,
        VISIBLE,
        total,
    );
    for (slot, index) in (first..total).take(VISIBLE).enumerate() {
        let top = (FIRST_ROW + i32::try_from(slot).unwrap_or(0)) * ROW_HEIGHT;
        let style = if index == selected {
            fill_rect(frame, x + LIST_LEFT, top, highlight, ROW_HEIGHT, Ink::Lit);
            TextStyle::dark(&FONT_5X8)
        } else {
            TextStyle::lit(&FONT_5X8)
        };
        text::draw(
            frame,
            label(index),
            Point::new(x + TEXT_INSET, top),
            style.proportional(),
        );
    }
}

/// What the menu decided on this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuOutcome {
    /// The highlighted app was confirmed: it takes the place of the one with
    /// the focus.
    Launch(AppId),
    /// The menu was left: nothing changes.
    Close,
}

/// The app picker.
#[derive(Debug, Clone, Copy, Default)]
pub struct Menu {
    /// The highlighted entry, as its place in [`ORDER`]; the highlighted
    /// category is its own.
    selected: usize,
}

impl Menu {
    /// A menu with the first app of the first category highlighted.
    #[must_use]
    pub const fn new() -> Self {
        Self { selected: 0 }
    }

    /// Returns the menu to its initial state.
    pub const fn reset(&mut self) {
        *self = Self::new();
    }

    /// Opens the menu with `current`, the app with the focus, highlighted in
    /// its category.
    pub const fn open(&mut self, current: AppId) {
        let mut index = 0;
        while index < ENTRIES {
            if let MenuEntry::App(id) = ORDER[index]
                && id.index() == current.index()
            {
                self.selected = index;
                return;
            }
            index += 1;
        }
    }

    /// The entry currently highlighted.
    #[must_use]
    pub const fn selected(&self) -> MenuEntry {
        ORDER[self.selected]
    }

    /// The category currently highlighted: that of the entry.
    #[must_use]
    pub const fn category(&self) -> Category {
        self.selected().category()
    }

    /// Moves the highlight through every entry, category after category,
    /// wrapping in both directions: what `up` and `down` do.
    pub fn move_by(&mut self, steps: i32) {
        self.selected = wrap(self.selected, steps, ENTRIES);
    }

    /// Moves to another category, wrapping, and highlights its first entry:
    /// what the left encoder does.
    pub fn move_category(&mut self, steps: i32) {
        if steps == 0 {
            return;
        }
        let category = wrap(self.category().index(), steps, CATEGORIES);
        self.selected = STARTS[category];
    }

    /// Moves the highlight within the category, wrapping at its ends: what
    /// the right encoder does.
    pub fn move_in_category(&mut self, steps: i32) {
        let category = self.category().index();
        let start = STARTS[category];
        let count = STARTS[category + 1] - start;
        self.selected = start + wrap(self.selected - start, steps, count);
    }

    /// Feeds one tick of panel input and reports what was confirmed, if
    /// anything.
    ///
    /// The left encoder picks the category and the right one the app in it,
    /// each column under its own encoder; `up` and `down` step through every
    /// entry. Clockwise moves *down* a list. Pressing the right encoder
    /// confirms, after the detents of the same tick; pressing the left one
    /// leaves.
    pub fn update(
        &mut self,
        buttons: &ButtonEvents,
        encoder_delta: [i8; ENCODERS],
    ) -> Option<MenuOutcome> {
        let [left, right] = encoder_delta;
        self.move_category(i32::from(left));
        self.move_in_category(i32::from(right));
        let mut steps = 0;
        if buttons.pressed(Button::Down) {
            steps += 1;
        }
        if buttons.pressed(Button::Up) {
            steps -= 1;
        }
        self.move_by(steps);

        if buttons.pressed(Button::LeftEncoder) {
            return Some(MenuOutcome::Close);
        }
        if buttons.pressed(Button::RightEncoder) {
            return match self.selected() {
                MenuEntry::App(id) => Some(MenuOutcome::Launch(id)),
            };
        }
        None
    }

    /// Draws the title, the categories on the left half and the entries of
    /// the highlighted one on the right, each list with its scroll bar and
    /// its highlight in inverse video, and on the bottom row, under a rule,
    /// what the highlighted app does.
    pub fn render(&self, frame: &mut FrameBuffer) {
        frame.clear();
        // Right of the column where the engine marks the slots, as on an
        // applet's screen: the mark of the one with the focus says which the
        // app picked replaces.
        draw_title(frame, TITLE);

        // In the small font, under a rule, so that it does not read as one
        // more line of the lists.
        let MenuEntry::App(id) = self.selected();
        hline(frame, 0, SUMMARY_ROW * ROW_HEIGHT, WIDTH_I32, Ink::Lit);
        text::draw(
            frame,
            id.summary(),
            Point::new(LIST_LEFT, HEIGHT_I32 - FONT_4X6.height()),
            TextStyle::lit(&FONT_4X6).proportional(),
        );

        let category = self.category().index();
        draw_column(frame, 0, LEFT_HIGHLIGHT, CATEGORIES, category, |index| {
            Category::ALL[index].name()
        });
        // `-` names itself in the left column: nothing to pick on the right,
        // where a click empties the slot (journal/D-054).
        if self.category() == Category::Empty {
            return;
        }
        let start = STARTS[category];
        draw_column(
            frame,
            RIGHT_COLUMN,
            RIGHT_HIGHLIGHT,
            STARTS[category + 1] - start,
            self.selected - start,
            |index| ORDER[start + index].label(),
        );
    }
}

/// Every category lists something, so that the right column is never empty
/// and [`Menu::move_in_category`] always has an entry to land on.
const _: () = {
    let mut category = 0;
    while category < CATEGORIES {
        assert!(
            STARTS[category] < STARTS[category + 1],
            "every category lists an entry"
        );
        category += 1;
    }
    assert!(STARTS[CATEGORIES] == ENTRIES, "every entry is listed");
};

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use super::{
        COLUMN, FIRST_ROW, LEFT_HIGHLIGHT, LIST_LEFT, Menu, MenuEntry, MenuOutcome, ORDER,
        RIGHT_COLUMN, SUMMARY_ROW,
    };
    use crate::apps::{AppId, Category};
    use crate::buttons::{ButtonEvents, ButtonReader};
    use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
    use crate::gfx::Point;
    use crate::platform::{BUTTONS, Button, ControlEvents, ENCODERS};
    use crate::text::fonts::FONT_4X6;
    use crate::text::{self, TextStyle};

    /// No detent on either encoder.
    const STILL: [i8; ENCODERS] = [0; ENCODERS];

    /// Button events with `button` firing on this tick.
    ///
    /// The encoder switches fire while held and `up`/`down` only on release, so
    /// this drives a whole press through [`ButtonReader`] and hands back the
    /// tick on which the action actually landed.
    fn press(button: Button) -> ButtonEvents {
        let mut reader = ButtonReader::new();
        let mut controls = ControlEvents {
            encoder_delta: [0; ENCODERS],
            button_down: [false; BUTTONS],
        };

        controls.button_down[button.index()] = true;
        for _ in 0..8 {
            let events = reader.update(&controls);
            if events.pressed(button) {
                return events;
            }
        }

        controls.button_down[button.index()] = false;
        for _ in 0..8 {
            let events = reader.update(&controls);
            if events.pressed(button) {
                return events;
            }
        }
        panic!("{button:?} never fired");
    }

    /// Whether any pixel of the band `top..top + ROW_HEIGHT` is lit between
    /// columns `left` and `right` (excluded).
    fn lit(frame: &FrameBuffer, left: i32, right: i32, top: i32) -> bool {
        (left..right).any(|x| (top..top + ROW_HEIGHT).any(|y| frame.pixel(x, y)))
    }

    #[test]
    fn the_order_is_category_after_category() {
        assert!(
            ORDER
                .windows(2)
                .all(|pair| pair[0].category().index() <= pair[1].category().index())
        );
        assert_eq!(ORDER[0], MenuEntry::App(AppId::Nothing), "`-` first");
        assert_eq!(
            ORDER[1],
            MenuEntry::App(AppId::Diagnostic),
            "the boot app first of the apps"
        );
        assert_eq!(ORDER.last(), Some(&MenuEntry::App(AppId::Contour)));
    }

    #[test]
    fn opening_highlights_the_running_app_in_its_category() {
        let mut menu = Menu::new();
        menu.open(AppId::Supersaw);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Supersaw));
        assert_eq!(menu.category(), Category::Sound);
        menu.reset();
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Nothing));
        assert_eq!(menu.category(), Category::Empty);
    }

    #[test]
    fn up_and_down_cross_from_one_category_to_the_next() {
        let mut menu = Menu::new();
        menu.open(AppId::Gfx);
        assert_eq!(menu.update(&press(Button::Down), STILL), None);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Ratchet));
        assert_eq!(menu.category(), Category::Triggers);
        assert_eq!(menu.update(&press(Button::Up), STILL), None);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Gfx));
    }

    #[test]
    fn up_and_down_wrap_around_the_whole_menu() {
        let mut menu = Menu::new();
        let count = i32::try_from(ORDER.len()).unwrap();

        menu.move_by(-1);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Contour), "the last");
        menu.move_by(1);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Nothing), "`-` first");
        menu.move_by(count * 3);
        assert_eq!(
            menu.selected(),
            MenuEntry::App(AppId::Nothing),
            "a full turn comes home"
        );
    }

    #[test]
    fn the_left_encoder_picks_the_category_and_its_first_entry() {
        let mut menu = Menu::new();
        menu.open(AppId::Scope);
        assert_eq!(menu.update(&ButtonEvents::default(), [1, 0]), None);
        assert_eq!(menu.category(), Category::Triggers);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Ratchet));

        menu.update(&ButtonEvents::default(), [2, 0]);
        assert_eq!(menu.category(), Category::Sequence);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Melody));

        menu.update(&ButtonEvents::default(), [1, 0]);
        assert_eq!(menu.category(), Category::Modulation);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Contour));

        menu.update(&ButtonEvents::default(), [1, 0]);
        assert_eq!(menu.category(), Category::Empty, "it wraps to `-`");
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Nothing));
        menu.update(&ButtonEvents::default(), [-1, 0]);
        assert_eq!(menu.category(), Category::Modulation, "both ways");
    }

    #[test]
    fn the_right_encoder_moves_within_the_category_and_wraps_there() {
        let mut menu = Menu::new();
        menu.open(AppId::Diagnostic);
        menu.update(&ButtonEvents::default(), [0, 1]);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Scope));
        menu.update(&ButtonEvents::default(), [0, 2]);
        assert_eq!(
            menu.selected(),
            MenuEntry::App(AppId::Diagnostic),
            "past GFX DEMO, back to the top of TOOLS, not on to RATCHET"
        );
        menu.update(&ButtonEvents::default(), [0, -1]);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Gfx));
    }

    #[test]
    fn the_empty_category_holds_dash_alone() {
        let mut menu = Menu::new();
        menu.update(&ButtonEvents::default(), [0, 3]);
        assert_eq!(menu.category(), Category::Empty);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Nothing), "alone");
        assert_eq!(AppId::Nothing.name(), "-");
    }

    #[test]
    fn the_right_encoder_press_launches_the_highlighted_app() {
        let mut menu = Menu::new();
        menu.open(AppId::Scope);
        assert_eq!(
            menu.update(&press(Button::RightEncoder), STILL),
            Some(MenuOutcome::Launch(AppId::Scope))
        );
    }

    #[test]
    fn the_left_encoder_press_closes_the_menu_and_launches_nothing() {
        let mut menu = Menu::new();
        menu.open(AppId::Scope);
        assert_eq!(
            menu.update(&press(Button::LeftEncoder), STILL),
            Some(MenuOutcome::Close)
        );
    }

    #[test]
    fn moving_and_confirming_in_the_same_tick_launches_what_is_now_highlighted() {
        let mut menu = Menu::new();
        menu.open(AppId::Diagnostic);
        let events = press(Button::RightEncoder);
        assert_eq!(
            menu.update(&events, [1, 1]),
            Some(MenuOutcome::Launch(AppId::Catalyst)),
            "the detents are applied before the press is read: TRIGGERS, then \
             its second entry"
        );
    }

    #[test]
    fn dash_is_the_first_entry_and_empties_the_slot() {
        let mut menu = Menu::new();
        menu.open(AppId::Diagnostic);
        menu.move_by(-1);
        assert_eq!(menu.selected(), MenuEntry::App(AppId::Nothing));
        assert_eq!(
            menu.update(&press(Button::RightEncoder), STILL),
            Some(MenuOutcome::Launch(AppId::Nothing)),
            "it empties the slot shown"
        );
    }

    #[test]
    fn each_column_has_its_scroll_bar_and_its_highlight() {
        let mut frame = FrameBuffer::new();
        let mut menu = Menu::new();
        menu.open(AppId::Diagnostic);
        menu.render(&mut frame);
        let top = FIRST_ROW * ROW_HEIGHT;
        // TOOLS is the second category, after `-`; DIAGNOSTIC its first app.
        let tools = top + ROW_HEIGHT;

        for (x, row) in [(0, tools), (RIGHT_COLUMN, top)] {
            assert!(frame.pixel(x + 1, row), "a scroll bar at {x}");
            assert!(!frame.pixel(x + LIST_LEFT - 1, row), "then a gap");
            assert!(frame.pixel(x + LIST_LEFT, row), "then the highlight");
        }
        assert!(
            frame.pixel(LIST_LEFT + LEFT_HIGHLIGHT - 1, tools),
            "the category's band runs to the middle"
        );
        assert!(
            !frame.pixel(COLUMN - 1, tools),
            "and stops short of the right column's scroll bar"
        );
        assert!(
            frame.pixel(WIDTH_I32 - 1, top),
            "the app's band runs to the right edge"
        );
    }

    #[test]
    fn the_right_column_lists_the_apps_of_the_highlighted_category() {
        let mut menu = Menu::new();
        menu.open(AppId::Diagnostic);
        let mut frame = FrameBuffer::new();
        menu.render(&mut frame);
        let row = |index: i32| (FIRST_ROW + index) * ROW_HEIGHT;
        let text_left = RIGHT_COLUMN + LIST_LEFT + 2;

        for index in 0..3 {
            assert!(
                lit(&frame, text_left, WIDTH_I32, row(index)),
                "TOOLS lists three apps"
            );
        }
        assert!(!lit(&frame, text_left, WIDTH_I32, row(3)));
        for index in 0..5 {
            assert!(
                lit(&frame, LIST_LEFT + 2, COLUMN - 1, row(index)),
                "`-` and four categories"
            );
        }

        menu.move_category(1);
        menu.render(&mut frame);
        assert!(
            lit(&frame, text_left, WIDTH_I32, row(2)),
            "TRIGGERS lists three apps"
        );
        assert!(!lit(&frame, text_left, WIDTH_I32, row(3)));

        // `-` names itself on the left: the right column stays empty.
        menu.reset();
        let mut frame = FrameBuffer::new();
        menu.render(&mut frame);
        assert!(!lit(&frame, RIGHT_COLUMN, WIDTH_I32, row(0)));
    }

    /// The bottom row of `frame`, from its first pixel row down.
    fn bottom_row(frame: &FrameBuffer) -> Vec<bool> {
        (SUMMARY_ROW * ROW_HEIGHT..HEIGHT_I32)
            .flat_map(|y| (0..WIDTH_I32).map(move |x| frame.pixel(x, y)))
            .collect()
    }

    #[test]
    fn the_bottom_row_describes_the_highlighted_app() {
        let mut menu = Menu::new();
        for id in [AppId::Acidity, AppId::Catalyst, AppId::Nothing] {
            menu.open(id);
            let mut frame = FrameBuffer::new();
            menu.render(&mut frame);
            let mut summary = FrameBuffer::new();
            text::draw(
                &mut summary,
                id.summary(),
                Point::new(LIST_LEFT, HEIGHT_I32 - FONT_4X6.height()),
                TextStyle::lit(&FONT_4X6).proportional(),
            );
            let row = bottom_row(&frame);
            let text_rows = usize::try_from(WIDTH_I32 * (ROW_HEIGHT - FONT_4X6.height())).unwrap();
            assert!(
                row[..usize::try_from(WIDTH_I32).unwrap()]
                    .iter()
                    .all(|&lit| lit),
                "{id:?}: a rule across the screen above it"
            );
            assert_eq!(
                row[text_rows..],
                bottom_row(&summary)[text_rows..],
                "{id:?}: its summary under the rule"
            );
        }
    }

    #[test]
    fn the_lists_stop_above_the_summary() {
        let mut menu = Menu::new();
        // MODULATION, the last of six categories, on the last row of the
        // lists.
        menu.open(AppId::Contour);
        let mut frame = FrameBuffer::new();
        menu.render(&mut frame);
        let last = (SUMMARY_ROW - 1) * ROW_HEIGHT;
        assert!(frame.pixel(LIST_LEFT, last), "MODULATION highlighted");
        assert!(lit(&frame, 0, super::SCROLL_WIDTH, last), "the scroll bar");
        assert_eq!(SUMMARY_ROW, 7, "the bottom row of the screen");
    }

    #[test]
    fn every_summary_fits_its_row() {
        for id in AppId::ALL {
            let width = FONT_4X6.proportional_width_of(id.summary());
            assert!(
                width > 0 && LIST_LEFT + width <= WIDTH_I32,
                "{id:?}: {:?} is {width} pixels wide",
                id.summary()
            );
        }
    }
}
