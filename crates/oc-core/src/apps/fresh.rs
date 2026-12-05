//! The one way to a fresh applet (journal/D-057): its constant, written
//! where it lives, then started there.
//!
//! An applet is a constant (`blank`), so that it is written straight into
//! its slot rather than built on the stack and moved, which put a temporary
//! of every applet side by side in one frame (issue #38). Some of it cannot
//! be a constant (`MELODY` draws its sequence), so [`App::start`] computes
//! it once the applet is in place. Between the two, the applet must not run.
//!
//! [`Blank`] is what keeps it so: both `blank` and [`App::start`] take one,
//! and only this module can make one. Everything that makes an applet is
//! here, and every path through it starts the applet it makes.

use super::{
    AcidityApp, App, AppId, DiagnosticApp, GfxDemoApp, Instance, MelodyApp, NothingApp, RatchetApp,
    ScopeApp, SupersawApp, ToneApp,
};

/// The right to hold an applet not yet started: to make one (`blank`) or
/// to start one ([`App::start`]). Its field is private, so only this module
/// makes one; it must never become `Clone`, `Copy` or `Default`, or it would
/// leak (journal/D-057).
///
/// Outside this module, neither can be had:
///
/// ```compile_fail,E0603
/// // No token: its field is private.
/// let _ = oc_core::apps::fresh::Blank(());
/// ```
///
/// ```compile_fail,E0603
/// // So no applet that has not been started, nor a second start.
/// use oc_core::apps::melody::MelodyApp;
/// let _ = MelodyApp::blank(oc_core::apps::fresh::Blank(()));
/// ```
#[derive(Debug)]
pub struct Blank(());

/// The applet `blank` makes, started: what an applet's `new` gives, by
/// value, for the tests, the benches and `Default`. The firmware's applets
/// are made in place by [`Instance::restart`] instead.
pub fn started<A: App>(blank: impl FnOnce(Blank) -> A) -> A {
    let mut app = blank(Blank(()));
    app.start(&Blank(()));
    app
}

impl Instance {
    /// `NOTHING`: what an unused slot holds, and what a fresh instance is
    /// written over in place ([`Self::restart`]). `NOTHING` has no state, so
    /// its `start` has nothing to do: this constant is what starting it
    /// would leave.
    pub const NOTHING: Self = Self::Nothing(NothingApp::blank(Blank(())));

    /// A fresh applet of kind `id`, as it starts.
    #[must_use]
    pub fn new(id: AppId) -> Self {
        let mut instance = Self::NOTHING;
        instance.restart(id);
        instance
    }

    /// Replaces the applet with a fresh one of kind `id`, started.
    // One copy for every caller: inlined, each would build all the applets.
    //
    // Each arm stores the applet's constant straight into `self`, arm by
    // arm: a `match` assigned whole, or a `const fn` called at run time, is
    // built aside first, and LLVM does not overlap the arms (issue #38).
    // Then the applet is started where it now lives. Measurements:
    // docs/plan/avancement/pile-38.md.
    #[inline(never)]
    pub fn restart(&mut self, id: AppId) {
        match id {
            AppId::Diagnostic => {
                *self = Self::Diagnostic(const { DiagnosticApp::blank(Blank(())) });
            }
            AppId::Scope => *self = Self::Scope(const { ScopeApp::blank(Blank(())) }),
            AppId::Gfx => *self = Self::Gfx(const { GfxDemoApp::blank(Blank(())) }),
            AppId::Ratchet => *self = Self::Ratchet(const { RatchetApp::blank(Blank(())) }),
            AppId::Tone => *self = Self::Tone(const { ToneApp::blank(Blank(())) }),
            AppId::Supersaw => {
                *self = Self::Supersaw(const { SupersawApp::blank(Blank(())) });
            }
            AppId::Nothing => *self = Self::NOTHING,
            AppId::Melody => *self = Self::Melody(const { MelodyApp::blank(Blank(())) }),
            AppId::Acidity => *self = Self::Acidity(const { AcidityApp::blank(Blank(())) }),
        }
        self.app_mut().start(&Blank(()));
    }
}
