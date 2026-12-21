//! The patch page (journal/D-060): the module's [`PATCH_SLOTS`] patches,
//! opened from the global page's `PATCH SAVE/LOAD`.
//!
//! The left encoder picks a slot, round the list (journal/D-069); the right
//! one picks what to do with it, shown at the right of its line: `LOAD`
//! first, then `SAVE`, `DELETE`, `RENAME`, `SAVE` alone on an empty slot,
//! `SAVE` and `DELETE` on one whose patch this firmware cannot read (`????`,
//! another format's). The right encoder's click does it, the left one's leaves
//! the page (journal/D-075), for the global page or, opened by the encoders'
//! chord, the applet. The right switch acts on its tap: a load or a save
//! cannot be taken back, and its press may be the first half of that chord.
//! `DELETE`, and a `SAVE` into a slot
//! that is not empty, ask first: the click turns the action into `SURE?`, a
//! second click does it, a turn of either encoder thinks better of it. The
//! page only asks; the backend, which owns the store, does it
//! ([`crate::patch::serve`]).
//!
//! `RENAME` opens a name editor ([`NameEditor`]): the left encoder walks the
//! letters of the name, the place after the last, then `RENAME`, `CANCEL`
//! and `DEL`, round, so `DEL` is a detent back from the first letter; on a
//! letter the right encoder runs through the symbols and its click writes the
//! one shown and moves on; on an action its click does it. `DEL` takes the
//! last letter off. The left encoder's click leaves, as `CANCEL` does.

use crate::buttons::ButtonEvents;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, ROWS, WIDTH_I32};
use crate::gfx::controls::{LIST_LEFT, SCROLL_WIDTH, draw_title, row_highlight, scroll_window};
use crate::gfx::{self, Ink, Point, dotted_hline};
use crate::patch::{
    NAME_LEN, NAME_SYMBOLS, PATCH_SLOTS, PatchDirectory, PatchName, PatchRequest, PatchSlot,
    SlotContent,
};
use crate::platform::Button;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::walk::Walk;

/// Title, at the left of the top row.
const TITLE: &str = "PATCHES";

/// Where a line's text starts, right of the scroll track.
const TEXT_INSET: i32 = LIST_LEFT + 2;

/// Lines under the title.
const VISIBLE_LINES: usize = (ROWS - 1) as usize;

/// What the right encoder offers on a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchAction {
    /// Write the patch playing into the slot.
    Save,
    /// Put the slot's patch in the place of the one playing.
    Load,
    /// Empty the slot.
    Delete,
    /// Give the slot's patch another name.
    Rename,
    /// Load the slot's patch of an older format and write it back in this
    /// firmware's (journal/D-060).
    Migrate,
}

impl PatchAction {
    /// What a slot holding a patch offers, in the right encoder's order:
    /// loading first, what a slot holding a patch is most often picked for.
    const ON_PATCH: [Self; 4] = [Self::Load, Self::Save, Self::Delete, Self::Rename];

    /// What an empty slot offers.
    const ON_EMPTY: [Self; 1] = [Self::Save];

    /// What a slot offers whose record this firmware cannot read: nothing
    /// to load or rename, only to write over or empty, both asking first.
    const ON_UNREADABLE: [Self; 2] = [Self::Save, Self::Delete];

    /// What a slot offers whose patch is of an older format, read with the
    /// feature of its release ([`crate::formats`]): migrating first, what
    /// it is there for.
    const ON_OLDER: [Self; 5] = [
        Self::Migrate,
        Self::Load,
        Self::Save,
        Self::Delete,
        Self::Rename,
    ];

    /// How the line names it.
    const fn label(self) -> &'static str {
        match self {
            Self::Save => "SAVE",
            Self::Load => "LOAD",
            Self::Delete => "DELETE",
            Self::Rename => "RENAME",
            Self::Migrate => "MIGRATE",
        }
    }
}

/// What the page asks the engine to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchPageOutcome {
    /// Pass this to the backend.
    Request(PatchRequest),
    /// The page was left: back to where it was opened from, the global page
    /// or the applet (journal/D-075).
    Close,
}

