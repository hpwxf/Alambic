//! The CV assignments of every instance, kept by the host in one pool
//! rather than by each applet (journal/D-056): an entry exists only for an
//! assignment that differs from [`Assign::NONE`], so that the memory they
//! take follows what is patched, not how many parameters the applets could
//! assign. A parameter is named, as before, by its slot: its rank among its
//! applet's assignable parameters (journal/D-045).
//!
//! An applet sees its part of the pool through a view bound to its
//! instance: [`Assignments`] to read, [`AssignmentsMut`] to change. It keeps
//! only the state of its submenu, an [`AssignMenu`].

use super::editor::{AssignEditor, Param, render_full};
use super::slots::slot_of;
use super::{Assign, AssignLine, Effect, NumberRate, Source};
use crate::apps::{App, InputSnapshot, MAX_INSTANCES};
use crate::framebuffer::FrameBuffer;
use crate::platform::{Button, MilliVolts};
use crate::shared::cell::CellId;
use crate::text::TextStyle;

/// Entries the pool holds: four instances with four inputs each, and room
/// for the changes a freeze makes (journal/D-049).
pub const POOL_ENTRIES: usize = 24;

/// Whose an entry is: the instance in a slot of the host, or the changes the
/// panel makes during a freeze. The order of the pool's entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Owner(u8);

impl Owner {
    /// The changes the panel makes during a freeze (journal/D-049).
    #[expect(clippy::cast_possible_truncation, reason = "`MAX_INSTANCES` is 4")]
    pub const EDITED: Self = Self(MAX_INSTANCES as u8);

    /// The instance in slot `slot` of the host, `None` past the last.
    #[must_use]
    pub fn instance(slot: usize) -> Option<Self> {
        Self::instance_const(slot)
    }

    /// [`Self::instance`], for a constant.
    #[must_use]
    pub const fn instance_const(slot: usize) -> Option<Self> {
        if slot < MAX_INSTANCES {
            #[expect(clippy::cast_possible_truncation, reason = "below `MAX_INSTANCES`, 4")]
            Some(Self(slot as u8))
        } else {
            None
        }
    }
}

/// No room left in the pool for one more assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

/// One assignment of one parameter, and what its input read last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    owner: Owner,
    /// The parameter's slot.
    slot: u8,
    assign: Assign,
    /// What its input read on the last tick, unshaped: a jack, an
    /// instance's port (journal/D-048), or a cell; for a number, the signal
    /// that applies it, not to be shaped.
    raw: MilliVolts,
    /// The number its cell gave on the last tick, scaled, for a parameter
    /// that takes one.
    number: Option<i32>,
    /// The name of the port its input reads, when it reads one that is
    /// there: what the screen writes after its slot (`=1:NOTE`); or what the
    /// cell it reads does.
    port_name: Option<&'static str>,
}

impl Entry {
    /// What fills the pool past its last entry.
    const UNUSED: Self = Self {
        owner: Owner::EDITED,
        slot: 0,
        assign: Assign::NONE,
        raw: 0,
        number: None,
        port_name: None,
    };

    /// Where it sorts: by owner, then by slot.
    const fn key(&self) -> (Owner, u8) {
        (self.owner, self.slot)
    }

    /// Forgets what its input read, for an input just changed.
    const fn forget(&mut self) {
        self.raw = 0;
        self.number = None;
        self.port_name = None;
    }

    /// Reads its input off `input` for a parameter of `app`.
    fn read(&mut self, input: &InputSnapshot, app: &dyn App) {
        let applied = self.assign.number(&input.bus).and_then(|number| {
            let rate = NumberRate::of(app, usize::from(self.slot))?;
            Some((number, rate.millivolts(number, self.assign.effect)))
        });
        self.number = applied.map(|(number, _)| number);
        self.raw = match applied {
            Some((_, millivolts)) => millivolts,
            None => self.assign.raw(input).unwrap_or(0),
        };
        self.port_name = self
            .assign
            .input
            .and_then(|source| source.port_name(&input.bus));
    }

    /// The signal its parameter receives and its effect, `None` without an
    /// input.
    fn reading(&self) -> Option<(MilliVolts, Effect)> {
        match self.number {
            Some(_) => Some((self.raw, self.assign.effect)),
            None => self.assign.reading(self.raw),
        }
    }
}

/// Where an owner's entries sit in the pool, sorted by slot: from `start`
/// up to, not including, `end`. Not a `core::ops::Range`, which is an
/// iterator and so not `Copy`, as the views that hold two of these are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
}

impl Span {
    /// The same span, to index the pool's entries with.
    const fn indices(self) -> core::ops::Range<usize> {
        self.start..self.end
    }
}

/// The most assignable parameters an applet may have: the slots a view
/// indexes (`ACIDITY` has 12). A slot past it takes no entry.
pub const MAX_SLOTS: usize = 16;

