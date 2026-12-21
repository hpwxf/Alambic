//! The module's persistent settings, and how they are kept (journal/D-026,
//! D-028).
//!
//! [`Settings`] gathers everything the system settings screen edits: the
//! calibration, the screen and the encoder directions and acceleration, the
//! trigger delay, the screensaver's delay. The patch the module starts with
//! is the patch store's (journal/D-060), not a setting. It is encoded with
//! `postcard` behind a format byte, and kept in flash by
//! `sequential-storage`'s map over any `embedded-storage` [`NorFlash`]: wear
//! levelling, CRCs and repair after a power cut mid-write come from there,
//! not from code of our own.
//!
//! Every backend provides the flash (the Teensy's own, a file, a buffer) but
//! loads and saves through [`SettingsStore`], so the format and the fallback
//! to defaults are the same everywhere. VCV Rack keeps the settings in the
//! patch instead of a flash image, through [`encode`] and [`decode`], which
//! share the same format byte.
//!
//! Saving erases flash sectors and blocks for tens of milliseconds; it only
//! ever happens on an explicit request from the settings screen, outputs at
//! rest.

use core::ops::Range;

use embedded_storage_async::nor_flash::NorFlash;
use sequential_storage::cache::{Cache, Uncached};
use sequential_storage::map::{MapConfig, MapStorage, PostcardValue};
use serde::{Deserialize, Serialize};

use crate::acceleration::MAX_ACCELERATION;
use crate::calibration::Calibration;
use crate::engine::Engine;
use crate::platform::{AnalogIn, AnalogOut, Clock, Controls, DigitalIn, Display, ENCODERS};

/// Version of the stored format, also the map key it is stored under.
///
/// A change to [`Settings`] that `postcard` cannot read back (a field added,
/// removed or reordered) must bump this: settings stored in an older format
/// are then ignored, and the module falls back to [`Settings::DEFAULT`]
/// rather than misreading them, unless the previous format is still read and
/// converted for a while, which keeps a module's calibration across the
/// update. Format 5 drops the startup applet, the last patch taking its
/// place (journal/D-060). Format 6 adds the page the encoders' chord opens
/// (journal/D-075), format 7 the screensaver's delay (journal/D-070). The
/// formats of the releases before, and those written in development after
/// them, are read behind a feature each ([`reads`], journal/D-077).
pub const FORMAT: u8 = 7;

/// Whether this build reads settings stored in `format`: [`FORMAT`], and
/// those of the releases whose feature it has, with what was written in
/// development after each ([`crate::formats`]; with `formats-0.8`, format
/// 5, v0.8.0's, and format 6, written after it).
#[must_use]
pub const fn reads(format: u8) -> bool {
    format == FORMAT || crate::formats::reads_settings(format)
}

/// The acceleration a module starts with until set otherwise
/// (journal/D-059): noticeable, short of the strongest.
pub const DEFAULT_ACCELERATION: u8 = 2;

/// The longest trigger delay, in microseconds (journal/D-053).
pub const MAX_TRIGGER_DELAY_MICROS: u16 = 31_000;

/// The trigger delay the firmware starts with on a module never set up:
/// past the age of a CV conversion there (journal/D-055), so that an edge
/// is paired with a CV converted after it, through a cable as through a
/// route; the firmware checks at boot that its conversions are younger.
/// [`Settings::DEFAULT`] keeps no delay: the simulator and Rack read their
/// triggers and CVs at the same instant, so none is needed there.
pub const MODULE_TRIGGER_DELAY_MICROS: u16 = 1_000;

/// Size of one erasable sector of the settings flash, in bytes: the 4 KiB
/// sector of the Teensy 4.0's NOR flash.
pub const SECTOR_BYTES: u32 = 4_096;

/// Number of sectors the settings rotate through, for wear levelling.
pub const SECTORS: u32 = 4;

/// Size of the flash a backend provides for the settings, in bytes. The
/// store uses addresses `0..FLASH_BYTES` of the [`NorFlash`] it is given.
pub const FLASH_BYTES: u32 = SECTOR_BYTES * SECTORS;

/// Upper bound on one encoded settings record, format byte or map key
/// included, rounded up to any plausible flash word.
pub const ENCODED_MAX: usize = 256;

/// Screen preferences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplaySettings {
    /// Controller contrast (`0x81` command), 0 to 255.
    pub contrast: u8,
    /// Whether the picture is turned by 180°, for a module mounted upside
    /// down.
    pub rotated: bool,
    /// Columns to shift the picture by, relative to the controller's own
    /// offset ("Center Display" in the reference firmware).
    pub column_shift: i8,
}