/// What the name editor offers past the letters, left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameAction {
    /// Give the patch the name edited.
    Rename,
    /// Back to the list, the name as it was.
    Cancel,
    /// Take the last letter off.
    Delete,
}

impl NameAction {
    /// Every action, in the left encoder's order.
    const ALL: [Self; 3] = [Self::Rename, Self::Cancel, Self::Delete];

    /// How the editor names it.
    const fn label(self) -> &'static str {
        match self {
            Self::Rename => "RENAME",
            Self::Cancel => "CANCEL",
            Self::Delete => "DEL",
        }
    }
}

/// What the left encoder of the name editor is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameFocus {
    /// The letter at this place, or the place after the last.
    Letter(usize),
    /// One of the actions.
    Action(NameAction),
}

/// What the name editor asks the page to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorOutcome {
    /// Rename the patch.
    Rename(PatchName),
    /// Close, nothing renamed.
    Cancel,
}

/// The name editor of a patch's `RENAME`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameEditor {
    /// The slot whose patch is renamed.
    slot: PatchSlot,
    /// The name as edited.
    name: PatchName,
    /// The left encoder's place: a letter, then the actions.
    cursor: usize,
    /// The symbol the right encoder shows at the letter picked, an index
    /// into [`NAME_SYMBOLS`], written by a click.
    symbol: usize,
}

impl NameEditor {
    /// Edits `name`, the patch in `slot`'s, from its first letter.
    fn new(slot: PatchSlot, name: PatchName) -> Self {
        let mut editor = Self {
            slot,
            name,
            cursor: 0,
            symbol: 0,
        };
        editor.show_letter();
        editor
    }

    /// The slot whose patch is renamed.
    #[must_use]
    pub const fn slot(&self) -> PatchSlot {
        self.slot
    }

    /// The name as edited.
    #[must_use]
    pub const fn name(&self) -> PatchName {
        self.name
    }

    /// How many places the letters take: each letter and the one after the
    /// last, while there is room.
    const fn letters(&self) -> usize {
        let len = self.name.len();
        if len < NAME_LEN { len + 1 } else { NAME_LEN }
    }

    /// What the left encoder is on.
    #[must_use]
    pub fn focus(&self) -> NameFocus {
        let letters = self.letters();
        if self.cursor < letters {
            NameFocus::Letter(self.cursor)
        } else {
            NameAction::ALL
                .get(self.cursor - letters)
                .map_or(NameFocus::Action(NameAction::Delete), |&action| {
                    NameFocus::Action(action)
                })
        }
    }

    /// The symbol shown at the letter picked.
    #[must_use]
    pub fn symbol(&self) -> u8 {
        NAME_SYMBOLS.get(self.symbol).copied().unwrap_or(b' ')
    }

    /// Shows the letter now at the cursor, a space past the last.
    fn show_letter(&mut self) {
        if let NameFocus::Letter(place) = self.focus() {
            let letter = self.name.symbol(place);
            self.symbol = NAME_SYMBOLS
                .iter()
                .position(|&symbol| symbol == letter)
                .unwrap_or(0);
        }
    }

    /// Feeds one tick of panel input.
    fn update(&mut self, buttons: &ButtonEvents, deltas: [i8; 2]) -> Option<EditorOutcome> {
        if deltas[0] != 0 {
            self.cursor = Walk::round(self.letters() + NameAction::ALL.len())
                .moved(self.cursor, i32::from(deltas[0]));
            self.show_letter();
        }
        if deltas[1] != 0 && matches!(self.focus(), NameFocus::Letter(_)) {
            let count = i32::try_from(NAME_SYMBOLS.len()).unwrap_or(1);
            let at = i32::try_from(self.symbol).unwrap_or(0) + i32::from(deltas[1]);
            self.symbol = usize::try_from(at.rem_euclid(count)).unwrap_or(0);
        }
        if buttons.pressed(Button::LeftEncoder) {
            return Some(EditorOutcome::Cancel);
        }
        if !buttons.tapped(Button::RightEncoder) {
            return None;
        }
        match self.focus() {
            NameFocus::Letter(place) => {
                self.name.set(place, self.symbol());
                self.cursor = (place + 1).min(self.letters() - 1);
                self.show_letter();
                None
            }
            NameFocus::Action(NameAction::Rename) => {
                Some(EditorOutcome::Rename(if self.name.is_blank() {
                    PatchName::default_for(self.slot)
                } else {
                    self.name
                }))
            }
            NameFocus::Action(NameAction::Cancel) => Some(EditorOutcome::Cancel),
            NameFocus::Action(NameAction::Delete) => {
                self.name.pop();
                // The cursor stays on `DEL`, which the shorter name moved.
                self.cursor = self.letters() + NameAction::ALL.len() - 1;
                None
            }
        }
    }