/// Where each slot of one instance has its entry in the pool, built while
/// its span is walked, so that each reading goes straight to its entry:
/// walking the span for each one cost `ACIDITY`, which reads its inputs
/// some fifteen times a tick, 2 µs of `update` on the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SlotIndex([u8; MAX_SLOTS]);

impl SlotIndex {
    /// A slot without an entry.
    const NONE: u8 = u8::MAX;

    /// No slot has an entry.
    const EMPTY: Self = Self([Self::NONE; MAX_SLOTS]);

    /// Notes that `slot`'s entry is at `at` in the pool.
    fn set(&mut self, slot: u8, at: usize) {
        if let (Some(place), Ok(at)) = (self.0.get_mut(usize::from(slot)), u8::try_from(at)) {
            *place = at;
        }
    }

    /// Where `slot`'s entry is in the pool, if it has one.
    fn get(&self, slot: usize) -> Option<usize> {
        let at = *self.0.get(slot)?;
        (at != Self::NONE).then_some(usize::from(at))
    }
}

/// The assignments of every instance (see the module).
///
/// The entries in use are the first `len`, sorted by owner then slot, with
/// no gap: an owner's entries are a [`Span`], found by halving, and a slot
/// in it by a short walk. Taking or freeing an entry moves those after it,
/// at most a few hundred bytes, on an edit; reading is the per-tick work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignPool {
    entries: [Entry; POOL_ENTRIES],
    len: usize,
    /// For each instance, the slots of the parameters a cell's number is
    /// offered to, bit by bit: those [`App::number_bounds`] gives.
    numbers: [SlotSet; MAX_INSTANCES],
    /// The cell a submenu has just asked to open, for the engine to take.
    cell_asked: Option<CellId>,
}

/// Slots of one instance, a bit each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct SlotSet(u16);

const _: () = assert!(MAX_SLOTS <= 16, "a `SlotSet` has a bit per slot");

impl SlotSet {
    const EMPTY: Self = Self(0);

    /// The slots of the parameters of `app` that count in whole numbers.
    fn counting(app: &dyn App) -> Self {
        let specs = app.param_specs();
        let mut set = Self::EMPTY;
        for index in (0..specs.len()).filter(|&index| app.number_bounds(index).is_some()) {
            if let Some(slot) = slot_of(specs, index).filter(|&slot| slot < MAX_SLOTS) {
                set.0 |= 1 << slot;
            }
        }
        set
    }

    const fn has(self, slot: usize) -> bool {
        slot < MAX_SLOTS && self.0 & (1 << slot) != 0
    }
}

