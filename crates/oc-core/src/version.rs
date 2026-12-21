//! The page `VERSION` of the global page, and the notice the module shows
//! after its splash when what it holds is in a format older than this
//! firmware's (journal/D-new-version-page).
//!
//! The page says what runs, the firmware's name, version and commit and
//! the probe's protocol, and what is stored, the format of the settings and
//! the oldest of the patches, each beside the one this firmware writes. Its
//! right click migrates the settings, saving them again in the current
//! format; its left click leaves. The notice lists what is older, its right
//! click opens the page and its left one goes on to the applet.

use crate::buttons::ButtonEvents;
use crate::fmt::TextBuf;
use crate::framebuffer::{FrameBuffer, HEIGHT_I32, ROW_HEIGHT, WIDTH_I32};
use crate::gfx::{self, Ink, Point};
use crate::platform::Button;
use crate::text::fonts::FONT_5X8;
use crate::text::{self, Alignment, TextStyle};
use crate::{patch, settings};

/// The firmware's name, as the splash and the boot log start with it.
pub const NAME: &str = "O&C Alambic";

/// The firmware's version, `x.y.z`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The page's title, in the gap of its frame's top edge.
const TITLE: &str = "VERSION";

/// What the right gap says while the right click migrates the settings.
const MIGRATE: &str = "MIGRATE";

/// The notice's title.
const NOTICE_TITLE: &str = "OLDER FORMAT";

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

    /// Whether anything stored is older than this firmware's formats: the
    /// notice shows after the splash.
    #[must_use]
    pub const fn any_older(self) -> bool {
        self.settings_older() || self.patches_older()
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

/// One row of the page: its name, its value, whether it is older than this
/// firmware's.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    /// At the left.
    pub label: &'static str,
    /// At the right.
    pub value: TextBuf<VALUE_CAPACITY>,
    /// Drawn in inverse video.
    pub older: bool,
}

impl About {
    /// The page's rows, top to bottom.
    #[must_use]
    pub fn rows(&self) -> [Row; 5] {
        use core::fmt::Write as _;

        let stored = self.stored;
        let mut rows = [
            Row::new(NAME, false),
            Row::new("COMMIT", false),
            Row::new("USB PROTOCOL", false),
            Row::new("SETTINGS", stored.settings_older()),
            Row::new("PATCHES", stored.patches_older()),
        ];
        let [name, commit, protocol, settings_row, patches_row] = &mut rows;
        let _ = write!(name.value, "v{VERSION}");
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
        format_pair(&mut settings_row.value, stored.settings, settings::FORMAT);
        format_pair(&mut patches_row.value, stored.patches, patch::FORMAT);
        rows
    }
}

impl Row {
    /// A row without its value.
    const fn new(label: &'static str, older: bool) -> Self {
        Self {
            label,
            value: TextBuf::new(),
            older,
        }
    }
}

/// `stored/latest`, `-` for nothing stored.
fn format_pair(out: &mut TextBuf<VALUE_CAPACITY>, stored: Option<u8>, latest: u8) {
    use core::fmt::Write as _;

    let _ = match stored {
        Some(format) => write!(out, "{format}/{latest}"),
        None => write!(out, "-/{latest}"),
    };
}

/// What the page asks the engine to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionOutcome {
    /// Save the settings, in this firmware's format.
    MigrateSettings,
    /// Leave the page.
    Close,
}

/// Feeds one tick of panel input to the page: the left click leaves, the
/// right one migrates the settings when they are older, and does nothing
/// else.
#[must_use]
pub fn update_page(buttons: &ButtonEvents, stored: StoredFormats) -> Option<VersionOutcome> {
    if buttons.pressed(Button::LeftEncoder) {
        Some(VersionOutcome::Close)
    } else if buttons.pressed(Button::RightEncoder) && stored.settings_older() {
        Some(VersionOutcome::MigrateSettings)
    } else {
        None
    }
}

/// Draws the page: a frame, its title and, while the right click migrates,
/// `MIGRATE` in the gaps of its top edge, as the modulation page draws its
/// own (journal/D-036); a row per value, an older one in inverse video.
pub fn render_page(frame: &mut FrameBuffer, about: &About) {
    let right = if about.stored.settings_older() {
        MIGRATE
    } else {
        ""
    };
    render_frame(frame, TITLE, right);
    for (row, top) in about.rows().iter().zip((FIRST_ROW..).step_by(8)) {
        let style = if row.older {
            gfx::fill_rect(frame, 2, top, WIDTH_I32 - 4, ROW_HEIGHT, Ink::Lit);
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
        text::draw(
            frame,
            row.value.as_str(),
            Point::new(WIDTH_I32 - INSET, top),
            style.aligned(Alignment::Right),
        );
    }
}

/// What the notice asks the engine to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeOutcome {
    /// Open the page `VERSION`.
    OpenVersion,
    /// Go on to the applet.
    Close,
}