impl DisplaySettings {
    /// What the display driver sets up on its own: contrast `0xCF`, upright,
    /// no shift.
    pub const DEFAULT: Self = Self {
        contrast: 0xCF,
        rotated: false,
        column_shift: 0,
    };
}

/// The page both encoder switches held together open on an applet's screen
/// (journal/D-075), as `SETUP`'s `ENC CHORD` sets it.
///
/// A new one goes last: `postcard` writes a variant by its rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordPage {
    /// The routing page, as a long `up` opens it.
    Routing,
    /// The global settings page, as a long `down` opens it.
    Global,
    /// The shared sources' list, `CLOCK & CELLS` of the global page.
    ClockCells,
    /// The screensaver, started at once.
    Screensaver,
    /// The patch page, `PATCH SAVE/LOAD` of the global page.
    Patches,
}

impl ChordPage {
    /// Every page, in the order `SETUP` walks them.
    pub const ALL: [Self; 5] = [
        Self::Routing,
        Self::Global,
        Self::ClockCells,
        Self::Screensaver,
        Self::Patches,
    ];

    /// How `SETUP` names it, within its value column.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Routing => "ROUTING",
            Self::Global => "GLOBAL",
            // The line of `GLOBAL` that opens it, `CLOCK & CELLS`, is
            // wider than the column; without its spaces it fits.
            // `SCREENSAVER` fits whole.
            Self::ClockCells => "CLOCK&CELLS",
            Self::Screensaver => "SCREENSAVER",
            Self::Patches => "PATCHES",
        }
    }

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// How long the panel goes untouched before the screensaver starts by
/// itself over an applet's screen (journal/D-070), as `SETUP`'s
/// `SCR SAVER` sets it.
///
/// A new one goes last: `postcard` writes a variant by its rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreensaverDelay {
    /// Never by itself: by hand or from the host only.
    Off,
    /// A minute.
    OneMinute,
    /// Two minutes.
    TwoMinutes,
    /// Five minutes.
    FiveMinutes,
    /// Ten minutes.
    TenMinutes,
    /// Thirty minutes.
    ThirtyMinutes,
    /// An hour.
    OneHour,
}

/// A minute, in microseconds.
const MINUTE_MICROS: u32 = 60_000_000;

impl ScreensaverDelay {
    /// Every delay, in the order `SETUP` walks them, shortest first after
    /// `OFF`.
    pub const ALL: [Self; 7] = [
        Self::Off,
        Self::OneMinute,
        Self::TwoMinutes,
        Self::FiveMinutes,
        Self::TenMinutes,
        Self::ThirtyMinutes,
        Self::OneHour,
    ];

    /// How `SETUP` names it, within its value column.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::OneMinute => "1 MIN",
            Self::TwoMinutes => "2 MIN",
            Self::FiveMinutes => "5 MIN",
            Self::TenMinutes => "10 MIN",
            Self::ThirtyMinutes => "30 MIN",
            Self::OneHour => "60 MIN",
        }
    }

    /// The time without a touch of the panel it waits, in microseconds:
    /// `None` for [`Self::Off`]. The longest fits a `u32`, which the engine
    /// counts in.
    #[must_use]
    pub const fn micros(self) -> Option<u32> {
        let minutes = match self {
            Self::Off => return None,
            Self::OneMinute => 1,
            Self::TwoMinutes => 2,
            Self::FiveMinutes => 5,
            Self::TenMinutes => 10,
            Self::ThirtyMinutes => 30,
            Self::OneHour => 60,
        };
        Some(minutes * MINUTE_MICROS)
    }

    /// Its place in [`Self::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

// `SETUP` walks the delays by their place: the list and the variants'
// order must agree.
const _: () = {
    let mut index = 0;
    while index < ScreensaverDelay::ALL.len() {
        assert!(
            ScreensaverDelay::ALL[index].index() == index,
            "a delay out of its place in the list"
        );
        index += 1;
    }
};

/// Everything the module remembers across power cycles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Calibration of every CV input and output.
    pub calibration: Calibration,
    /// Screen preferences.
    pub display: DisplaySettings,
    /// Whether each encoder's direction is reversed, left then right.
    pub encoder_reversed: [bool; ENCODERS],
    /// How late every applet sees its trigger inputs, in microseconds, so
    /// that a CV latched on a clock was converted after it and has settled
    /// (journal/D-053, D-055); at most [`MAX_TRIGGER_DELAY_MICROS`]. A time,
    /// not ticks, so that it keeps its meaning at any rate of the loop.
    pub trigger_delay_micros: u16,
    /// How much a fast turn of the right encoder enlarges its steps, `0`
    /// (off) to [`MAX_ACCELERATION`] (journal/D-059).
    pub encoder_acceleration: u8,
    /// The page the encoders' chord opens on an applet's screen
    /// (journal/D-075).
    pub encoder_chord: ChordPage,
    /// How long the panel goes untouched before the screensaver starts by
    /// itself (journal/D-070).
    pub screensaver_delay: ScreensaverDelay,
}