impl AssignPool {
    /// Empty: every parameter reads [`Assign::NONE`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: [Entry::UNUSED; POOL_ENTRIES],
            len: 0,
            numbers: [SlotSet::EMPTY; MAX_INSTANCES],
            cell_asked: None,
        }
    }

    /// The entries in use.
    fn used_entries(&self) -> &[Entry] {
        &self.entries[..self.len]
    }

    /// Where `owner`'s entries are.
    fn span(&self, owner: Owner) -> Span {
        let used = self.used_entries();
        let start = used.partition_point(|entry| entry.owner < owner);
        let end = start + used[start..].partition_point(|entry| entry.owner == owner);
        Span { start, end }
    }

    /// Where `owner`'s parameter `slot` has its entry, or where it would go.
    fn position(&self, owner: Owner, slot: u8) -> Result<usize, usize> {
        self.used_entries()
            .binary_search_by_key(&(owner, slot), Entry::key)
    }

    /// The entry of `owner`'s parameter `slot`, if it has one.
    fn find(&self, owner: Owner, slot: usize) -> Option<&Entry> {
        let slot = u8::try_from(slot).ok()?;
        let at = self.position(owner, slot).ok()?;
        self.entries.get(at)
    }

    /// The assignment of `owner`'s parameter `slot`: [`Assign::NONE`]
    /// without an entry.
    #[must_use]
    pub fn get(&self, owner: Owner, slot: usize) -> Assign {
        self.find(owner, slot)
            .map_or(Assign::NONE, |entry| entry.assign)
    }

    /// Gives `owner`'s parameter `slot` the assignment `assign`: an entry
    /// taken for it, or freed for [`Assign::NONE`].
    ///
    /// # Errors
    ///
    /// [`Full`] for a new entry the pool has no room for; nothing changes.
    pub fn set(&mut self, owner: Owner, slot: usize, assign: Assign) -> Result<(), Full> {
        self.set_entry(owner, slot, assign, false)
    }

    /// Gives `overlay`'s parameter `slot` the assignment `assign` as a
    /// change over another owner's, [`Assign::NONE`] included: the entry
    /// says what the slot becomes once published ([`Self::publish`]).
    ///
    /// # Errors
    ///
    /// [`Full`] for a new entry the pool has no room for; nothing changes.
    pub fn set_overlay(&mut self, overlay: Owner, slot: usize, assign: Assign) -> Result<(), Full> {
        self.set_entry(overlay, slot, assign, true)
    }

    /// [`Self::set`], or [`Self::set_overlay`] when `keep_none`.
    fn set_entry(
        &mut self,
        owner: Owner,
        slot: usize,
        assign: Assign,
        keep_none: bool,
    ) -> Result<(), Full> {
        if slot >= MAX_SLOTS {
            return Err(Full);
        }
        let slot = u8::try_from(slot).map_err(|_| Full)?;
        let frees = assign == Assign::NONE && !keep_none;
        match (self.position(owner, slot), frees) {
            (Ok(at), true) => {
                self.entries.copy_within(at + 1..self.len, at);
                self.len -= 1;
                self.entries[self.len] = Entry::UNUSED;
            }
            (Ok(at), false) => {
                let entry = &mut self.entries[at];
                if entry.assign.input != assign.input {
                    entry.forget();
                }
                entry.assign = assign;
            }
            (Err(_), true) => {}
            (Err(at), false) => {
                if self.len == POOL_ENTRIES {
                    return Err(Full);
                }
                self.entries.copy_within(at..self.len, at + 1);
                self.entries[at] = Entry {
                    owner,
                    slot,
                    assign,
                    ..Entry::UNUSED
                };
                self.len += 1;
            }
        }
        Ok(())
    }

    /// What `owner`'s parameter `slot` read last, unshaped; 0 V without an
    /// input.
    #[must_use]
    pub fn raw(&self, owner: Owner, slot: usize) -> MilliVolts {
        self.find(owner, slot).map_or(0, |entry| entry.raw)
    }

    /// The name of the port `owner`'s parameter `slot` reads, `None` for a
    /// jack, no input, or a port that is no more.
    #[must_use]
    pub fn port_name(&self, owner: Owner, slot: usize) -> Option<&'static str> {
        self.find(owner, slot).and_then(|entry| entry.port_name)
    }

    /// The shaped signal of `owner`'s parameter `slot` and its effect,
    /// `None` without an input.
    #[must_use]
    pub fn reading(&self, owner: Owner, slot: usize) -> Option<(MilliVolts, Effect)> {
        self.find(owner, slot).and_then(Entry::reading)
    }

    /// Reads the input of each of `owner`'s entries off `input`, as `app`,
    /// its instance, sees it: a jack, a port on its bus, or a cell; then its
    /// part, to change: what the host hands an applet's `update` every tick.
    pub fn read_view(
        &mut self,
        owner: Owner,
        input: &InputSnapshot,
        app: &dyn App,
    ) -> AssignmentsMut<'_> {
        let mut index = SlotIndex::EMPTY;
        self.read_span(owner, input, app, &mut index);
        AssignmentsMut {
            pool: self,
            owner,
            overlaid: None,
            index,
        }
    }

    /// The slots whose ports `owner`'s assignments read, one per
    /// assignment that reads a port: what orders the host's updates
    /// (journal/D-048, revision of 2026-12-05).
    pub fn slots_read(&self, owner: Owner) -> impl Iterator<Item = usize> + '_ {
        self.entries[self.span(owner).indices()]
            .iter()
            .filter_map(|entry| match entry.assign.input {
                Some(Source::Lane { slot, .. }) => Some(usize::from(slot)),
                _ => None,
            })
    }

    /// [`Self::read_view`] for `app`, the copy a freeze edits: `overlay`'s
    /// entries read off `input`, over `base`'s, which the live instance reads
    /// itself (journal/D-049); a change it makes goes to `overlay`.
    pub fn read_overlay_view(
        &mut self,
        base: Owner,
        overlay: Owner,
        input: &InputSnapshot,
        app: &dyn App,
    ) -> AssignmentsMut<'_> {
        let mut index = self.index(&[self.span(base)]);
        self.read_span(overlay, input, app, &mut index);
        AssignmentsMut {
            pool: self,
            owner: overlay,
            overlaid: Some(base),
            index,
        }
    }

    /// Reads the input of each of `owner`'s entries off `input` for `app`
    /// (see [`Self::read_view`]).
    pub fn read(&mut self, owner: Owner, input: &InputSnapshot, app: &dyn App) {
        let mut unused = SlotIndex::EMPTY;
        self.read_span(owner, input, app, &mut unused);
    }

    /// Reads `owner`'s entries off `input` for `app`, and notes in `index`
    /// where each is: one walk for both.
    fn read_span(
        &mut self,
        owner: Owner,
        input: &InputSnapshot,
        app: &dyn App,
        index: &mut SlotIndex,
    ) {
        let span = self.span(owner);
        for (at, entry) in span.indices().zip(&mut self.entries[span.indices()]) {
            index.set(entry.slot, at);
            entry.read(input, app);
        }
    }

    /// Whether parameter `slot` of `owner`'s instance is offered a cell's
    /// number.
    fn takes_numbers(&self, owner: Owner, slot: usize) -> bool {
        self.numbers
            .get(usize::from(owner.0))
            .is_some_and(|numbers| numbers.has(slot))
    }

    /// The cell a submenu has asked to open since the last call.
    pub const fn take_cell_asked(&mut self) -> Option<CellId> {
        self.cell_asked.take()
    }

    /// Frees every entry of `owner`.
    pub fn clear(&mut self, owner: Owner) {
        let Span { start, end } = self.span(owner);
        self.entries.copy_within(end..self.len, start);
        let len = self.len - (end - start);
        self.entries[len..self.len].fill(Entry::UNUSED);
        self.len = len;
    }

    /// Takes the input away from every assignment, of any owner, that reads
    /// a port of the instance in slot `slot`, as the submenu's none does
    /// ([`Assign::plugged`]): a shaping set by hand stays, inert, for an
    /// input picked again (journal/D-048), and an entry left equal to
    /// [`Assign::NONE`] is freed. What
    /// unplugging the links to the slot does (revision R5). The
    /// entries kept keep their order.
    pub fn unplug(&mut self, slot: usize) {
        let mut kept = 0;
        for index in 0..self.len {
            let mut entry = self.entries[index];
            if matches!(entry.assign.input, Some(Source::Lane { slot: read, .. })
                if usize::from(read) == slot)
            {
                entry.assign = entry.assign.plugged(None);
                entry.forget();
            }
            if entry.assign != Assign::NONE {
                self.entries[kept] = entry;
                kept += 1;
            }
        }
        self.entries[kept..self.len].fill(Entry::UNUSED);
        self.len = kept;
    }

    /// Follows `cell`, which now gives a number if it `counts`, a level
    /// before, or the other way round: every parameter that reads it, and
    /// takes numbers, keeps the effect such a source starts with unless it was
    /// set otherwise (journal/D-new-shared-sources). `frozen` is the owner a
    /// freeze's changes, [`Owner::EDITED`]'s, are over.
    pub fn recount(&mut self, cell: CellId, counts: bool, frozen: Option<Owner>) {
        for at in 0..self.len {
            let Entry {
                owner,
                slot,
                assign,
                ..
            } = self.entries[at];
            let base = if owner == Owner::EDITED {
                frozen.unwrap_or(owner)
            } else {
                owner
            };
            if assign.input == Some(Source::Global(cell))
                && self.takes_numbers(base, usize::from(slot))
            {
                self.entries[at].assign = assign.recounted(counts);
            }
        }
    }

    /// Applies `overlay`'s changes to `base`, slot by slot, and frees them:
    /// what a freeze publishes. The others of `base` stay as they were. It
    /// always fits: the changes are freed before they are applied.
    pub fn publish(&mut self, overlay: Owner, base: Owner) {
        let span = self.span(overlay);
        let mut changes = [(0, Assign::NONE); POOL_ENTRIES];
        for (change, entry) in changes.iter_mut().zip(&self.entries[span.indices()]) {
            *change = (usize::from(entry.slot), entry.assign);
        }
        let count = span.end - span.start;
        self.clear(overlay);
        for &(slot, assign) in &changes[..count] {
            let _ = self.set(base, slot, assign);
        }
    }

    /// Gives `owner`, whose entries are cleared, the assignments `app`, the
    /// instance it now has, starts with, by slot.
    ///
    /// # Errors
    ///
    /// [`Full`] when not all of them fit; those that do are taken.
    pub fn seed(&mut self, owner: Owner, app: &dyn App) -> Result<(), Full> {
        self.clear(owner);
        if let Some(numbers) = self.numbers.get_mut(usize::from(owner.0)) {
            *numbers = SlotSet::counting(app);
        }
        let mut result = Ok(());
        for &(slot, assign) in app.default_assigns() {
            if self.set(owner, slot, assign).is_err() {
                result = Err(Full);
            }
        }
        result
    }

    /// How many entries are taken.
    #[must_use]
    pub const fn used(&self) -> usize {
        self.len
    }

    /// The copy a freeze edits, to read: `base`'s part with `overlay`'s
    /// changes over it.
    #[must_use]
    pub fn overlay_view(&self, base: Owner, overlay: Owner) -> Assignments<'_> {
        Assignments {
            pool: self,
            index: self.index(&[self.span(base), self.span(overlay)]),
        }
    }

    /// `owner`'s part, to read.
    #[must_use]
    pub fn view(&self, owner: Owner) -> Assignments<'_> {
        Assignments {
            pool: self,
            index: self.index(&[self.span(owner)]),
        }
    }

    /// `owner`'s part, to change.
    pub fn view_mut(&mut self, owner: Owner) -> AssignmentsMut<'_> {
        let index = self.index(&[self.span(owner)]);
        AssignmentsMut {
            pool: self,
            owner,
            overlaid: None,
            index,
        }
    }

    /// Where the entries of `spans` are, by slot, a later span's over an
    /// earlier one's: an instance's, then the changes a freeze makes.
    fn index(&self, spans: &[Span]) -> SlotIndex {
        let mut index = SlotIndex::EMPTY;
        for span in spans {
            for (at, entry) in span.indices().zip(&self.entries[span.indices()]) {
                index.set(entry.slot, at);
            }
        }
        index
    }
}

