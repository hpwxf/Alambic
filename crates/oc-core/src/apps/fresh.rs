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
//! [`Unstarted::start`]; written in place, by `write_fresh`, which writes
//! the constant through a function nested in it, then starts the applet, and
//! returns nothing, as `critical_section::with` acquires and releases
//! around its closure: nothing not started is handed out, so nothing can
//! be forgotten, and a `return` in the writing comes back to the start.
//!
//! An applet not started exists bare in these places only, all here:
//! inside [`Unstarted::start`]; inside `write_fresh`, between its write and
//! its start; in [`Instance::NOTHING`], which has nothing to start; and in
//! this module's tests. A token is made only by [`blank`],
//! [`Unstarted::start`], `write_fresh`, [`Instance::NOTHING`] and those
//! tests: none returns or stores one.

use super::{
    AcidityApp, App, AppId, CatalystApp, ContourApp, DiagnosticApp, EntropicApp, GfxDemoApp,
    Instance, MelodyApp, MortarApp, NotesApp, NothingApp, RatchetApp, RecorderApp, RhythmApp,
    ScopeApp, SupersawApp, ToneApp,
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

/// Writes the constant of an applet of kind `id` over `instance`, then
/// starts it there: the only place an applet's constant is written in
/// place. The writing is a function of its own, nested here so that
/// nothing else can call it: a `return` in one of its arms leaves it, not
/// this, so every way out goes through the start.
fn write_fresh(instance: &mut Instance, id: AppId) {
    // Each arm stores a constant straight into `instance`, arm by arm: a
    // `match` assigned whole, or a `const fn` called at run time, is built
    // aside first, and LLVM does not overlap the arms (issue #38). The
    // constant is the whole `Instance`, tag included:
    // `Instance::Kind(const { .. })` is assembled on the stack first when
    // the applet sits behind padding (the constant, then the tag, then a
    // copy with the padding), where a whole-enum constant is one copy from
    // `.rodata`. Measurements: docs/plan/avancement/pile-38.md.
    fn write(instance: &mut Instance, id: AppId) {
        match id {
            AppId::Diagnostic => {
                *instance = const { Instance::Diagnostic(DiagnosticApp::blank(Blank(())).0) };
            }
            AppId::Scope => *instance = const { Instance::Scope(ScopeApp::blank(Blank(())).0) },
            AppId::Gfx => *instance = const { Instance::Gfx(GfxDemoApp::blank(Blank(())).0) },
            AppId::Ratchet => {
                *instance = const { Instance::Ratchet(RatchetApp::blank(Blank(())).0) };
            }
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
            AppId::Catalyst => {
                *instance = const { Instance::Catalyst(CatalystApp::blank(Blank(())).0) };
            }
            AppId::Mortar => {
                *instance = const { Instance::Mortar(MortarApp::blank(Blank(())).0) };
            }
        }
    }

    write(instance, id);
    instance.app_mut().start(&Blank(()));
}

impl Instance {
    /// `NOTHING`: what an unused slot holds, and what a fresh instance is
    /// written over in place ([`Self::restart`]). The one constant applet
    /// not written by `write_fresh`: `NOTHING` has no state and its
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
        write_fresh(self, id);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use std::format;
    use std::string::String;

    use super::{
        AcidityApp, AppId, Blank, CatalystApp, ContourApp, DiagnosticApp, EntropicApp, GfxDemoApp,
        Instance, MelodyApp, MortarApp, NotesApp, RatchetApp, RecorderApp, RhythmApp, ScopeApp,
        SupersawApp, ToneApp,
    };

    /// The `Debug` text of an applet of kind `id` as its constant writes
    /// it, not started: exhaustive, so a new applet is added here or this
    /// does not compile.
    fn constant(id: AppId) -> String {
        let instance = match id {
            AppId::Diagnostic => Instance::Diagnostic(DiagnosticApp::blank(Blank(())).0),
            AppId::Scope => Instance::Scope(ScopeApp::blank(Blank(())).0),
            AppId::Gfx => Instance::Gfx(GfxDemoApp::blank(Blank(())).0),
            AppId::Ratchet => Instance::Ratchet(RatchetApp::blank(Blank(())).0),
            AppId::Tone => Instance::Tone(ToneApp::blank(Blank(())).0),
            AppId::Supersaw => Instance::Supersaw(SupersawApp::blank(Blank(())).0),
            AppId::Nothing => Instance::NOTHING,
            AppId::Melody => Instance::Melody(MelodyApp::blank(Blank(())).0),
            AppId::Acidity => Instance::Acidity(AcidityApp::blank(Blank(())).0),
            AppId::Rhythm => Instance::Rhythm(RhythmApp::blank(Blank(())).0),
            AppId::Notes => Instance::Notes(NotesApp::blank(Blank(())).0),
            AppId::Entropic => Instance::Entropic(EntropicApp::blank(Blank(())).0),
            AppId::Recorder => Instance::Recorder(RecorderApp::blank(Blank(())).0),
            AppId::Contour => Instance::Contour(ContourApp::blank(Blank(())).0),
            AppId::Catalyst => Instance::Catalyst(CatalystApp::blank(Blank(())).0),
            AppId::Mortar => Instance::Mortar(MortarApp::blank(Blank(())).0),
        };
        format!("{instance:?}")
    }

    /// `Instance::new` (through `restart`, then `write_fresh`) leaves the
    /// applet started: those whose start computes something (the sequences
    /// drawn) differ from their constant, the others' start is empty. A
    /// start forgotten on the way fails here, and an applet whose start
    /// begins to compute something is named here, so that
    /// `tests/fresh.rs`, which compares the two paths, does not pass for
    /// want of a difference to see.
    #[test]
    fn a_fresh_instance_is_started() {
        for id in AppId::ALL {
            let computes = matches!(id, AppId::Melody | AppId::Notes | AppId::Rhythm);
            let started = format!("{:?}", Instance::new(id));
            assert_eq!(started != constant(id), computes, "{id:?}");
        }
    }
}
