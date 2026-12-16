//! The left encoder over an applet's settings (journal/D-069):
//! a list shown a page at a time stops at either end, one that fits on a
//! screen goes round.

use oc_core::apps::InputSnapshot;
use oc_core::apps::acidity::AcidityApp;
use oc_core::apps::catalyst::CatalystApp;
use oc_core::apps::contour::ContourApp;
use oc_core::apps::entropic::EntropicApp;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::mortar::MortarApp;
use oc_core::apps::notes::NotesApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::recorder::RecorderApp;
use oc_core::apps::rhythm::RhythmApp;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::apps::tone::{self, ToneApp};
use oc_core::testing::Standalone;

/// A tick with the left encoder turned by `detents`.
fn left(detents: i8) -> InputSnapshot {
    let mut input = InputSnapshot::default();
    input.controls.encoder_delta = [detents, 0];
    input.elapsed_micros = 1_000;
    input
}

/// Turns `app`'s left encoder back from its first setting, then forward,
/// one detent a tick, well past its last, and checks it stopped at both
/// ends: on the first page, then on page `last_page`, a detent more
/// leaving it there.
macro_rules! stops_at_both_ends {
    ($name:ident, $app:expr, $last_page:expr) => {
        #[test]
        fn $name() {
            let mut app = Standalone::new($app);
            assert_eq!(app.page(), 0, "the first page at start");
            app.update(&left(-1));
            assert_eq!(
                app.page(),
                0,
                "back from the first, no jump to the last page"
            );
            for _ in 0..64 {
                app.update(&left(1));
            }
            assert_eq!(app.page(), $last_page, "forward to the last page");
            app.update(&left(1));
            assert_eq!(
                app.page(),
                $last_page,
                "past the last, no jump to the first page"
            );
        }
    };
}

stops_at_both_ends!(ratchet_stops_at_both_ends, RatchetApp::new(), 1);
stops_at_both_ends!(melody_stops_at_both_ends, MelodyApp::new(), 3);
stops_at_both_ends!(notes_stops_at_both_ends, NotesApp::new(), 2);
stops_at_both_ends!(rhythm_stops_at_both_ends, RhythmApp::new(), 3);
stops_at_both_ends!(recorder_stops_at_both_ends, RecorderApp::new(), 2);
stops_at_both_ends!(catalyst_stops_at_both_ends, CatalystApp::new(), 2);
stops_at_both_ends!(supersaw_stops_at_both_ends, SupersawApp::new(), 1);
stops_at_both_ends!(acidity_stops_at_both_ends, AcidityApp::new(), 3);
stops_at_both_ends!(entropic_stops_at_both_ends, EntropicApp::new(), 2);
stops_at_both_ends!(contour_stops_at_both_ends, ContourApp::new(), 2);
stops_at_both_ends!(mortar_stops_at_both_ends, MortarApp::new(), 2);

#[test]
fn tone_on_one_page_goes_round() {
    let mut app = Standalone::new(ToneApp::new());
    assert_eq!(app.selected(), tone::Setting::Note);
    app.update(&left(-1));
    assert_eq!(
        app.selected(),
        tone::Setting::Level,
        "back from the first, the last"
    );
    app.update(&left(1));
    assert_eq!(
        app.selected(),
        tone::Setting::Note,
        "past the last, the first"
    );
}