impl Default for AssignPool {
    fn default() -> Self {
        Self::new()
    }
}

/// A pool with nothing in it, for [`Assignments::none`].
static EMPTY: AssignPool = AssignPool::new();

/// One instance's part of the pool, to read: what an applet's `render` and
/// `observe` see. It holds where its entries are, found once, so that each
/// reading goes straight to its entry ([`SlotIndex`]).
#[derive(Debug, Clone, Copy)]
pub struct Assignments<'a> {
    pool: &'a AssignPool,
    /// Its entries by slot, a freeze's changes over them.
    index: SlotIndex,
}

impl Assignments<'static> {
    /// No assignment at all: what an applet built before any host sees.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            pool: &EMPTY,
            index: SlotIndex::EMPTY,
        }
    }
}

impl Assignments<'_> {
    /// The entry of `slot`, if it has one.
    fn entry(&self, slot: usize) -> Option<&Entry> {
        self.pool.entries.get(self.index.get(slot)?)
    }

    /// The assignment of parameter `slot`: [`Assign::NONE`] without one.
    #[must_use]
    pub fn assign(&self, slot: usize) -> Assign {
        self.entry(slot).map_or(Assign::NONE, |entry| entry.assign)
    }

    /// The shaped signal of `slot`'s input and its effect, `None` without
    /// an input.
    #[must_use]
    pub fn reading(&self, slot: usize) -> Option<(MilliVolts, Effect)> {
        self.entry(slot).and_then(Entry::reading)
    }

    /// The number `slot`'s cell gave last, scaled, `None` when it reads
    /// anything else.
    #[must_use]
    pub fn number(&self, slot: usize) -> Option<i32> {
        self.entry(slot).and_then(|entry| entry.number)
    }

    /// What `slot`'s input read last, unshaped.
    #[must_use]
    pub fn raw(&self, slot: usize) -> MilliVolts {
        self.entry(slot).map_or(0, |entry| entry.raw)
    }

    /// The name of the port `slot`'s input reads, if it reads one that is
    /// there, or what the cell it reads does.
    #[must_use]
    pub fn port_name(&self, slot: usize) -> Option<&'static str> {
        self.entry(slot).and_then(|entry| entry.port_name)
    }

    /// Draws at the right of a setting's row, from `top` up to `right`,
    /// `slot`'s input (see [`super::draw_input`]).
    pub fn draw_input(
        &self,
        frame: &mut FrameBuffer,
        slot: usize,
        right: i32,
        top: i32,
        style: TextStyle,
    ) {
        // One look for both: a row is drawn on every frame.
        let entry = self.entry(slot);
        super::draw_input(
            frame,
            &entry.map_or(Assign::NONE, |entry| entry.assign),
            entry.and_then(|entry| entry.port_name),
            right,
            top,
            style,
        );
    }
}