    /// Draws the name, the place picked in inverse video with the symbol
    /// shown, a dotted line under every place, then the actions.
    fn render(&self, frame: &mut FrameBuffer) {
        frame.clear();
        let mut title = TextBuf::<16>::new();
        {
            use core::fmt::Write as _;
            let _ = write!(title, "RENAME {}", self.slot.number());
        }
        draw_title(frame, title.as_str());
        let advance = FONT_5X8.advance();
        let top = 3 * ROW_HEIGHT;
        let focus = self.focus();
        for place in 0..NAME_LEN {
            let x = NAME_LEFT + i32::try_from(place).unwrap_or(0) * advance;
            let picked = focus == NameFocus::Letter(place);
            let symbol = if picked {
                self.symbol()
            } else {
                self.name.symbol(place)
            };
            let bytes = [symbol];
            let letter = core::str::from_utf8(&bytes).unwrap_or(" ");
            if picked {
                gfx::fill_rect(frame, x - 1, top - 1, advance + 1, ROW_HEIGHT + 1, Ink::Lit);
                text::draw(
                    frame,
                    letter,
                    Point::new(x, top),
                    TextStyle::dark(&FONT_5X8),
                );
            } else {
                text::draw(frame, letter, Point::new(x, top), TextStyle::lit(&FONT_5X8));
            }
            // Solid under a letter, dotted under a free place.
            let dots = if place < self.name.len() { 1 } else { 2 };
            dotted_hline(frame, x, top + ROW_HEIGHT + 1, advance - 1, dots, Ink::Lit);
        }
        let actions_top = 6 * ROW_HEIGHT;
        for (index, action) in NameAction::ALL.into_iter().enumerate() {
            let x = ACTION_LEFTS[index];
            let picked = focus == NameFocus::Action(action);
            let width = FONT_5X8.width_of(action.label());
            if picked {
                gfx::fill_rect(frame, x - 2, actions_top, width + 3, ROW_HEIGHT, Ink::Lit);
                text::draw(
                    frame,
                    action.label(),
                    Point::new(x, actions_top),
                    TextStyle::dark(&FONT_5X8),
                );
            } else {
                text::draw(
                    frame,
                    action.label(),
                    Point::new(x, actions_top),
                    TextStyle::lit(&FONT_5X8),
                );
            }
        }
    }
}

/// Where the edited name starts: centred on the screen.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "NAME_LEN is 10"
)]
const NAME_LEFT: i32 = (WIDTH_I32 - NAME_LEN as i32 * FONT_5X8.advance()) / 2;

/// Where each of the editor's actions starts, spread over the bottom row.
const ACTION_LEFTS: [i32; 3] = [6, 52, 100];

/// The patch page.
#[derive(Debug, Clone, Copy)]
pub struct PatchPage {
    /// Each slot's name, as the backend last told.
    directory: PatchDirectory,
    /// The slot picked.
    cursor: usize,
    /// The action picked, an index into what the slot offers.
    action: usize,
    /// Whether the action waits for a second click.
    armed: bool,
    /// The name editor, while a `RENAME` is under way.
    editor: Option<NameEditor>,
}