impl Settings {
    /// A module that has never been set up: factory calibration, upright
    /// screen, encoders as wired, accelerated by default, no screensaver
    /// but by hand.
    pub const DEFAULT: Self = Self {
        calibration: Calibration::FACTORY,
        display: DisplaySettings::DEFAULT,
        encoder_reversed: [false; ENCODERS],
        trigger_delay_micros: 0,
        encoder_acceleration: DEFAULT_ACCELERATION,
        encoder_chord: ChordPage::Global,
        screensaver_delay: ScreensaverDelay::Off,
    };

    /// The acceleration in force, within its range whatever was stored.
    #[must_use]
    pub fn acceleration(&self) -> u8 {
        self.encoder_acceleration.min(MAX_ACCELERATION)
    }

    /// These settings as read back from a flash or a Rack patch: a
    /// calibration no module has ([`Calibration::is_plausible`]) replaced
    /// by the factory one, as on a module never calibrated, the screen,
    /// the encoders and the trigger delay kept (journal/D-006). `true`
    /// when it was replaced.
    #[must_use]
    pub fn with_plausible_calibration(self) -> (Self, bool) {
        if self.calibration.is_plausible() {
            (self, false)
        } else {
            let settings = Self {
                calibration: Calibration::FACTORY,
                ..self
            };
            (settings, true)
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl PostcardValue<'_> for Settings {}

/// Encodes settings into `buffer`, format byte first; returns the length
/// used, or `None` if the buffer is too small ([`ENCODED_MAX`] always
/// suffices).
#[must_use]
pub fn encode(settings: &Settings, buffer: &mut [u8]) -> Option<usize> {
    let (format, body) = buffer.split_first_mut()?;
    *format = FORMAT;
    let used = postcard::to_slice(settings, body).ok()?.len();
    Some(used + 1)
}

/// Decodes settings written by [`encode`], or in an older format this
/// build reads through a release's feature ([`reads`]); `None` for anything else,
/// including settings in an older format. A calibration no module has
/// ([`Calibration::is_plausible`]) comes back as the factory one, the rest
/// of the record kept ([`Settings::with_plausible_calibration`]).
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<Settings> {
    let (&format, body) = bytes.split_first()?;
    decode_body(format, body).map(|settings| settings.with_plausible_calibration().0)
}

/// The settings `body` holds in `format`, as stored: [`FORMAT`], or one of
/// a release before converted (journal/D-077); `None` for
/// another format or bytes that do not read.
fn decode_body(format: u8, body: &[u8]) -> Option<Settings> {
    match format {
        FORMAT => postcard::from_bytes::<Settings>(body).ok(),
        _ => crate::formats::convert_settings(format, body),
    }
}

/// Why the settings could not be loaded or saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    /// The flash itself reported an error.
    Flash,
    /// The stored data is corrupted beyond what the store can repair.
    Corrupted,
    /// The settings flash is full; it should have been reclaimed, so this is
    /// a bug in the sizing.
    Full,
    /// The stored record could not be decoded as [`Settings`].
    Format,
    /// The storage crate reported an internal inconsistency.
    Internal,
}

impl StoreError {
    /// One word for a log, without the formatting machinery of `Debug`,
    /// which the firmware would otherwise carry for its log alone.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Flash => "flash error",
            Self::Corrupted => "corrupted",
            Self::Full => "full",
            Self::Format => "undecodable",
            Self::Internal => "internal error",
        }
    }
}

impl<E> From<sequential_storage::Error<E>> for StoreError {
    fn from(error: sequential_storage::Error<E>) -> Self {
        match error {
            sequential_storage::Error::Storage { .. } => Self::Flash,
            sequential_storage::Error::Corrupted { .. } => Self::Corrupted,
            sequential_storage::Error::FullStorage => Self::Full,
            sequential_storage::Error::SerializationError(_) => Self::Format,
            _ => Self::Internal,
        }
    }
}

