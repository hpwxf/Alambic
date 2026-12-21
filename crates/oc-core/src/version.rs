//! The page `VERSION` of the global page, and the notice the module shows
//! after its splash when what it holds is in a format older than this
//! firmware's (journal/D-new-version-page).
//!
//! The page says what runs, the firmware's name and version in its frame's
//! top edge, its commit and the probe's protocol, then what is stored
//! against what this firmware writes: a table of the settings' format and
//! the oldest of the patches', `SAVED` beside `LATEST`. Its bottom line says
//! what to do while something is older. Its right click migrates the
//! settings, saving them again in the current format; its left click
//! leaves. The notice shows the same table, its right click opens the page
//! and its left one goes on to the applet.

use crate::buttons::ButtonEvents;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::{self, Ink, Point};
use crate::platform::Button;
use crate::text::fonts::{FONT_4X6, FONT_5X8};
use crate::text::{self, Alignment, ColumnFont, TextStyle};
use crate::{patch, settings};

/// The firmware's name, as the splash and the boot log start with it: the
/// page's title.
pub const NAME: &str = "O&C Alambic";

/// The firmware's version, `x.y.z`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The notice's title.
const NOTICE_TITLE: &str = "OLDER FORMAT";

/// What the bottom line says while the settings are older: the right
/// click migrates them.
const MIGRATE_SETTINGS: &str = "PRESS RIGHT ENC TO MIGRATE";

/// What it says while the settings are in a format this build does not
/// read: the defaults are in use, which `SETUP`'s `SAVE` writes in the
/// current one (journal/D-new-format-support).
const SETTINGS_TOO_OLD: &str = "TOO OLD: SAVE IN SETUP";

/// What it says while a patch alone is older, in a format this build
/// converts: `MIGRATE` on the patch page (journal/D-060).
const MIGRATE_PATCHES: &str = "MIGRATE IN PATCH SAVE/LOAD";

/// What it says while a patch alone is older, in a format this build does
/// not read: the page where its slot, `????`, is saved over or deleted
/// (journal/D-new-format-support).
const PATCHES_TOO_OLD: &str = "TOO OLD: SEE PATCH SAVE/LOAD";

/// The font of the bottom line, small enough for its longest.
const CTA_FONT: ColumnFont = FONT_4X6;

/// The font of the table's header, small enough for its columns to stand
/// clear of the longest label.
const HEADER_FONT: ColumnFont = FONT_4X6;

/// The middle of the column `SAVED`.
const SAVED_X: i32 = 78;

/// The middle of the column `LATEST`.
const LATEST_X: i32 = 110;

/// The top edge of the frame, through the middle of the title.
const FRAME_TOP: i32 = 3;

/// The first row inside the frame.
const FIRST_ROW: i32 = 10;

/// Where a row's text starts and ends, inside the frame.
const INSET: i32 = 4;

/// Room for the longest value: a commit with its `-dirty`.
const VALUE_CAPACITY: usize = 24;

/// The digits of a commit shown, as `git log --oneline` shows them.
const SHORT_HASH: usize = 7;

/// What follows the commit when the tree differed from it (journal/D-025).
const DIRTY: &str = "-dirty";

/// The formats a backend found in its store, `None` where it holds nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StoredFormats {
    /// The settings' format.
    pub settings: Option<u8>,
    /// The oldest format among the patches.
    pub patches: Option<u8>,
}

impl StoredFormats {
    /// Whether the settings are stored in a format before
    /// [`settings::FORMAT`]: a save writes them again in it.
    #[must_use]
    pub const fn settings_older(self) -> bool {
        matches!(self.settings, Some(format) if format < settings::FORMAT)
    }

    /// Whether a patch is stored in a format before [`patch::FORMAT`]. One of
    /// a later format, a later firmware's, is not older.
    #[must_use]
    pub const fn patches_older(self) -> bool {
        matches!(self.patches, Some(format) if format < patch::FORMAT)
    }

    /// Whether the settings are older and this build reads them
    /// ([`settings::reads`]): the right click migrates them.
    #[must_use]
    pub const fn settings_migrate(self) -> bool {
        matches!(self.settings, Some(format) if format < settings::FORMAT && settings::reads(format))
    }

    /// Whether the oldest patch is older and this build reads it
    /// ([`patch::reads`]): `MIGRATE` on the patch page.
    #[must_use]
    pub const fn patches_migrate(self) -> bool {
        matches!(self.patches, Some(format) if format < patch::FORMAT && patch::reads(format))
    }