impl PatchPage {
    /// A page on its first slot, every slot empty until the backend tells.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            directory: PatchDirectory::EMPTY,
            cursor: 0,
            action: 0,
            armed: false,
            editor: None,
        }
    }

    /// Opens on the first slot, its first action picked, the list shown.
    pub const fn open(&mut self) {
        self.cursor = 0;
        self.action = 0;
        self.armed = false;
        self.editor = None;
    }

    /// The name editor, while a `RENAME` is under way.
    #[must_use]
    pub const fn editor(&self) -> Option<&NameEditor> {
        self.editor.as_ref()
    }

    /// Each slot's name, as the page lists them.
    #[must_use]
    pub const fn directory(&self) -> PatchDirectory {
        self.directory
    }

    /// Takes the names the backend read or changed.
    pub fn set_directory(&mut self, directory: PatchDirectory) {
        self.directory = directory;
        self.action = self.action.min(self.actions().len().saturating_sub(1));
    }

    /// The slot picked.
    #[must_use]
    pub const fn slot(&self) -> PatchSlot {
        PatchSlot::ALL[self.cursor]
    }

    /// The action picked.
    #[must_use]
    pub fn action(&self) -> Option<PatchAction> {
        self.actions().get(self.action).copied()
    }

    /// Whether the action picked waits for a second click.
    #[must_use]
    pub const fn armed(&self) -> bool {
        self.armed
    }

    /// What the slot picked offers.
    fn actions(&self) -> &'static [PatchAction] {
        match self.directory.content(self.slot()) {
            SlotContent::Patch(_) if self.directory.older(self.slot()) => &PatchAction::ON_OLDER,
            SlotContent::Patch(_) => &PatchAction::ON_PATCH,
            SlotContent::Unreadable => &PatchAction::ON_UNREADABLE,
            SlotContent::Empty => &PatchAction::ON_EMPTY,
        }
    }

    /// Feeds one tick of panel input: the left encoder picks a line, the
    /// right one an action; its click does it, the left one's leaves.
    pub fn update(&mut self, buttons: &ButtonEvents, deltas: [i8; 2]) -> Option<PatchPageOutcome> {
        if let Some(editor) = &mut self.editor {
            let outcome = editor.update(buttons, deltas)?;
            let slot = editor.slot();
            self.editor = None;
            return match outcome {
                EditorOutcome::Rename(name) => {
                    Some(PatchPageOutcome::Request(PatchRequest::Rename(slot, name)))
                }
                EditorOutcome::Cancel => None,
            };
        }
        if deltas[0] != 0 {
            // One list on one screen, scrolling: round.
            self.cursor = Walk::round(PATCH_SLOTS).moved(self.cursor, i32::from(deltas[0]));
            self.action = 0;
            self.armed = false;
        }
        if deltas[1] != 0 {
            self.action = step(self.action, deltas[1], self.actions().len());
            self.armed = false;
        }
        if buttons.pressed(Button::LeftEncoder) {
            return Some(PatchPageOutcome::Close);
        }
        // On the tap: a load or a save cannot be taken back, and the right
        // switch may be the first of the encoders' chord, whose left press
        // then leaves the page and takes it (journal/D-075).
        if !buttons.tapped(Button::RightEncoder) {
            return None;
        }
        let slot = self.slot();
        let content = self.directory.content(slot);
        let held = content.name();
        let action = self.action()?;
        let asks_first = match action {
            // The record of the format before is written over.
            PatchAction::Delete | PatchAction::Migrate => true,
            // Whatever the slot holds, read or not, is lost to a save.
            PatchAction::Save => content != SlotContent::Empty,
            PatchAction::Load | PatchAction::Rename => false,
        };
        if asks_first && !self.armed {
            self.armed = true;
            return None;
        }
        self.armed = false;
        let request = match action {
            PatchAction::Save => {
                PatchRequest::Save(slot, held.unwrap_or_else(|| PatchName::default_for(slot)))
            }
            PatchAction::Load => PatchRequest::Load(slot),
            PatchAction::Delete => PatchRequest::Delete(slot),
            PatchAction::Migrate => PatchRequest::Migrate(slot),
            PatchAction::Rename => {
                self.editor = Some(NameEditor::new(slot, held.unwrap_or(PatchName::EMPTY)));
                return None;
            }
        };
        Some(PatchPageOutcome::Request(request))
    }

    /// First line shown, so that the one picked stays on screen.
    fn first_visible(&self) -> usize {
        self.cursor
            .saturating_sub(VISIBLE_LINES - 1)
            .min(PATCH_SLOTS - VISIBLE_LINES)
    }

    /// Draws the title and the lines in view, the one picked in inverse
    /// video with its action at the right.
    pub fn render(&self, frame: &mut FrameBuffer) {
        if let Some(editor) = &self.editor {
            editor.render(frame);
            return;
        }
        frame.clear();
        draw_title(frame, TITLE);
        let first = self.first_visible();
        let rows = i32::try_from(VISIBLE_LINES).unwrap_or(1);
        scroll_window(
            frame,
            0,
            ROW_HEIGHT,
            SCROLL_WIDTH,
            rows * ROW_HEIGHT,
            first,
            VISIBLE_LINES,
            PATCH_SLOTS,
        );
        let shown = PatchSlot::ALL.iter().enumerate().skip(first);
        for (row, (index, &slot)) in (1..).zip(shown.take(VISIBLE_LINES)) {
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
            draw_line(frame, top, slot, &self.directory, style);
            if picked && let Some(action) = self.action() {
                let shown = if self.armed { "SURE?" } else { action.label() };
                text::draw(
                    frame,
                    shown,
                    Point::new(WIDTH_I32 - 2, top),
                    style.aligned(Alignment::Right),
                );
            }
        }
    }
}

