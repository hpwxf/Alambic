//! A fresh applet made in place is the one made by value (journal/D-057).
//!
//! The two paths differ on purpose: `Instance::restart` writes a whole-enum
//! constant in place and starts it there, an applet's `new`
//! starts its constant by value (`Unstarted::start`). Nothing but this keeps
//! them giving the same applet. The states are compared by their `Debug`
//! text: the applets do not implement `PartialEq`.

use oc_core::apps::acidity::AcidityApp;
use oc_core::apps::catalyst::CatalystApp;
use oc_core::apps::contour::ContourApp;
use oc_core::apps::diagnostic::DiagnosticApp;
use oc_core::apps::entropic::EntropicApp;
use oc_core::apps::gfx_demo::GfxDemoApp;
use oc_core::apps::melody::MelodyApp;
use oc_core::apps::mortar::MortarApp;
use oc_core::apps::notes::NotesApp;
use oc_core::apps::nothing::NothingApp;
use oc_core::apps::ratchet::RatchetApp;
use oc_core::apps::recorder::RecorderApp;
use oc_core::apps::rhythm::RhythmApp;
use oc_core::apps::scope::ScopeApp;
use oc_core::apps::supersaw::SupersawApp;
use oc_core::apps::tone::ToneApp;
use oc_core::apps::{AppId, Instance};

/// A fresh applet of kind `id` built by value, through its `new`:
/// exhaustive, so a new applet is added here or this does not compile.
fn by_value(id: AppId) -> Instance {
    match id {
        AppId::Diagnostic => Instance::Diagnostic(DiagnosticApp::new()),
        AppId::Scope => Instance::Scope(ScopeApp::new()),
        AppId::Gfx => Instance::Gfx(GfxDemoApp::new()),
        AppId::Ratchet => Instance::Ratchet(RatchetApp::new()),
        AppId::Tone => Instance::Tone(ToneApp::new()),
        AppId::Supersaw => Instance::Supersaw(SupersawApp::new()),
        AppId::Nothing => Instance::Nothing(NothingApp::new()),
        AppId::Melody => Instance::Melody(MelodyApp::new()),
        AppId::Acidity => Instance::Acidity(AcidityApp::new()),
        AppId::Rhythm => Instance::Rhythm(RhythmApp::new()),
        AppId::Notes => Instance::Notes(NotesApp::new()),
        AppId::Entropic => Instance::Entropic(EntropicApp::new()),
        AppId::Recorder => Instance::Recorder(RecorderApp::new()),
        AppId::Contour => Instance::Contour(ContourApp::new()),
        AppId::Catalyst => Instance::Catalyst(CatalystApp::new()),
        AppId::Mortar => Instance::Mortar(MortarApp::new()),
    }
}

#[test]
fn an_applet_made_in_place_is_the_one_made_by_value() {
    for id in AppId::ALL {
        let expected = format!("{:?}", by_value(id));
        assert_eq!(format!("{:?}", Instance::new(id)), expected, "{id:?}");
        for before in AppId::ALL {
            let mut instance = Instance::new(before);
            instance.restart(id);
            assert_eq!(format!("{instance:?}"), expected, "{id:?} over {before:?}");
        }
    }
}

#[test]
fn nothing_is_what_starting_it_would_leave() {
    assert_eq!(
        format!("{:?}", Instance::NOTHING),
        format!("{:?}", by_value(AppId::Nothing))
    );
}