    /// Whether anything stored is older than this firmware's formats: the
    /// notice shows after the splash.
    #[must_use]
    pub const fn any_older(self) -> bool {
        self.settings_older() || self.patches_older()
    }

    /// The table's rows: the settings, then the patches.
    #[must_use]
    pub const fn formats(self) -> [FormatRow; 2] {
        [
            FormatRow {
                label: "SETTINGS",
                saved: self.settings,
                latest: settings::FORMAT,
                older: self.settings_older(),
            },
            FormatRow {
                label: "PATCHES",
                saved: self.patches,
                latest: patch::FORMAT,
                older: self.patches_older(),
            },
        ]
    }
}

/// What the page shows that the core cannot know by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct About {
    /// The commit, `-dirty` if the tree differed; empty when unknown
    /// (journal/D-025).
    pub build_id: &'static str,
    /// The probe's protocol, `None` for a backend without one.
    pub protocol: Option<u16>,
    /// What the store holds.
    pub stored: StoredFormats,
}

/// One row of the page above its table: its name and its value.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// At the left.
    pub label: &'static str,
    /// At the right.
    pub value: TextBuf<VALUE_CAPACITY>,
}

/// One row of the table: what is stored, beside what this firmware writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatRow {
    /// At the left.
    pub label: &'static str,
    /// The format found, `None` for nothing stored.
    pub saved: Option<u8>,
    /// This firmware's.
    pub latest: u8,
    /// Drawn in inverse video.
    pub older: bool,
}

impl FormatRow {
    /// The column `SAVED`: the format, or `-` for nothing stored.
    #[must_use]
    pub fn saved_text(&self) -> TextBuf<4> {
        format_text(self.saved)
    }
}

/// A format as the table writes it, `-` for none.
fn format_text(format: Option<u8>) -> TextBuf<4> {
    use core::fmt::Write as _;

    let mut out = TextBuf::new();
    let _ = match format {
        Some(format) => write!(out, "{format}"),
        None => out.write_str("-"),
    };
    out
}

impl About {
    /// The rows above the table, top to bottom.
    #[must_use]
    pub fn rows(&self) -> [Row; 2] {
        use core::fmt::Write as _;

        let mut rows = [Row::new("COMMIT"), Row::new("USB PROTOCOL")];
        let [commit, protocol] = &mut rows;
        if self.build_id.is_empty() {
            let _ = commit.value.write_str("-");
        } else {
            // An identifier imposed from the environment may be a whole
            // hash (journal/D-025): its short form, as git writes it.
            let (hash, dirty) = match self.build_id.strip_suffix(DIRTY) {
                Some(hash) => (hash, DIRTY),
                None => (self.build_id, ""),
            };
            let short = hash.get(..SHORT_HASH).unwrap_or(hash);
            let _ = write!(commit.value, "{short}{dirty}");
        }
        let _ = match self.protocol {
            Some(version) => write!(protocol.value, "{version}"),
            None => protocol.value.write_str("-"),
        };
        rows
    }

    /// The table's rows.
    #[must_use]
    pub const fn formats(&self) -> [FormatRow; 2] {
        self.stored.formats()
    }

    /// The bottom line: what to do while something is older, the settings
    /// first, which the right click migrates when this build reads them; a
    /// format it does not read is too old (journal/D-new-format-support).
    /// Nothing otherwise.
    #[must_use]
    pub const fn call_to_action(&self) -> Option<&'static str> {
        let stored = self.stored;
        if stored.settings_migrate() {
            Some(MIGRATE_SETTINGS)
        } else if stored.settings_older() {
            Some(SETTINGS_TOO_OLD)
        } else if stored.patches_migrate() {
            Some(MIGRATE_PATCHES)
        } else if stored.patches_older() {
            Some(PATCHES_TOO_OLD)
        } else {
            None
        }
    }
}

impl Row {
    /// A row named `label`, its value still to write.
    const fn new(label: &'static str) -> Self {
        Self {
            label,
            value: TextBuf::new(),
        }
    }
}

/// What the page's clicks ask the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionOutcome {
    /// Save the settings again, in this firmware's format.
    MigrateSettings,
    /// Leave the page.
    Close,
}