/// Where the settings came from when the module started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOutcome {
    /// Settings were found and decoded.
    Loaded,
    /// Settings were found and decoded, but their calibration is one no
    /// module has ([`Calibration::is_plausible`]): the factory one in its
    /// place, the rest as stored.
    FactoryCalibration,
    /// Nothing stored yet: defaults in use.
    Empty,
    /// Only settings of this format, which this build does not read: the
    /// defaults in use, the format named for the backend's log.
    Unread(u8),
    /// The store failed; defaults in use, and the reason.
    Failed(StoreError),
}

impl LoadOutcome {
    /// One word for a log, without the formatting machinery of `Debug`:
    /// the format of [`Self::Unread`] and the error of [`Self::Failed`]
    /// are the log's to add.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Loaded => "loaded",
            Self::FactoryCalibration => "loaded, factory calibration",
            Self::Empty => "none stored, defaults",
            Self::Unread(_) => "format not read, defaults",
            Self::Failed(_) => "store failed, defaults",
        }
    }
}

/// No RAM cache: one record, read once at boot and written on request, does
/// not repay the bookkeeping.
type NoCache = Cache<Uncached, Uncached, Uncached, u8>;

/// The settings kept in a [`NorFlash`], at addresses `0..FLASH_BYTES`.
pub struct SettingsStore<F: NorFlash> {
    map: MapStorage<u8, F, NoCache>,
    buffer: [u8; ENCODED_MAX],
    /// The format of the settings last loaded, or found but not read; `None`
    /// before or for none: what the engine is told at start (journal/D-076).
    found: Option<u8>,
}

impl<F: NorFlash> core::fmt::Debug for SettingsStore<F> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SettingsStore").finish_non_exhaustive()
    }
}

impl<F: NorFlash> SettingsStore<F> {
    /// The flash range the store manages.
    const RANGE: Range<u32> = 0..FLASH_BYTES;

    /// Wraps a flash device. Nothing is read until [`Self::load`].
    pub const fn new(flash: F) -> Self {
        Self {
            map: MapStorage::new(flash, MapConfig::new(Self::RANGE), Cache::new_uncached()),
            buffer: [0; ENCODED_MAX],
            found: None,
        }
    }

    /// The format of the settings [`Self::load`] found, read or not
    /// ([`reads`]); `None` before it, or for none stored. What the engine is
    /// told at start ([`start`]), and keeps from then on.
    #[must_use]
    pub const fn stored_format(&self) -> Option<u8> {
        self.found
    }

    /// The most recently saved settings, `None` if there are none in a
    /// format this build reads ([`reads`]), as stored:
    /// [`Self::load_or_default`] checks their calibration. The highest
    /// format held wins, the current one first: one that is not read is
    /// reported ([`Self::stored_format`]), the defaults in use. A save writes the
    /// current format; the older keys stay, which the map carries over when
    /// it reclaims a sector.
    ///
    /// # Errors
    ///
    /// Returns an error if the flash fails or holds data the store cannot
    /// make sense of.
    pub fn load(&mut self) -> Result<Option<Settings>, StoreError> {
        // Every key fetched as bytes, then decoded: one read, whose future
        // sits once in the frame on the firmware's start, the deepest path
        // of its stack (journal/D-038). Formats start at 1.
        for format in (1..=FORMAT).rev() {
            let fetched =
                embassy_futures::block_on(self.map.fetch_item::<&[u8]>(&mut self.buffer, &format))?;
            if let Some(body) = fetched {
                self.found = Some(format);
                if !reads(format) {
                    return Ok(None);
                }
                return decode_body(format, body)
                    .map(Some)
                    .ok_or(StoreError::Format);
            }
        }
        self.found = None;
        Ok(None)
    }

    /// Loads the settings, falling back to [`Settings::DEFAULT`] whatever
    /// went wrong, and to the factory calibration alone for one no module
    /// has ([`Settings::with_plausible_calibration`]): a module must always
    /// start, and the outcome says why it may have started unconfigured.
    pub fn load_or_default(&mut self) -> (Settings, LoadOutcome) {
        match self.load() {
            Ok(Some(settings)) => match settings.with_plausible_calibration() {
                (settings, false) => (settings, LoadOutcome::Loaded),
                (settings, true) => (settings, LoadOutcome::FactoryCalibration),
            },
            Ok(None) => match self.found {
                Some(format) => (Settings::DEFAULT, LoadOutcome::Unread(format)),
                None => (Settings::DEFAULT, LoadOutcome::Empty),
            },
            Err(error) => (Settings::DEFAULT, LoadOutcome::Failed(error)),
        }
    }

    /// Saves the settings; they replace the previous ones only once fully
    /// written, so a power cut leaves either the old or the new settings.
    ///
    /// # Errors
    ///
    /// Returns an error if the flash fails or the store is inconsistent.
    pub fn save(&mut self, settings: &Settings) -> Result<(), StoreError> {
        embassy_futures::block_on(self.map.store_item(&mut self.buffer, &FORMAT, settings))?;
        Ok(())
    }