impl Default for PatchPage {
    fn default() -> Self {
        Self::new()
    }
}

/// `at` moved by `delta` within `0..len`, stopping at the ends.
fn step(at: usize, delta: i8, len: usize) -> usize {
    let last = i32::try_from(len).unwrap_or(1) - 1;
    let moved = i32::try_from(at).unwrap_or(0) + i32::from(delta);
    usize::try_from(moved.clamp(0, last.max(0))).unwrap_or(0)
}

/// Where a slot's name starts: after its number, one digit, and a space.
const NAME_COLUMN: i32 = TEXT_INSET + 2 * FONT_5X8.advance();

const _: () = assert!(PATCH_SLOTS < 10, "a slot's number is one digit");

/// Draws a line, `top` its top row: `1 NAME`, `2 ----` for an empty slot,
/// `3 ????` for one this firmware cannot read. The number keeps its
/// cell, so the names line up after it, each proportional
/// ([`TextStyle::proportional`]): a name that starts with `T` starts where
/// one that starts with `P` does.
fn draw_line(
    frame: &mut FrameBuffer,
    top: i32,
    slot: PatchSlot,
    directory: &PatchDirectory,
    style: TextStyle,
) {
    use core::fmt::Write as _;

    let mut number = TextBuf::<4>::new();
    let _ = write!(number, "{}", slot.number());
    text::draw(frame, number.as_str(), Point::new(TEXT_INSET, top), style);
    let content = directory.content(slot);
    let shown = match &content {
        SlotContent::Patch(name) => name.as_str(),
        SlotContent::Empty => "----",
        SlotContent::Unreadable => "????",
    };
    text::draw(
        frame,
        shown,
        Point::new(NAME_COLUMN, top),
        style.proportional(),
    );
}

#[cfg(test)]
mod tests {
    use super::{NameAction, NameFocus, PatchAction, PatchPage, PatchPageOutcome};
    use crate::buttons::ButtonEvents;
    use crate::framebuffer::FrameBuffer;
    use crate::patch::{
        NAME_LEN, PATCH_SLOTS, PatchDirectory, PatchName, PatchRequest, PatchSlot, SlotContent,
    };
    use crate::platform::Button;

    /// A click of the right switch, which acts on its release.
    fn click() -> ButtonEvents {
        crate::testing::tap(Button::RightEncoder)
    }

    fn still() -> ButtonEvents {
        ButtonEvents::default()
    }

    /// A click of the left switch, which leaves the page or the editor.
    fn left_click() -> ButtonEvents {
        crate::testing::press(Button::LeftEncoder)
    }

    fn page_with_patch_in(slot: usize) -> PatchPage {
        let mut page = PatchPage::new();
        let mut directory = PatchDirectory::EMPTY;
        directory.set(
            PatchSlot::ALL[slot],
            SlotContent::Patch(PatchName::from_text("KEPT")),
        );
        page.set_directory(directory);
        page
    }