/// The page's clicks: the left one leaves, the right one migrates the
/// settings while they are older and does nothing otherwise. The engine
/// keeps the panel from the applet meanwhile (journal/D-075).
#[must_use]
pub fn update_page(buttons: &ButtonEvents, stored: StoredFormats) -> Option<VersionOutcome> {
    if buttons.pressed(Button::LeftEncoder) {
        Some(VersionOutcome::Close)
    } else if buttons.pressed(Button::RightEncoder) && stored.settings_migrate() {
        Some(VersionOutcome::MigrateSettings)
    } else {
        None
    }
}

/// Draws the page: the name and the version in the frame's top edge, the
/// rows, the table, and the bottom line while something is older.
pub fn render_page(frame: &mut FrameBuffer, about: &About) {
    let mut version = TextBuf::<VALUE_CAPACITY>::new();
    {
        use core::fmt::Write as _;
        let _ = write!(version, "v{VERSION}");
    }
    render_frame(frame, NAME, version.as_str());
    let lit = TextStyle::lit(&FONT_5X8);
    let mut top = FIRST_ROW;
    for row in &about.rows() {
        text::draw(frame, row.label, Point::new(INSET, top), lit.proportional());
        text::draw(
            frame,
            row.value.as_str(),
            Point::new(WIDTH_I32 - INSET, top),
            lit.aligned(Alignment::Right),
        );
        top += ROW_HEIGHT;
    }
    render_formats(frame, top, about.stored);
    if let Some(action) = about.call_to_action() {
        text::draw(
            frame,
            action,
            Point::new(WIDTH_I32 / 2, HEIGHT_I32 - 2 - CTA_FONT.height()),
            TextStyle::lit(&CTA_FONT).aligned(Alignment::Center),
        );
    }
}

/// Draws the table from `top`: its header in the small font, then a row
/// per store, an older one in inverse video.
fn render_formats(frame: &mut FrameBuffer, top: i32, stored: StoredFormats) {
    let header = TextStyle::lit(&HEADER_FONT).aligned(Alignment::Center);
    // The header sits on the rows' baseline, a pixel above the first one.
    let header_top = top + ROW_HEIGHT - HEADER_FONT.height() - 1;
    for (label, x) in [("SAVED", SAVED_X), ("LATEST", LATEST_X)] {
        text::draw(frame, label, Point::new(x, header_top), header);
    }
    let mut top = top + ROW_HEIGHT;
    for row in &stored.formats() {
        let style = if row.older {
            // A row short of the next, so two older rows stay apart.
            gfx::fill_rect(frame, 2, top, WIDTH_I32 - 4, ROW_HEIGHT - 1, Ink::Lit);
            TextStyle::dark(&FONT_5X8)
        } else {
            TextStyle::lit(&FONT_5X8)
        };
        text::draw(
            frame,
            row.label,
            Point::new(INSET, top),
            style.proportional(),
        );
        let latest = format_text(Some(row.latest));
        for (value, x) in [(row.saved_text(), SAVED_X), (latest, LATEST_X)] {
            text::draw(
                frame,
                value.as_str(),
                Point::new(x, top),
                style.aligned(Alignment::Center),
            );
        }
        top += ROW_HEIGHT;
    }
}

/// What the notice's clicks ask the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeOutcome {
    /// Open the page `VERSION`.
    OpenVersion,
    /// Go on to the applet.
    Close,
}

/// The notice's clicks: the right one opens the page, the left one goes on
/// to the applet.
#[must_use]
pub fn update_notice(buttons: &ButtonEvents) -> Option<NoticeOutcome> {
    if buttons.pressed(Button::RightEncoder) {
        Some(NoticeOutcome::OpenVersion)
    } else if buttons.pressed(Button::LeftEncoder) {
        Some(NoticeOutcome::Close)
    } else {
        None
    }
}

/// Draws the notice: the table, `LATER` at the left and `VERSION` at the
/// right, under the clicks that do them.
pub fn render_notice(frame: &mut FrameBuffer, stored: StoredFormats) {
    render_frame(frame, NOTICE_TITLE, "");
    // The table halfway between the title and the bottom line.
    render_formats(frame, FIRST_ROW + 8, stored);
    let lit = TextStyle::lit(&FONT_5X8);
    let bottom = HEIGHT_I32 - ROW_HEIGHT - 2;
    text::draw(
        frame,
        "LATER",
        Point::new(INSET, bottom),
        lit.proportional(),
    );
    text::draw(
        frame,
        "VERSION",
        Point::new(WIDTH_I32 - INSET, bottom),
        lit.aligned(Alignment::Right),
    );
}