    /// The flash device, for a host that mirrors it elsewhere (a file).
    pub const fn flash(&mut self) -> &mut F {
        self.map.flash()
    }
}

/// Starts `engine` on the settings `store` holds, `defaults` in place of
/// none or of a store that failed, and tells it their format: the one way
/// every backend with a store starts, as [`crate::patch::store::start`] for
/// the patches. What the load came to, for the backend's log.
pub fn start<A, O, D, C, K, S, F>(
    engine: &mut Engine<A, O, D, C, K, S>,
    store: &mut SettingsStore<F>,
    defaults: Settings,
) -> LoadOutcome
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
    F: NorFlash,
{
    let (settings, outcome) = store.load_or_default();
    engine.set_stored_settings_format(store.stored_format());
    engine.apply_settings(match outcome {
        LoadOutcome::Loaded | LoadOutcome::FactoryCalibration => settings,
        LoadOutcome::Empty | LoadOutcome::Unread(_) | LoadOutcome::Failed(_) => defaults,
    });
    outcome
}

/// Starts `engine` on the settings of `document`, which a backend without a
/// store keeps in its own (VCV Rack's patch), and tells it their format,
/// its first byte, even when this build does not read it
/// (journal/D-077); a damaged document shows as its format
/// too. Whether they were applied.
pub fn start_from_document<A, O, D, C, K, S>(
    engine: &mut Engine<A, O, D, C, K, S>,
    document: &[u8],
) -> bool
where
    A: AnalogIn,
    O: AnalogOut,
    D: DigitalIn,
    C: Controls,
    K: Clock,
    S: Display,
{
    engine.set_stored_settings_format(document.first().copied());
    let Some(settings) = decode(document) else {
        return false;
    };
    engine.apply_settings(settings);
    true
}

#[cfg(test)]
mod tests {
    use super::{
        ChordPage, DisplaySettings, ENCODED_MAX, FORMAT, LoadOutcome, MAX_TRIGGER_DELAY_MICROS,
        ScreensaverDelay, Settings, SettingsStore, StoreError, decode, encode, reads,
    };
    use crate::calibration::{Calibration, CvInputCalibration, CvOutputCalibration};
    use crate::testing::MemoryFlash;

    #[test]
    fn every_outcome_and_error_has_a_word_of_its_own_for_the_log() {
        let errors = [
            StoreError::Flash,
            StoreError::Corrupted,
            StoreError::Full,
            StoreError::Format,
            StoreError::Internal,
        ];
        let outcomes = [
            LoadOutcome::Loaded,
            LoadOutcome::FactoryCalibration,
            LoadOutcome::Empty,
            LoadOutcome::Unread(5),
            LoadOutcome::Failed(StoreError::Flash),
        ];
        let errors = errors.map(StoreError::word);
        let outcomes = outcomes.map(LoadOutcome::word);
        for words in [&errors[..], &outcomes[..]] {
            for (at, word) in words.iter().enumerate() {
                assert_ne!(word.len(), 0);
                assert!(!words[..at].contains(word), "{word} twice");
            }
        }
    }

    /// Settings with every field away from its default, and as wide as the
    /// encoding can make them, the calibration still one a module could
    /// have: inverting, so a slope as negative as it goes and a table
    /// falling from the top code.
    fn unusual() -> Settings {
        let mut falling = [u16::MAX; 11];
        for (code, step) in falling.iter_mut().zip(0..) {
            *code -= step;
        }
        Settings {
            calibration: Calibration {
                inputs: [CvInputCalibration {
                    zero_code: i32::MIN,
                    nanovolts_per_code: i32::MIN,
                }; 4],
                outputs: [CvOutputCalibration { codes: falling }; 4],
            },
            display: DisplaySettings {
                contrast: 0x10,
                rotated: true,
                column_shift: -2,
            },
            encoder_reversed: [true, false],
            trigger_delay_micros: MAX_TRIGGER_DELAY_MICROS,
            encoder_acceleration: 0,
            encoder_chord: ChordPage::Patches,
            screensaver_delay: ScreensaverDelay::OneHour,
        }
    }

    /// The format v0.8.0 wrote (journal/D-077).
    const FORMAT_V5: u8 = 5;

    /// The fields of format 5, in its order: without the chord. The test's
    /// own, so that it stands without the feature that reads it.
    #[derive(serde::Serialize)]
    struct V5 {
        calibration: Calibration,
        display: DisplaySettings,
        encoder_reversed: [bool; 2],
        trigger_delay_micros: u16,
        encoder_acceleration: u8,
    }