/// One instance's part of the pool, to change: what an applet's `update`
/// sees.
#[derive(Debug)]
pub struct AssignmentsMut<'a> {
    pool: &'a mut AssignPool,
    /// Whose entries a change goes to.
    owner: Owner,
    /// The owner `owner`'s entries are changes over, for the copy a freeze
    /// edits.
    overlaid: Option<Owner>,
    index: SlotIndex,
}

impl AssignmentsMut<'_> {
    /// The same part, to read.
    #[must_use]
    pub const fn as_ref(&self) -> Assignments<'_> {
        Assignments {
            pool: self.pool,
            index: self.index,
        }
    }

    /// The assignment of parameter `slot`: [`Assign::NONE`] without one.
    #[must_use]
    pub fn assign(&self, slot: usize) -> Assign {
        self.as_ref().assign(slot)
    }

    /// The shaped signal of `slot`'s input and its effect, `None` without
    /// an input.
    #[must_use]
    pub fn reading(&self, slot: usize) -> Option<(MilliVolts, Effect)> {
        self.as_ref().reading(slot)
    }

    /// Whether parameter `slot` is offered a cell's number.
    fn takes_numbers(&self, slot: usize) -> bool {
        self.pool
            .takes_numbers(self.overlaid.unwrap_or(self.owner), slot)
    }

    /// Asks the engine for the page of `cell`, which the submenu's input
    /// reads; not during a freeze, when the panel edits a copy of the applet
    /// and nothing else (journal/D-049).
    const fn ask_cell(&mut self, cell: CellId) {
        if self.overlaid.is_none() {
            self.pool.cell_asked = Some(cell);
        }
    }

    /// Gives parameter `slot` the assignment `assign`, and indexes its
    /// entries again: an entry taken or freed moves those after it.
    ///
    /// # Errors
    ///
    /// [`Full`] for a new entry the pool has no room for.
    pub fn set(&mut self, slot: usize, assign: Assign) -> Result<(), Full> {
        if let Some(base) = self.overlaid {
            let result = self.pool.set_overlay(self.owner, slot, assign);
            self.index = self
                .pool
                .index(&[self.pool.span(base), self.pool.span(self.owner)]);
            result
        } else {
            let result = self.pool.set(self.owner, slot, assign);
            self.index = self.pool.index(&[self.pool.span(self.owner)]);
            result
        }
    }
}