/// Clears the screen and draws the frame, `title` in a gap of its top edge
/// at the left, `right`, if any, in one at the right, as the assignment
/// page (journal/D-036).
fn render_frame(frame: &mut FrameBuffer, title: &str, right: &str) {
    frame.clear();
    gfx::rect(
        frame,
        0,
        FRAME_TOP,
        WIDTH_I32,
        HEIGHT_I32 - FRAME_TOP,
        Ink::Lit,
    );
    let edge = WIDTH_I32 - 6;
    for (label, left) in [(title, 6), (right, edge - FONT_5X8.width_of(right))] {
        if label.is_empty() {
            continue;
        }
        gfx::fill_rect(
            frame,
            left - 2,
            0,
            FONT_5X8.width_of(label) + 4,
            ROW_HEIGHT - 1,
            Ink::Dark,
        );
        text::draw(frame, label, Point::new(left, 0), TextStyle::lit(&FONT_5X8));
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::borrow::ToOwned as _;
    use std::string::String;

    use super::{
        About, CTA_FONT, FIRST_ROW, FormatRow, HEADER_FONT, INSET, LATEST_X, NoticeOutcome,
        SAVED_X, StoredFormats, VersionOutcome, render_notice, render_page, update_notice,
        update_page,
    };
    use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
    use crate::platform::Button;
    use crate::testing::press;
    use crate::text::fonts::FONT_5X8;
    use crate::{patch, settings};

    fn about(settings: Option<u8>, patches: Option<u8>) -> About {
        About {
            build_id: "a1b2c3d-dirty",
            protocol: Some(23),
            stored: StoredFormats { settings, patches },
        }
    }

    fn texts(about: &About) -> [(&'static str, String); 2] {
        about
            .rows()
            .map(|row| (row.label, row.value.as_str().to_owned()))
    }

    #[test]
    fn the_page_names_the_build_and_what_is_stored_against_what_is_written() {
        let older = settings::FORMAT - 1;
        let page = about(Some(older), Some(1));
        let rows = texts(&page);
        assert_eq!(rows[0], ("COMMIT", "a1b2c3d-dirty".to_owned()));
        assert_eq!(rows[1], ("USB PROTOCOL", "23".to_owned()));
        assert_eq!(
            page.formats(),
            [
                FormatRow {
                    label: "SETTINGS",
                    saved: Some(older),
                    latest: settings::FORMAT,
                    older: true,
                },
                FormatRow {
                    label: "PATCHES",
                    saved: Some(1),
                    latest: patch::FORMAT,
                    older: true,
                },
            ]
        );
    }

    #[test]
    fn what_is_unknown_or_absent_reads_a_dash_and_is_not_older() {
        let page = About {
            build_id: "",
            protocol: None,
            stored: StoredFormats::default(),
        };
        let rows = texts(&page);
        assert_eq!(rows[0].1, "-");
        assert_eq!(rows[1].1, "-");
        for row in page.formats() {
            assert_eq!((row.saved, row.older), (None, false), "{}", row.label);
            assert_eq!(row.saved_text().as_str(), "-");
        }
        assert_eq!(page.call_to_action(), None);
    }

    #[test]
    fn only_a_format_before_this_firmwares_is_older() {
        for (stored, older) in [
            (StoredFormats::default(), false),
            (
                StoredFormats {
                    settings: Some(settings::FORMAT),
                    patches: Some(patch::FORMAT),
                },
                false,
            ),
            (
                StoredFormats {
                    settings: Some(settings::FORMAT + 1),
                    patches: Some(patch::FORMAT + 1),
                },
                false,
            ),
            (
                StoredFormats {
                    settings: Some(settings::FORMAT - 1),
                    patches: None,
                },
                true,
            ),
            (
                StoredFormats {
                    settings: None,
                    patches: Some(patch::FORMAT - 1),
                },
                true,
            ),
        ] {
            assert_eq!(stored.any_older(), older, "{stored:?}");
        }
    }

    #[test]
    fn the_call_to_action_says_what_to_do_the_settings_first() {
        let current = (Some(settings::FORMAT), Some(patch::FORMAT));
        assert_eq!(about(current.0, current.1).call_to_action(), None);
        // v0.8.0's settings, read with formats-0.8; v0.7.0's, never.
        let migrate = if cfg!(feature = "formats-0.8") {
            "PRESS RIGHT ENC TO MIGRATE"
        } else {
            "TOO OLD: SAVE IN SETUP"
        };
        for patches in [current.1, Some(1)] {
            assert_eq!(about(Some(5), patches).call_to_action(), Some(migrate));
            assert_eq!(
                about(Some(1), patches).call_to_action(),
                Some("TOO OLD: SAVE IN SETUP")
            );
        }
        let patches = about(current.0, Some(1)).call_to_action();
        if cfg!(feature = "formats-0.8") {
            assert_eq!(patches, Some("MIGRATE IN PATCH SAVE/LOAD"));
        } else {
            assert_eq!(patches, Some("TOO OLD: SEE PATCH SAVE/LOAD"));
        }
    }

    #[test]
    fn the_right_click_migrates_only_older_settings_this_build_reads() {
        let older = StoredFormats {
            settings: Some(settings::FORMAT - 1),
            patches: None,
        };
        let current = StoredFormats {
            settings: Some(settings::FORMAT),
            patches: Some(1),
        };
        // v0.8.0's, read with formats-0.8 alone.
        assert_eq!(
            update_page(&press(Button::RightEncoder), older),
            cfg!(feature = "formats-0.8").then_some(VersionOutcome::MigrateSettings)
        );
        assert_eq!(update_page(&press(Button::RightEncoder), current), None);
        let not_read = StoredFormats {
            settings: Some(1),
            patches: None,
        };
        assert_eq!(
            update_page(&press(Button::RightEncoder), not_read),
            None,
            "a format not read has nothing to migrate"
        );
        assert_eq!(
            update_page(&press(Button::LeftEncoder), current),
            Some(VersionOutcome::Close)
        );
        assert_eq!(
            update_notice(&press(Button::RightEncoder)),
            Some(NoticeOutcome::OpenVersion)
        );
        assert_eq!(
            update_notice(&press(Button::LeftEncoder)),
            Some(NoticeOutcome::Close)
        );
    }

    #[test]
    fn everything_fits_inside_the_frame() {
        let page = about(Some(1), Some(1));
        for row in &page.rows() {
            let width =
                FONT_5X8.proportional_width_of(row.label) + FONT_5X8.width_of(row.value.as_str());
            assert!(width + 2 * INSET + 4 <= WIDTH_I32, "{}", row.label);
        }
        // The table's columns, their header in the small font.
        let label = FONT_5X8.proportional_width_of("SETTINGS");
        assert!(INSET + label < SAVED_X - HEADER_FONT.width_of("SAVED") / 2);
        assert!(
            SAVED_X + HEADER_FONT.width_of("SAVED") / 2
                < LATEST_X - HEADER_FONT.width_of("LATEST") / 2
        );
        assert!(LATEST_X + HEADER_FONT.width_of("LATEST") / 2 <= WIDTH_I32 - INSET);
        // Two rows, the header, two formats, then the call to action
        // above the frame's bottom edge.
        let formats_end = FIRST_ROW + 5 * ROW_HEIGHT;
        let cta_top = HEIGHT_I32 - 2 - CTA_FONT.height();
        assert!(formats_end <= cta_top, "{formats_end} {cta_top}");
        for text in [
            "PRESS RIGHT ENC TO MIGRATE",
            "MIGRATE IN PATCH SAVE/LOAD",
            "TOO OLD: SAVE IN SETUP",
            "TOO OLD: SEE PATCH SAVE/LOAD",
        ] {
            assert!(CTA_FONT.width_of(text) <= WIDTH_I32 - 2 * INSET, "{text}");
        }
        // The version beside the name in the frame's top edge.
        let version = std::format!("v{}", super::VERSION);
        let title = FONT_5X8.width_of(super::NAME) + FONT_5X8.width_of(&version);
        assert!(
            6 + title + 4 * 2 + 6 <= WIDTH_I32,
            "name and version overlap"
        );
    }

    #[test]
    fn the_page_and_the_notice_draw() {
        let mut frame = FrameBuffer::new();
        render_page(&mut frame, &about(Some(1), Some(1)));
        assert!(frame.as_bytes().iter().any(|&byte| byte != 0));
        let mut notice = FrameBuffer::new();
        render_notice(&mut notice, about(Some(1), Some(1)).stored);
        assert_ne!(frame.as_bytes(), notice.as_bytes());
    }
}