    /// `settings` as format 5 held them, without the chord.
    fn as_v5(settings: Settings) -> V5 {
        V5 {
            calibration: settings.calibration,
            display: settings.display,
            encoder_reversed: settings.encoder_reversed,
            trigger_delay_micros: settings.trigger_delay_micros,
            encoder_acceleration: settings.encoder_acceleration,
        }
    }

    /// Stores `unusual()` as format 5 wrote it, under `key`.
    fn store_v5(store: &mut SettingsStore<MemoryFlash>, key: u8) {
        let mut bytes = [0; ENCODED_MAX];
        let used = postcard::to_slice(&as_v5(unusual()), &mut bytes)
            .unwrap()
            .len();
        let record: &[u8] = &bytes[..used];
        embassy_futures::block_on(store.map.store_item(&mut store.buffer, &key, &record)).unwrap();
    }

    /// `unusual()` as read back from format 5: the chord and the
    /// screensaver's delay at their defaults.
    fn unusual_from_v5() -> Settings {
        Settings {
            encoder_chord: Settings::DEFAULT.encoder_chord,
            screensaver_delay: Settings::DEFAULT.screensaver_delay,
            ..unusual()
        }
    }

    /// The format written in development after v0.8.0, before the
    /// screensaver's delay (journal/D-077): read with v0.8.0's.
    const FORMAT_V6: u8 = 6;

    /// The fields of format 6, in its order: without the screensaver's
    /// delay. The test's own, as [`V5`].
    #[derive(serde::Serialize)]
    struct V6 {
        calibration: Calibration,
        display: DisplaySettings,
        encoder_reversed: [bool; 2],
        trigger_delay_micros: u16,
        encoder_acceleration: u8,
        encoder_chord: ChordPage,
    }

    /// `settings` as format 6 held them, without the screensaver's delay.
    fn as_v6(settings: Settings) -> V6 {
        V6 {
            calibration: settings.calibration,
            display: settings.display,
            encoder_reversed: settings.encoder_reversed,
            trigger_delay_micros: settings.trigger_delay_micros,
            encoder_acceleration: settings.encoder_acceleration,
            encoder_chord: settings.encoder_chord,
        }
    }

    /// Stores `unusual()` as format 6 wrote it, under its key.
    fn store_v6(store: &mut SettingsStore<MemoryFlash>) {
        let mut bytes = [0; ENCODED_MAX];
        let used = postcard::to_slice(&as_v6(unusual()), &mut bytes)
            .unwrap()
            .len();
        let record: &[u8] = &bytes[..used];
        embassy_futures::block_on(store.map.store_item(&mut store.buffer, &FORMAT_V6, &record))
            .unwrap();
    }

    /// `unusual()` as read back from format 6: the screensaver's delay
    /// `OFF`, everything else as stored, the calibration first.
    fn unusual_from_v6() -> Settings {
        Settings {
            screensaver_delay: ScreensaverDelay::Off,
            ..unusual()
        }
    }