    /// The list has room for the whole word, at the right of a line; the
    /// name editor, whose three actions share one line, keeps the short one.
    #[test]
    fn the_list_spells_delete_out_and_the_editor_keeps_del() {
        assert_eq!(PatchAction::Delete.label(), "DELETE");
        assert_eq!(NameAction::Delete.label(), "DEL");
    }

    #[test]
    fn an_empty_slot_offers_save_alone_and_saves_at_once() {
        let mut page = PatchPage::new();
        assert_eq!(page.update(&still(), [0, 3]), None);
        assert_eq!(page.action(), Some(PatchAction::Save));
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Save(
                PatchSlot::ALL[0],
                PatchName::from_text("PATCH 1")
            )))
        );
    }

    #[test]
    fn a_save_over_a_patch_asks_first_and_keeps_its_name() {
        let mut page = page_with_patch_in(0);
        assert_eq!(page.action(), Some(PatchAction::Load), "load first");
        page.update(&still(), [0, 1]);
        assert_eq!(page.update(&click(), [0, 0]), None);
        assert!(page.armed());
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Save(
                PatchSlot::ALL[0],
                PatchName::from_text("KEPT")
            )))
        );
    }

    #[test]
    fn a_slot_this_firmware_cannot_read_offers_save_and_delete_both_asking() {
        let mut page = PatchPage::new();
        let mut directory = PatchDirectory::EMPTY;
        directory.set(PatchSlot::ALL[0], SlotContent::Unreadable);
        page.set_directory(directory);
        assert_eq!(page.action(), Some(PatchAction::Save), "nothing to load");
        assert_eq!(page.update(&click(), [0, 0]), None, "SURE?");
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Save(
                PatchSlot::ALL[0],
                PatchName::from_text("PATCH 1")
            )))
        );
        page.update(&still(), [0, 5]);
        assert_eq!(page.action(), Some(PatchAction::Delete), "the last");
        assert_eq!(page.update(&click(), [0, 0]), None, "SURE?");
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Delete(
                PatchSlot::ALL[0]
            )))
        );
    }

    /// A slot of format 2, read with the feature `formats-0.8`, offers
    /// `MIGRATE` first, asking first; without it, the slot is `????`.
    #[test]
    fn a_patch_of_an_older_format_offers_migrate_first_asking() {
        let mut record = [0_u8; 32];
        record[0] = crate::patch::FORMAT - 1;
        postcard::to_slice(&PatchName::from_text("OLD"), &mut record[1..]).unwrap();
        let mut directory = PatchDirectory::EMPTY;
        directory.read(PatchSlot::ALL[0], Some(&record));
        let mut page = PatchPage::new();
        page.set_directory(directory);
        if !cfg!(feature = "formats-0.8") {
            assert_eq!(page.action(), Some(PatchAction::Save), "`????`");
            return;
        }
        assert_eq!(page.action(), Some(PatchAction::Migrate));
        assert_eq!(page.update(&click(), [0, 0]), None, "SURE?");
        assert!(page.armed());
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Migrate(
                PatchSlot::ALL[0]
            )))
        );
        page.update(&still(), [0, 1]);
        assert_eq!(page.action(), Some(PatchAction::Load), "then the rest");
    }

    #[test]
    fn a_slot_this_firmware_cannot_read_is_drawn_as_question_marks() {
        use crate::framebuffer::{ROW_HEIGHT, WIDTH_I32};
        use crate::gfx::Point;
        use crate::text::fonts::FONT_5X8;
        use crate::text::{self, TextStyle};

        let mut page = PatchPage::new();
        let mut directory = PatchDirectory::EMPTY;
        directory.set(PatchSlot::ALL[1], SlotContent::Unreadable);
        page.set_directory(directory);
        let mut frame = FrameBuffer::new();
        page.render(&mut frame);
        // Slot 2 on the third row, not picked: lit text on a dark line.
        let top = 2 * ROW_HEIGHT;
        let mut expected = FrameBuffer::new();
        text::draw(
            &mut expected,
            "????",
            Point::new(super::NAME_COLUMN, top),
            TextStyle::lit(&FONT_5X8).proportional(),
        );
        for y in top..top + ROW_HEIGHT {
            for x in super::NAME_COLUMN..WIDTH_I32 / 2 {
                assert_eq!(frame.pixel(x, y), expected.pixel(x, y), "({x}, {y})");
            }
        }
    }

    #[test]
    fn a_turn_thinks_better_of_a_delete() {
        let mut page = page_with_patch_in(0);
        page.update(&still(), [0, 2]);
        assert_eq!(page.action(), Some(PatchAction::Delete));
        assert_eq!(page.update(&click(), [0, 0]), None, "SURE?");
        page.update(&still(), [0, 1]);
        page.update(&still(), [0, -1]);
        assert!(!page.armed());
        assert_eq!(page.update(&click(), [0, 0]), None, "asks again");
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Delete(
                PatchSlot::ALL[0]
            )))
        );
    }

    #[test]
    fn a_load_needs_one_click() {
        let mut page = page_with_patch_in(3);
        page.update(&still(), [3, 0]);
        assert_eq!(page.action(), Some(PatchAction::Load), "picked first");
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Load(
                PatchSlot::ALL[3]
            )))
        );
    }

    #[test]
    fn the_list_goes_round_and_is_left_by_the_left_switch() {
        let mut page = PatchPage::new();
        page.update(&still(), [-1, 0]);
        assert_eq!(page.slot(), PatchSlot::ALL[PATCH_SLOTS - 1]);
        assert_eq!(page.action(), Some(PatchAction::Save));
        page.update(&still(), [1, 0]);
        assert_eq!(page.slot(), PatchSlot::ALL[0]);
        assert_eq!(
            page.update(&left_click(), [0, 0]),
            Some(PatchPageOutcome::Close),
            "its action not done"
        );
        assert_eq!(PATCH_SLOTS, 8);
    }

    /// The page on slot 0, holding `name`, its editor open.
    fn editing(name: &str) -> PatchPage {
        let mut page = PatchPage::new();
        let mut directory = PatchDirectory::EMPTY;
        directory.set(
            PatchSlot::ALL[0],
            SlotContent::Patch(PatchName::from_text(name)),
        );
        page.set_directory(directory);
        page.update(&still(), [0, 3]);
        assert_eq!(page.action(), Some(PatchAction::Rename));
        assert_eq!(page.update(&click(), [0, 0]), None, "opens the editor");
        assert!(page.editor().is_some());
        page
    }

    fn focus(page: &PatchPage) -> NameFocus {
        page.editor().unwrap().focus()
    }

    #[test]
    fn the_editor_writes_a_letter_on_a_click_and_moves_on() {
        let mut page = editing("AB");
        assert_eq!(focus(&page), NameFocus::Letter(0));
        assert_eq!(page.editor().unwrap().symbol(), b'A', "the letter there");
        page.update(&still(), [0, 2]);
        assert_eq!(page.editor().unwrap().symbol(), b'C');
        assert_eq!(
            page.editor().unwrap().name().as_str(),
            "AB",
            "not yet written"
        );
        page.update(&click(), [0, 0]);
        assert_eq!(page.editor().unwrap().name().as_str(), "CB");
        assert_eq!(focus(&page), NameFocus::Letter(1));

        // Past the last letter: a space, written to lengthen the name.
        page.update(&still(), [1, 0]);
        assert_eq!(focus(&page), NameFocus::Letter(2));
        assert_eq!(page.editor().unwrap().symbol(), b' ');
        page.update(&still(), [0, -1]);
        assert_eq!(page.editor().unwrap().symbol(), b'?', "the symbols wrap");
        page.update(&click(), [0, 0]);
        assert_eq!(page.editor().unwrap().name().as_str(), "CB?");
        assert_eq!(focus(&page), NameFocus::Letter(3));
    }

    #[test]
    fn rename_asks_for_the_name_edited_and_closes() {
        let mut page = editing("AB");
        page.update(&still(), [0, 1]);
        page.update(&click(), [0, 0]);
        page.update(&still(), [-2, 0]);
        assert_eq!(
            focus(&page),
            NameFocus::Action(NameAction::Delete),
            "round, back from the second letter"
        );
        page.update(&still(), [-2, 0]);
        assert_eq!(focus(&page), NameFocus::Action(NameAction::Rename));
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Rename(
                PatchSlot::ALL[0],
                PatchName::from_text("BB")
            )))
        );
        assert!(page.editor().is_none());
    }

    #[test]
    fn cancel_closes_without_asking_and_del_takes_the_last_letter() {
        let mut page = editing("ABC");
        page.update(&still(), [-1, 0]);
        assert_eq!(focus(&page), NameFocus::Action(NameAction::Delete));
        page.update(&click(), [0, 0]);
        page.update(&click(), [0, 0]);
        assert_eq!(page.editor().unwrap().name().as_str(), "A");
        assert_eq!(
            focus(&page),
            NameFocus::Action(NameAction::Delete),
            "stays on DEL"
        );
        page.update(&still(), [-1, 0]);
        assert_eq!(focus(&page), NameFocus::Action(NameAction::Cancel));
        assert_eq!(page.update(&click(), [0, 0]), None);
        assert!(page.editor().is_none(), "back to the list");
    }

    #[test]
    fn the_right_switch_does_a_letter_and_an_action_the_left_one_leaves() {
        // Left from a letter and from each action, `RENAME` among them: the
        // editor closes, and asks for nothing.
        for back in [0, 1, 2, 3] {
            let mut page = editing("AB");
            page.update(&still(), [-back, 2]);
            assert_eq!(page.update(&left_click(), [0, 0]), None, "{back}");
            assert!(page.editor().is_none(), "{back}");
            assert_eq!(page.slot(), PatchSlot::ALL[0], "on its slot");
        }
        let mut page = editing("AB");
        page.update(&still(), [-1, 0]);
        page.update(&click(), [0, 0]);
        assert_eq!(page.editor().unwrap().name().as_str(), "A", "DEL");
        page.update(&still(), [-2, 0]);
        assert_eq!(focus(&page), NameFocus::Action(NameAction::Rename));
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Rename(
                PatchSlot::ALL[0],
                PatchName::from_text("A")
            )))
        );
    }

    #[test]
    fn a_blank_name_renames_to_the_slot_default() {
        let mut page = editing("A");
        page.update(&still(), [-1, 0]);
        page.update(&click(), [0, 0]);
        page.update(&still(), [-2, 0]);
        assert_eq!(
            page.update(&click(), [0, 0]),
            Some(PatchPageOutcome::Request(PatchRequest::Rename(
                PatchSlot::ALL[0],
                PatchName::from_text("PATCH 1")
            )))
        );
    }

    #[test]
    fn the_editor_draws_in_every_place() {
        let mut page = editing("FULL NAMES");
        for _ in 0..NAME_LEN + 3 {
            let mut frame = FrameBuffer::new();
            page.render(&mut frame);
            assert!(frame.lit_pixels() > 0);
            page.update(&still(), [1, 0]);
        }
    }

    #[test]
    fn a_name_starting_with_t_lines_up_with_the_others() {
        use crate::framebuffer::ROW_HEIGHT;

        let mut page = PatchPage::new();
        let mut directory = PatchDirectory::EMPTY;
        directory.set(
            PatchSlot::ALL[1],
            SlotContent::Patch(PatchName::from_text("TAPE")),
        );
        directory.set(
            PatchSlot::ALL[2],
            SlotContent::Patch(PatchName::from_text("PAD")),
        );
        page.set_directory(directory);
        let mut frame = FrameBuffer::new();
        page.render(&mut frame);
        let first_lit = |row: i32| {
            (super::NAME_COLUMN - 1..super::NAME_COLUMN + 5)
                .find(|&x| (row * ROW_HEIGHT..(row + 1) * ROW_HEIGHT).any(|y| frame.pixel(x, y)))
        };
        assert_eq!(first_lit(2), Some(super::NAME_COLUMN), "TAPE");
        assert_eq!(first_lit(3), Some(super::NAME_COLUMN), "PAD");
        assert_eq!(first_lit(4), Some(super::NAME_COLUMN), "----");
    }

    #[test]
    fn the_page_draws_in_every_place() {
        let mut page = page_with_patch_in(7);
        for line in 0..=PATCH_SLOTS {
            let mut frame = FrameBuffer::new();
            page.render(&mut frame);
            assert!(frame.lit_pixels() > 0, "line {line}");
            page.update(&still(), [1, 0]);
        }
    }
}