/// The submenu that edits one parameter's assignment (journal/D-036): the
/// one part of the assignments an applet keeps, its panel's state
/// (journal/D-056).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignMenu {
    /// The slot the submenu is open on, and the submenu.
    editor: Option<(usize, AssignEditor)>,
    /// Whether the last change the submenu made found the pool full.
    full: bool,
}

impl AssignMenu {
    /// Closed.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            editor: None,
            full: false,
        }
    }

    /// Opens the submenu on `slot`.
    pub const fn open(&mut self, slot: usize) {
        self.editor = Some((slot, AssignEditor::new()));
        self.full = false;
    }

    /// Whether the submenu is open, the panel then its own.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.editor.is_some()
    }

    /// Follows the panel while the submenu is open, `sweep` the signal that
    /// sweeps its parameter end to end when it follows its input (`None`, a
    /// parameter without one, closes it); returns whether it was open, the
    /// panel's turns and clicks then spent. A change the pool has no room
    /// for is not taken, and the submenu says so. The right switch, off
    /// `CENTER`, asks for the page of the cell the input reads, the submenu
    /// staying open to come back to (journal/D-new-shared-sources); the left
    /// one closes it.
    pub fn follow(
        &mut self,
        input: &InputSnapshot,
        sweep: Option<(MilliVolts, MilliVolts)>,
        assigned: &mut AssignmentsMut<'_>,
    ) -> bool {
        let Some((slot, editor)) = &mut self.editor else {
            return false;
        };
        let before = assigned.assign(*slot);
        let mut assign = before;
        let numbers = assigned.takes_numbers(*slot);
        let enters =
            input.buttons.tapped(Button::RightEncoder) && editor.line() != AssignLine::Center;
        let open = sweep.is_some_and(|sweep| editor.follow(&mut assign, input, sweep, numbers));
        if assign != before {
            self.full = assigned.set(*slot, assign).is_err();
        }
        if open
            && enters
            && let Some(Source::Global(cell)) = before.input
        {
            assigned.ask_cell(cell);
        }
        if !open {
            self.editor = None;
            self.full = false;
        }
        true
    }

    /// Takes the open submenu's input into the range it has seen,
    /// `input.elapsed_micros` after the last.
    pub fn read(&mut self, input: &InputSnapshot, assigned: &Assignments<'_>) {
        if let Some((slot, editor)) = &mut self.editor
            && assigned.assign(*slot).input.is_some()
            && assigned.number(*slot).is_none()
        {
            editor.observe(assigned.raw(*slot), input.elapsed_micros);
        }
    }

    /// The field picked in the submenu, `None` while it is closed.
    #[must_use]
    pub const fn line(&self) -> Option<AssignLine> {
        match &self.editor {
            Some((_, editor)) => Some(editor.line()),
            None => None,
        }
    }

    /// The lowest and highest reading of the submenu's input lately (see
    /// [`AssignEditor::range`]), `None` while it is closed or before the
    /// first.
    #[must_use]
    pub fn seen(&self) -> Option<(MilliVolts, MilliVolts)> {
        self.editor.as_ref().and_then(|(_, editor)| editor.range())
    }

    /// Draws the submenu over what the frame holds, for `param`, and `FULL`
    /// when its last change found no room; nothing while it is closed.
    pub fn render(&self, frame: &mut FrameBuffer, param: &Param<'_>, assigned: &Assignments<'_>) {
        if let Some((slot, editor)) = &self.editor {
            editor.render(
                frame,
                &assigned.assign(*slot),
                assigned.raw(*slot),
                assigned.number(*slot),
                assigned.port_name(*slot),
                param,
            );
            if self.full {
                render_full(frame);
            }
        }
    }
}

impl Default for AssignMenu {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{AssignPool, Full, Owner, POOL_ENTRIES};
    use crate::apps::supersaw::SupersawApp;
    use crate::modulation::{Assign, Effect, Source};
    use crate::platform::CvChannel;

    fn on(channel: CvChannel) -> Assign {
        Assign {
            input: Some(Source::Jack(channel)),
            ..Assign::NONE
        }
    }

    fn owner(slot: usize) -> Owner {
        Owner::instance(slot).unwrap()
    }

    #[test]
    fn a_parameter_without_an_entry_reads_none_and_none_takes_no_entry() {
        let mut pool = AssignPool::new();
        assert_eq!(pool.get(owner(0), 3), Assign::NONE);
        assert_eq!(pool.set(owner(0), 3, Assign::NONE), Ok(()));
        assert_eq!(pool.used(), 0);
        assert_eq!(pool.reading(owner(0), 3), None);
    }