    #[test]
    fn a_store_of_format_6_is_told_and_read_with_formats_0_8_alone() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        store_v6(&mut store);
        assert_eq!(store.load().unwrap().is_some(), reads(FORMAT_V6));
        assert_eq!(store.stored_format(), Some(FORMAT_V6), "told either way");
        if !cfg!(feature = "formats-0.8") {
            assert_eq!(
                store.load_or_default().1,
                LoadOutcome::Unread(FORMAT_V6),
                "the defaults, not a misreading"
            );
        }
    }

    #[cfg(feature = "formats-0.8")]
    #[test]
    fn settings_of_format_6_load_with_the_delay_off_and_the_calibration_kept() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        store_v6(&mut store);
        assert_eq!(store.load(), Ok(Some(unusual_from_v6())));
        assert_eq!(store.stored_format(), Some(FORMAT_V6), "told, for VERSION");
        assert_eq!(
            store.load_or_default(),
            (unusual_from_v6(), LoadOutcome::Loaded),
            "a module's calibration, not the factory one"
        );
        // Saved again, in the current format, which wins from then on.
        store.save(&unusual()).unwrap();
        let mut again = SettingsStore::new(store.map.flash().clone());
        assert_eq!(again.load(), Ok(Some(unusual())));
        assert_eq!(again.stored_format(), Some(FORMAT));
    }

    #[test]
    fn settings_of_format_6_decode_with_the_delay_off_or_not_at_all() {
        let mut buffer = [0; ENCODED_MAX];
        buffer[0] = FORMAT_V6;
        let used = postcard::to_slice(&as_v6(unusual()), &mut buffer[1..])
            .unwrap()
            .len();
        let decoded = decode(&buffer[..=used]);
        assert_eq!(reads(FORMAT_V6), cfg!(feature = "formats-0.8"));
        if cfg!(feature = "formats-0.8") {
            assert_eq!(decoded, Some(unusual_from_v6()));
        } else {
            assert_eq!(decoded, None, "read with formats-0.8 alone");
        }
    }

    #[test]
    fn the_store_tells_the_format_it_found() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        assert_eq!(store.stored_format(), None);
        assert_eq!(store.load(), Ok(None));
        assert_eq!(store.stored_format(), None, "nothing stored");
        store_v5(&mut store, FORMAT_V5);
        // Read with the feature `formats-0.8`, told either way.
        assert_eq!(store.load().unwrap().is_some(), reads(FORMAT_V5));
        assert_eq!(store.stored_format(), Some(FORMAT_V5));
        store.save(&unusual()).unwrap();
        let mut again = SettingsStore::new(store.map.flash().clone());
        assert!(again.load().unwrap().is_some());
        assert_eq!(again.stored_format(), Some(FORMAT));
    }

    #[test]
    fn the_chord_names_the_cells_page_as_the_global_page_does() {
        // `GLOBAL`'s line reads `CLOCK & CELLS` (journal/D-054,
        // R13); the value column holds its words without the
        // spaces.
        assert_eq!(ChordPage::ClockCells.label(), "CLOCK&CELLS");
    }

    #[cfg(feature = "formats-0.8")]
    #[test]
    fn settings_of_format_5_load_with_the_chord_at_its_default() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        store_v5(&mut store, FORMAT_V5);
        assert_eq!(
            store.load(),
            Ok(Some(unusual_from_v5())),
            "calibration kept"
        );
        // Saved again, in the current format, which wins from then on.
        let saved = Settings {
            encoder_chord: ChordPage::Routing,
            ..unusual()
        };
        store.save(&saved).unwrap();
        assert_eq!(store.load(), Ok(Some(saved)));
    }

    #[test]
    fn settings_of_format_5_decode_with_the_chord_at_its_default_or_not_at_all() {
        let mut buffer = [0; ENCODED_MAX];
        buffer[0] = FORMAT_V5;
        let used = postcard::to_slice(&as_v5(unusual()), &mut buffer[1..])
            .unwrap()
            .len();
        let decoded = decode(&buffer[..=used]);
        if cfg!(feature = "formats-0.8") {
            assert_eq!(decoded, Some(unusual_from_v5()));
        } else {
            assert_eq!(decoded, None, "v0.8.0's, read with formats-0.8 alone");
        }
    }

    #[test]
    fn the_widest_settings_fit_the_encoding_bound() {
        let mut buffer = [0; ENCODED_MAX];
        let used = encode(&unusual(), &mut buffer).unwrap();
        // One more byte for the map key, the rest for the flash word rounding.
        assert!(used + 1 + 8 <= ENCODED_MAX, "{used} bytes");
    }

    #[test]
    fn encoding_round_trips() {
        let mut buffer = [0; ENCODED_MAX];
        for settings in [Settings::DEFAULT, unusual()] {
            let used = encode(&settings, &mut buffer).unwrap();
            assert_eq!(decode(&buffer[..used]), Some(settings));
        }
    }

    #[test]
    fn another_format_or_garbage_is_not_decoded() {
        let mut buffer = [0; ENCODED_MAX];
        let used = encode(&unusual(), &mut buffer).unwrap();
        buffer[0] = FORMAT + 1;
        assert_eq!(decode(&buffer[..used]), None);
        assert_eq!(decode(&[]), None);
        assert_eq!(decode(&[FORMAT]), None);
        assert_eq!(decode(&[FORMAT, 0xFF, 0xFF]), None);
    }

    #[test]
    fn settings_of_a_format_not_read_are_ignored_and_told() {
        for older in 1..FORMAT_V5 {
            let mut store = SettingsStore::new(MemoryFlash::erased());
            store_v5(&mut store, older);
            assert!(!reads(older));
            assert_eq!(store.load(), Ok(None), "the defaults, not a misreading");
            assert_eq!(store.stored_format(), Some(older), "told");
            assert_eq!(
                store.load_or_default().1,
                LoadOutcome::Unread(older),
                "named for the log"
            );
        }
    }

    #[test]
    fn the_most_recent_key_wins_over_an_older_one() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        store_v5(&mut store, 1);
        store.save(&unusual()).unwrap();
        let mut again = SettingsStore::new(store.map.flash().clone());
        assert_eq!(again.load(), Ok(Some(unusual())));
        assert_eq!(again.stored_format(), Some(FORMAT));
    }

    /// The default settings, their calibration changed by `change`.
    fn calibrated(change: impl FnOnce(&mut Calibration)) -> Settings {
        let mut settings = Settings::DEFAULT;
        change(&mut settings.calibration);
        settings
    }

    /// Calibrations no module has: both stages invert, and a slope of
    /// zero reads every level as 0 V.
    fn implausible() -> [Settings; 5] {
        [
            calibrated(|c| c.inputs[1].nanovolts_per_code = 2_441_406),
            calibrated(|c| c.inputs[2].nanovolts_per_code = 0),
            calibrated(|c| c.outputs[3] = CvOutputCalibration::linear(40_000, 6_553_000)),
            calibrated(|c| c.outputs[0].codes = [30_000; 11]),
            calibrated(|c| c.outputs[1].codes.swap(4, 5)),
        ]
    }

    /// `settings`, its calibration the factory's.
    fn with_factory_calibration(settings: Settings) -> Settings {
        Settings {
            calibration: Calibration::FACTORY,
            ..settings
        }
    }

    #[test]
    fn a_calibration_no_module_has_is_decoded_as_the_factory_one() {
        let mut buffer = [0; ENCODED_MAX];
        for (index, mut settings) in implausible().into_iter().enumerate() {
            settings.display.contrast = 0x10;
            let used = encode(&settings, &mut buffer).unwrap();
            assert_eq!(
                decode(&buffer[..used]),
                Some(with_factory_calibration(settings)),
                "calibration {index}: the rest of the record kept"
            );
        }
        // Points clamped flat at an end of the DAC's range are a module's.
        let clamped =
            calibrated(|c| c.outputs[2] = CvOutputCalibration::linear(30_000, -6_000_000));
        let used = encode(&clamped, &mut buffer).unwrap();
        assert_eq!(decode(&buffer[..used]), Some(clamped));
    }

    #[test]
    fn a_stored_calibration_no_module_has_loads_as_the_factory_one() {
        for mut settings in implausible() {
            settings.display.contrast = 0x10;
            settings.encoder_reversed = [true, false];
            let mut store = SettingsStore::new(MemoryFlash::erased());
            store.save(&settings).unwrap();
            assert_eq!(
                store.load_or_default(),
                (
                    with_factory_calibration(settings),
                    LoadOutcome::FactoryCalibration
                )
            );
        }
    }

    #[test]
    fn a_blank_flash_starts_with_the_defaults() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        assert_eq!(store.load(), Ok(None));
        assert_eq!(
            store.load_or_default(),
            (Settings::DEFAULT, LoadOutcome::Empty)
        );
    }

    #[test]
    fn saved_settings_survive_a_power_cycle() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        store.save(&unusual()).unwrap();

        // A fresh store over the same bytes is a module after power-up.
        let image = *store.flash().as_bytes();
        let mut restarted = SettingsStore::new(MemoryFlash::from_image(image));
        assert_eq!(
            restarted.load_or_default(),
            (unusual(), LoadOutcome::Loaded)
        );
    }

    #[test]
    fn the_latest_save_wins_and_many_saves_wrap_around_the_sectors() {
        let mut store = SettingsStore::new(MemoryFlash::erased());
        let mut settings = Settings::DEFAULT;
        // Far more saves than fit in the flash at once: sectors must be
        // reclaimed as they fill.
        for contrast in 0..=255u8 {
            settings.display.contrast = contrast;
            store.save(&settings).unwrap();
        }
        for round in 0..200u8 {
            settings.display.contrast = round;
            store.save(&settings).unwrap();
        }
        assert_eq!(store.load(), Ok(Some(settings)));
        assert!(store.flash().erase_count() > 0, "sectors were reclaimed");
    }

    #[test]
    fn foreign_data_falls_back_to_the_defaults() {
        // Whatever another firmware left in the sectors (here: a pattern that
        // is neither erased flash nor a valid page), the module still starts.
        let mut image = [0u8; super::FLASH_BYTES as usize];
        for (index, byte) in image.iter_mut().enumerate() {
            *byte = u8::try_from(index % 251).unwrap();
        }
        let mut store = SettingsStore::new(MemoryFlash::from_image(image));
        let (settings, _) = store.load_or_default();
        assert_eq!(settings, Settings::DEFAULT);

        // And the first save over it must still succeed and read back.
        store.save(&unusual()).unwrap();
        assert_eq!(store.load(), Ok(Some(unusual())));
    }
}
