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
//! [`Blank`] keeps the first: an applet's `blank`, [`Unstarted::new`] and
//! [`App::start`] take one, and only this module can make one. The second
//! is kept by what a constant comes out as: an applet's `blank` gives an
//! [`Unstarted`], whose applet is out of reach but through
//! [`Unstarted::start`]; written in place, it comes out under an
//! [`UnstartedIn`], which starts the applet when it is dropped (revisions of
//! 2026-12-05).
//!
//! An applet not started exists bare in two places only, both here: inside
//! [`Unstarted::start`], and in the arms of `write_blank`, which hand it
//! straight to the guard; and in [`Instance::NOTHING`], which has nothing to
//! start. A token is made only by [`blank`], [`Unstarted::start`],
//! [`UnstartedIn`]'s `drop`, the arms of `write_blank` and
//! [`Instance::NOTHING`]: none returns or stores one.

use super::{
    AcidityApp, App, AppId, ContourApp, DiagnosticApp, EntropicApp, GfxDemoApp, Instance,
    MelodyApp, NotesApp, NothingApp, RatchetApp, RecorderApp, RhythmApp, ScopeApp, SupersawApp,
    ToneApp,
};

/// The right to make an applet not yet started (`blank`,
/// [`Unstarted::new`]) or to start one ([`App::start`]). Its field is private, so only this module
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
///
/// Nor can one be multiplied (`AGENTS.md`): never `Clone`, `Copy` or
/// `Default`, each of which would hand out a second token. Rustdoc does not
/// check a `compile_fail` test's error code, so this one, which compiles,
/// keeps the three below from passing on a path that no longer exists:
///
/// ```
/// let _ = core::any::type_name::<oc_core::apps::fresh::Blank>();
/// ```
///
/// ```compile_fail,E0277
/// fn clone_of<T: Clone>() {}
/// clone_of::<oc_core::apps::fresh::Blank>();
/// ```
///
/// ```compile_fail,E0277
/// fn copy_of<T: Copy>() {}
/// copy_of::<oc_core::apps::fresh::Blank>();
/// ```
///
/// ```compile_fail,E0277
/// fn default_of<T: Default>() {}
/// default_of::<oc_core::apps::fresh::Blank>();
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

impl<A> Unstarted<A> {
    /// `app`, the constant an applet's `blank` writes, kept from use until
    /// started.
    pub const fn new(app: A, _: Blank) -> Self {
        Self(app)
    }
}

impl<A: App> Unstarted<A> {
    /// The applet, started: the only way to it.
    pub fn start(mut self) -> A {
        self.0.start(&Blank(()));
        self.0
    }
}

/// What `make` (an applet's `blank`) gives, given the token it takes: what
/// an applet's `new` starts, by value, for the tests, the benches and
/// `Default`. The firmware's applets are made in place by
/// [`Instance::restart`] instead.
pub fn blank<A: App>(make: impl FnOnce(Blank) -> Unstarted<A>) -> Unstarted<A> {
    make(Blank(()))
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
// Each arm stores a constant straight into `instance`, arm by arm: a
// `match` assigned whole, or a `const fn` called at run time, is built
// aside first, and LLVM does not overlap the arms (issue #38). The constant
// is the whole `Instance`, tag included: `Instance::Kind(const { .. })` is
// assembled on the stack first when the applet sits behind padding (the
// constant, then the tag, then a copy with the padding), where a
// whole-enum constant is one copy from `.rodata`. Measurements:
// docs/plan/avancement/pile-38.md.
fn write_blank(instance: &mut Instance, id: AppId) -> UnstartedIn<'_> {
    match id {
        AppId::Diagnostic => {
            *instance = const { Instance::Diagnostic(DiagnosticApp::blank(Blank(())).0) };
        }
        AppId::Scope => *instance = const { Instance::Scope(ScopeApp::blank(Blank(())).0) },
        AppId::Gfx => *instance = const { Instance::Gfx(GfxDemoApp::blank(Blank(())).0) },
        AppId::Ratchet => *instance = const { Instance::Ratchet(RatchetApp::blank(Blank(())).0) },
        AppId::Tone => *instance = const { Instance::Tone(ToneApp::blank(Blank(())).0) },
        AppId::Supersaw => {
            *instance = const { Instance::Supersaw(SupersawApp::blank(Blank(())).0) };
        }
        AppId::Nothing => *instance = Instance::NOTHING,
        AppId::Melody => *instance = const { Instance::Melody(MelodyApp::blank(Blank(())).0) },
        AppId::Acidity => {
            *instance = const { Instance::Acidity(AcidityApp::blank(Blank(())).0) };
        }
        AppId::Rhythm => *instance = const { Instance::Rhythm(RhythmApp::blank(Blank(())).0) },
        AppId::Notes => *instance = const { Instance::Notes(NotesApp::blank(Blank(())).0) },
        AppId::Entropic => {
            *instance = const { Instance::Entropic(EntropicApp::blank(Blank(())).0) };
        }
        AppId::Recorder => {
            *instance = const { Instance::Recorder(RecorderApp::blank(Blank(())).0) };
        }
        AppId::Contour => {
            *instance = const { Instance::Contour(ContourApp::blank(Blank(())).0) };
        }
    }
    UnstartedIn(instance)
}

impl Instance {
    /// `NOTHING`: what an unused slot holds, and what a fresh instance is
    /// written over in place ([`Self::restart`]). The one constant applet
    /// not written through [`UnstartedIn`]: `NOTHING` has no state and its
    /// `start` does nothing, so this is what starting it would leave.
    pub const NOTHING: Self = Self::Nothing(NothingApp::blank(Blank(())).0);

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