    #[test]
    fn unplugging_a_slot_takes_the_input_of_every_entry_that_reads_it_alone() {
        let mut pool = AssignPool::new();
        let lane = |slot, port| Assign {
            input: Some(Source::Lane { slot, port }),
            ..Assign::NONE
        };
        pool.set(owner(0), 1, lane(2, 0)).unwrap();
        pool.set(owner(1), 0, on(CvChannel::One)).unwrap();
        pool.set(owner(1), 3, lane(2, 3)).unwrap();
        pool.set(owner(3), 2, lane(1, 0)).unwrap();
        pool.set(Owner::EDITED, 0, lane(2, 1)).unwrap();
        let scaled = Assign {
            scale_percent: 50,
            ..lane(2, 2)
        };
        pool.set(owner(3), 0, scaled).unwrap();
        pool.unplug(2);
        assert_eq!(pool.used(), 3);
        assert_eq!(pool.get(owner(0), 1), Assign::NONE, "its entry freed");
        assert_eq!(
            pool.get(owner(3), 0),
            Assign {
                input: None,
                ..scaled
            },
            "its settings kept, inert, as the submenu's none keeps them"
        );
        assert_eq!(pool.get(owner(1), 0), on(CvChannel::One), "a jack stays");
        assert_eq!(pool.get(owner(1), 3), Assign::NONE);
        assert_eq!(pool.get(owner(3), 2), lane(1, 0), "another slot's stays");
        assert_eq!(pool.get(Owner::EDITED, 0), Assign::NONE, "a freeze's too");
    }

    #[test]
    fn an_assignment_takes_an_entry_and_none_frees_it() {
        let mut pool = AssignPool::new();
        pool.set(owner(1), 2, on(CvChannel::Two)).unwrap();
        assert_eq!(pool.used(), 1);
        assert_eq!(pool.get(owner(1), 2), on(CvChannel::Two));
        assert_eq!(pool.get(owner(0), 2), Assign::NONE, "another instance's");
        pool.set(owner(1), 2, on(CvChannel::Three)).unwrap();
        assert_eq!(pool.used(), 1, "changed in place");
        pool.set(owner(1), 2, Assign::NONE).unwrap();
        assert_eq!(pool.used(), 0);
    }

    #[test]
    fn a_full_pool_refuses_a_new_entry_but_changes_and_frees_the_others() {
        let mut pool = AssignPool::new();
        // Six slots of each of four owners: the pool full.
        for at in 0..POOL_ENTRIES {
            pool.set(owner(at % 4), at / 4, on(CvChannel::One)).unwrap();
        }
        assert_eq!(pool.set(owner(1), 7, on(CvChannel::One)), Err(Full));
        assert_eq!(pool.get(owner(1), 7), Assign::NONE, "nothing changed");
        assert_eq!(pool.set(owner(0), 0, on(CvChannel::Two)), Ok(()));
        pool.set(owner(0), 0, Assign::NONE).unwrap();
        assert_eq!(pool.set(owner(1), 7, on(CvChannel::One)), Ok(()));
    }

    #[test]
    fn reading_follows_the_instances_input() {
        let mut pool = AssignPool::new();
        pool.set(owner(0), 1, on(CvChannel::Two)).unwrap();
        let mut input = crate::apps::InputSnapshot::default();
        input.cv[1] = 1_234;
        pool.read(owner(1), &input, &SupersawApp::new());
        assert_eq!(pool.raw(owner(0), 1), 0, "only the owner's entries");
        pool.read(owner(0), &input, &SupersawApp::new());
        assert_eq!(pool.reading(owner(0), 1), Some((1_234, Effect::Add)));
        assert_eq!(pool.view(owner(0)).raw(1), 1_234);
    }

    #[test]
    fn an_overlay_reads_over_its_base_and_publishes_only_its_changes() {
        let mut pool = AssignPool::new();
        pool.set(owner(0), 0, on(CvChannel::One)).unwrap();
        pool.set(owner(0), 4, on(CvChannel::Four)).unwrap();
        pool.set_overlay(Owner::EDITED, 4, Assign::NONE).unwrap();
        pool.set_overlay(Owner::EDITED, 5, on(CvChannel::Two))
            .unwrap();
        let view = pool.overlay_view(owner(0), Owner::EDITED);
        assert_eq!(view.assign(0), on(CvChannel::One), "the base's");
        assert_eq!(view.assign(4), Assign::NONE, "removed over it");
        assert_eq!(view.assign(5), on(CvChannel::Two), "added over it");
        assert_eq!(pool.get(owner(0), 4), on(CvChannel::Four), "unpublished");
        pool.publish(Owner::EDITED, owner(0));
        assert_eq!(pool.get(owner(0), 0), on(CvChannel::One));
        assert_eq!(pool.get(owner(0), 4), Assign::NONE);
        assert_eq!(pool.get(owner(0), 5), on(CvChannel::Two));
        assert_eq!(pool.used(), 2, "the overlay freed");
        pool.clear(owner(0));
        assert_eq!(pool.used(), 0);
    }

