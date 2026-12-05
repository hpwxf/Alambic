//! The one way to a fresh applet (journal/D-057): its constant, written
//! where it lives, then started there.
//!
//! An applet is a constant (`blank`), so that it is written straight into
//! its slot rather than built on the stack and moved, which put a temporary
//! of every applet side by side in one frame (issue #38). Some of it cannot
//! be a constant (`MELODY` draws its sequence), so [`App::start`] computes
//! it once the applet is in place. Between the two, the applet must not run,
//! and the start must not be forgotten.
//!
//! [`Blank`] keeps the first: both `blank` and [`App::start`] take one, and
//! only this module can make one. The second is kept by what a constant
//! comes out as: [`Unstarted`] by value, whose applet is out of reach until
//! [`Unstarted::start`]; [`UnstartedIn`] in place, which starts the applet
//! when it is dropped. No path writes an applet's constant without one of
//! them (revision of 2026-12-05).
//!
//! A token is made only by [`blank`], [`Unstarted::start`],
//! [`UnstartedIn`]'s `drop`, the arms of `write_blank` and
//! [`Instance::NOTHING`]: none returns or stores one.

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

/// An applet written from its constant but not started: nothing can be
/// done with it but start it, the applet being out of reach until then.
///
/// ```compile_fail,E0616
/// // The applet inside cannot be taken without starting it.
/// use oc_core::apps::{fresh, melody::MelodyApp};
/// let _: MelodyApp = fresh::blank(MelodyApp::blank).0;
/// ```
#[derive(Debug)]
#[must_use = "an applet that is not started cannot be used: call `start`"]
pub struct Unstarted<A>(A);

impl<A: App> Unstarted<A> {
    /// The applet, started: the only way to it.
    pub fn start(mut self) -> A {
        self.0.start(&Blank(()));
        self.0
    }
}

/// The constant `make` gives, by value, not yet started: what an applet's
/// `new` starts, for the tests, the benches and `Default`. The firmware's
/// applets are made in place by [`Instance::restart`] instead.
pub fn blank<A: App>(make: impl FnOnce(Blank) -> A) -> Unstarted<A> {
    Unstarted(make(Blank(())))
}

/// An instance whose applet is written from its constant but not started:
/// dropping it starts the applet where it lives, so it cannot be left
/// unstarted. Only a pointer: it builds nothing on the stack.
#[derive(Debug)]
pub struct UnstartedIn<'a>(&'a mut Instance);

impl Drop for UnstartedIn<'_> {
    fn drop(&mut self) {
        self.0.app_mut().start(&Blank(()));
    }
}

/// Writes the constant of an applet of kind `id` over `instance`: the only
/// place an applet's constant is written in place, so every one comes out
/// as an [`UnstartedIn`].
//
// Each arm stores the applet's constant straight into `instance`, arm by
// arm: a `match` assigned whole, or a `const fn` called at run time, is
// built aside first, and LLVM does not overlap the arms (issue #38).
// Measurements: docs/plan/avancement/pile-38.md.
fn write_blank(instance: &mut Instance, id: AppId) -> UnstartedIn<'_> {
    match id {
        AppId::Diagnostic => {
            *instance = Instance::Diagnostic(const { DiagnosticApp::blank(Blank(())) });
        }
        AppId::Scope => *instance = Instance::Scope(const { ScopeApp::blank(Blank(())) }),
        AppId::Gfx => *instance = Instance::Gfx(const { GfxDemoApp::blank(Blank(())) }),
        AppId::Ratchet => *instance = Instance::Ratchet(const { RatchetApp::blank(Blank(())) }),
        AppId::Tone => *instance = Instance::Tone(const { ToneApp::blank(Blank(())) }),
        AppId::Supersaw => {
            *instance = Instance::Supersaw(const { SupersawApp::blank(Blank(())) });
        }
        AppId::Nothing => *instance = Instance::NOTHING,
        AppId::Melody => *instance = Instance::Melody(const { MelodyApp::blank(Blank(())) }),
        AppId::Acidity => {
            *instance = Instance::Acidity(const { AcidityApp::blank(Blank(())) });
        }
    }
    UnstartedIn(instance)
}

impl Instance {
    /// `NOTHING`: what an unused slot holds, and what a fresh instance is
    /// written over in place ([`Self::restart`]). The one constant applet
    /// not written through [`UnstartedIn`]: `NOTHING` has no state and its
    /// `start` does nothing, so this is what starting it would leave.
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
    #[inline(never)]
    pub fn restart(&mut self, id: AppId) {
        // Started as the guard goes, here.
        drop(write_blank(self, id));
    }
}