/// Feeds one tick of panel input to the notice.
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

/// Draws the notice: a frame, what is older as the page writes it
/// (`5/6`), and what each click does, the left one at the left.
pub fn render_notice(frame: &mut FrameBuffer, stored: StoredFormats) {
    render_frame(frame, NOTICE_TITLE, "");
    let lit = TextStyle::lit(&FONT_5X8);
    let mut top = FIRST_ROW + 4;
    for (older, label, format, latest) in [
        (
            stored.settings_older(),
            "SETTINGS",
            stored.settings,
            settings::FORMAT,
        ),
        (
            stored.patches_older(),
            "PATCHES",
            stored.patches,
            patch::FORMAT,
        ),
    ] {
        if older {
            let mut value = TextBuf::<VALUE_CAPACITY>::new();
            format_pair(&mut value, format, latest);
            text::draw(frame, label, Point::new(INSET, top), lit.proportional());
            text::draw(
                frame,
                value.as_str(),
                Point::new(WIDTH_I32 - INSET, top),
                lit.aligned(Alignment::Right),
            );
            top += ROW_HEIGHT;
        }
    }
    let bottom = HEIGHT_I32 - ROW_HEIGHT - 2;
    text::draw(
        frame,
        "LATER",
        Point::new(INSET, bottom),
        lit.proportional(),
    );
    text::draw(
        frame,
        TITLE,
        Point::new(WIDTH_I32 - INSET, bottom),
        lit.aligned(Alignment::Right),
    );
}

/// Clears the screen and draws a frame, `title` and `right` each in a gap of
/// its top edge, a pixel clear either side.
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
    use std::format;
    use std::string::String;

    use super::{
        About, FIRST_ROW, INSET, NAME, NoticeOutcome, StoredFormats, VERSION, VersionOutcome,
        render_notice, render_page, update_notice, update_page,
    };
    use crate::framebuffer::{FrameBuffer, ROW_HEIGHT, WIDTH_I32};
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

    fn texts(about: &About) -> [(&'static str, String, bool); 5] {
        about
            .rows()
            .map(|row| (row.label, row.value.as_str().to_owned(), row.older))
    }

    #[test]
    fn the_page_names_the_firmware_its_build_and_what_is_stored() {
        let older = settings::FORMAT - 1;
        let rows = texts(&about(Some(older), Some(1)));
        assert_eq!(rows[0], (NAME, format!("v{VERSION}"), false));
        assert_eq!(rows[1], ("COMMIT", "a1b2c3d-dirty".to_owned(), false));
        assert_eq!(rows[2], ("USB PROTOCOL", "23".to_owned(), false));
        assert_eq!(
            rows[3],
            ("SETTINGS", format!("{older}/{}", settings::FORMAT), true)
        );
        assert_eq!(rows[4], ("PATCHES", format!("1/{}", patch::FORMAT), true));
    }

    #[test]
    fn what_is_unknown_or_absent_reads_a_dash_and_is_not_older() {
        let rows = texts(&About {
            build_id: "",
            protocol: None,
            stored: StoredFormats::default(),
        });
        assert_eq!(rows[1].1, "-");
        assert_eq!(rows[2].1, "-");
        assert_eq!(
            rows[3],
            ("SETTINGS", format!("-/{}", settings::FORMAT), false)
        );
        assert_eq!(rows[4], ("PATCHES", format!("-/{}", patch::FORMAT), false));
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
    fn the_right_click_migrates_only_older_settings() {
        let older = StoredFormats {
            settings: Some(settings::FORMAT - 1),
            patches: None,
        };
        let current = StoredFormats {
            settings: Some(settings::FORMAT),
            patches: Some(1),
        };
        assert_eq!(
            update_page(&press(Button::RightEncoder), older),
            Some(VersionOutcome::MigrateSettings)
        );
        assert_eq!(update_page(&press(Button::RightEncoder), current), None);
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
    fn every_row_fits_inside_the_frame() {
        let rows = about(Some(1), Some(1)).rows();
        for row in &rows {
            let width =
                FONT_5X8.proportional_width_of(row.label) + FONT_5X8.width_of(row.value.as_str());
            assert!(width + 2 * INSET + 4 <= WIDTH_I32, "{}", row.label);
        }
        let last = FIRST_ROW + 4 * ROW_HEIGHT;
        assert!(
            last + ROW_HEIGHT < crate::framebuffer::HEIGHT_I32,
            "above the frame's bottom"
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