    #[test]
    fn a_full_pool_loses_nothing_through_a_freeze() {
        let mut pool = AssignPool::new();
        for at in 0..POOL_ENTRIES {
            pool.set(owner(at % 4), at / 4, on(CvChannel::One)).unwrap();
        }
        let before: [Assign; 6] = core::array::from_fn(|slot| pool.get(owner(0), slot));
        let mut view = pool.read_overlay_view(
            owner(0),
            Owner::EDITED,
            &crate::apps::InputSnapshot::default(),
            &SupersawApp::new(),
        );
        assert_eq!(view.assign(2), on(CvChannel::One), "the copy sees them all");
        assert_eq!(
            view.set(2, on(CvChannel::Two)),
            Err(Full),
            "no room for a change"
        );
        pool.publish(Owner::EDITED, owner(0));
        let after: [Assign; 6] = core::array::from_fn(|slot| pool.get(owner(0), slot));
        assert_eq!(after, before);
    }

    #[test]
    fn seed_starts_an_owner_on_its_defaults() {
        let mut pool = AssignPool::new();
        pool.set(owner(2), 7, on(CvChannel::Three)).unwrap();
        pool.seed(owner(2), &SupersawApp::new()).unwrap();
        assert_eq!(pool.get(owner(2), 7), Assign::NONE);
        assert_eq!(pool.get(owner(2), 0), on(CvChannel::One), "its NOTE");
    }

    #[test]
    fn the_submenu_takes_no_input_the_pool_has_no_room_for_and_says_so() {
        use super::AssignMenu;
        use crate::apps::InputSnapshot;
        let mut pool = AssignPool::new();
        // Six slots of each of the others: the pool full.
        let others = [owner(1), owner(2), owner(3), Owner::EDITED];
        for at in 0..POOL_ENTRIES {
            pool.set(others[at % 4], at / 4, on(CvChannel::One))
                .unwrap();
        }
        let mut menu = AssignMenu::new();
        menu.open(0);
        let mut turn = InputSnapshot::default();
        turn.controls.encoder_delta = [0, 1];
        let sweep = Some((0, 5_000));
        assert!(menu.follow(&turn, sweep, &mut pool.view_mut(owner(0))));
        assert!(menu.full, "the input it turned to was refused");
        assert_eq!(pool.get(owner(0), 0), Assign::NONE);
        // Room again: the same turn is taken.
        pool.set(owner(1), 0, Assign::NONE).unwrap();
        assert!(menu.follow(&turn, sweep, &mut pool.view_mut(owner(0))));
        assert!(!menu.full);
        assert!(pool.get(owner(0), 0).input.is_some());
    }

    #[test]
    fn a_view_finds_what_it_takes_frees_and_what_was_there() {
        let mut pool = AssignPool::new();
        pool.set(owner(0), 3, on(CvChannel::Two)).unwrap();
        pool.set(owner(1), 3, on(CvChannel::Four)).unwrap();
        let mut view = pool.view_mut(owner(0));
        assert_eq!(view.assign(3), on(CvChannel::Two), "its own, not another's");
        view.set(5, on(CvChannel::Three)).unwrap();
        assert_eq!(view.assign(5), on(CvChannel::Three), "taken");
        view.set(3, Assign::NONE).unwrap();
        assert_eq!(view.assign(3), Assign::NONE, "freed");
        assert_eq!(view.as_ref().assign(5), on(CvChannel::Three));
        assert_eq!(
            pool.set(owner(0), super::MAX_SLOTS, on(CvChannel::One)),
            Err(Full),
            "past the slots a view indexes"
        );
    }

    #[test]
    fn the_entries_stay_sorted_and_packed_through_takes_and_frees() {
        let mut pool = AssignPool::new();
        let channels = [CvChannel::One, CvChannel::Two, CvChannel::Three];
        // A fixed walk that takes, changes and frees, owners and slots mixed.
        let mut seed = 7_u32;
        for _ in 0..400 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let who = owner((seed >> 8) as usize % 4);
            let slot = (seed >> 12) as usize % 9;
            let assign = if (seed >> 20).is_multiple_of(3) {
                Assign::NONE
            } else {
                on(channels[(seed >> 16) as usize % 3])
            };
            let _ = pool.set(who, slot, assign);
            let used = pool.used_entries();
            assert!(
                used.windows(2).all(|pair| pair[0].key() < pair[1].key()),
                "sorted, no slot twice"
            );
            for index in 0..4 {
                let view = pool.view(owner(index));
                for slot in 0..9 {
                    assert_eq!(view.assign(slot), pool.get(owner(index), slot));
                }
            }
        }
        assert!(pool.used() <= POOL_ENTRIES);
    }

    #[test]
    fn owners_stop_at_the_last_slot_and_the_copy_has_its_own() {
        assert!(Owner::instance(crate::apps::MAX_INSTANCES).is_none());
        assert_ne!(owner(0), Owner::EDITED);
    }
}
