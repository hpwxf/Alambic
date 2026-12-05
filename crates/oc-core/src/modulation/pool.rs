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
use super::{Assign, AssignLine, Effect, Source};
use crate::apps::{InputSnapshot, MAX_INSTANCES};
use crate::framebuffer::FrameBuffer;
use crate::platform::MilliVolts;
use crate::text::TextStyle;

/// Entries the pool holds: four instances with four inputs each, and room
/// to copy one instance's while the panel is frozen (journal/D-049).
pub const POOL_ENTRIES: usize = 24;

/// The most assignable parameters an applet may have: the slots a view
/// indexes (`ACIDITY` has 12). A slot past it takes no entry.
pub const MAX_SLOTS: usize = 16;

/// A slot of a view's index without an entry.
const NO_ENTRY: u8 = u8::MAX;

/// Where each slot's entry is in the pool, [`NO_ENTRY`] for none: what a
/// view builds once, so that each reading is found at once rather than by a
/// walk through the pool, many times a tick (measured on the module:
/// `update` +3 µs, `render` +9 µs for `SUPERSAW` with the walk).
type SlotIndex = [u8; MAX_SLOTS];

/// Whose an entry is: the instance in a slot of the host, or the copy the
/// panel edits during a freeze.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner(u8);

impl Owner {
    /// The copy the panel edits during a freeze (journal/D-049).
    // `MAX_INSTANCES` is 4.
    #[allow(clippy::cast_possible_truncation)]
    pub const EDITED: Self = Self(MAX_INSTANCES as u8);

    /// No one's: a free entry.
    const FREE: Self = Self(u8::MAX);

    /// The instance in slot `slot` of the host, `None` past the last.
    #[must_use]
    pub fn instance(slot: usize) -> Option<Self> {
        Self::instance_const(slot)
    }

    /// [`Self::instance`], for a constant.
    #[must_use]
    pub const fn instance_const(slot: usize) -> Option<Self> {
        if slot < MAX_INSTANCES {
            // Below `MAX_INSTANCES`, 4.
            #[allow(clippy::cast_possible_truncation)]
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
    /// What its input read on the last tick, unshaped: a jack, or a port of
    /// another instance (journal/D-048).
    raw: MilliVolts,
    /// The name of the port its input reads, when it reads one that is
    /// there: what the screen writes after its slot (`=1:NOTE`).
    port_name: Option<&'static str>,
}

impl Entry {
    const FREE: Self = Self {
        owner: Owner::FREE,
        slot: 0,
        assign: Assign::NONE,
        raw: 0,
        port_name: None,
    };
}

/// The assignments of every instance (see the module).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignPool {
    entries: [Entry; POOL_ENTRIES],
}

impl AssignPool {
    /// Empty: every parameter reads [`Assign::NONE`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: [Entry::FREE; POOL_ENTRIES],
        }
    }

    /// The entry of `owner`'s parameter `slot`, if it has one.
    fn find(&self, owner: Owner, slot: usize) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.owner == owner && usize::from(entry.slot) == slot)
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
        let at = self
            .entries
            .iter()
            .position(|entry| entry.owner == owner && entry.slot == slot);
        match (at, assign == Assign::NONE && !keep_none) {
            (Some(at), true) => self.entries[at] = Entry::FREE,
            (Some(at), false) => {
                let entry = &mut self.entries[at];
                if entry.assign.input != assign.input {
                    entry.raw = 0;
                    entry.port_name = None;
                }
                entry.assign = assign;
            }
            (None, true) => {}
            (None, false) => {
                let free = self
                    .entries
                    .iter_mut()
                    .find(|entry| entry.owner == Owner::FREE)
                    .ok_or(Full)?;
                *free = Entry {
                    owner,
                    slot,
                    assign,
                    ..Entry::FREE
                };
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
        self.find(owner, slot)
            .and_then(|entry| entry.assign.reading(entry.raw))
    }

    /// Reads the input of each of `owner`'s entries off `input`, as the
    /// instance sees it: a jack, or another instance's port on its bus; then
    /// its part, to change, indexed in the same walk: what the host hands an
    /// applet's `update` every tick.
    pub fn read_view(&mut self, owner: Owner, input: &InputSnapshot) -> AssignmentsMut<'_> {
        let mut index = [NO_ENTRY; MAX_SLOTS];
        for (at, entry) in self.entries.iter_mut().enumerate() {
            if entry.owner != owner {
                continue;
            }
            Self::read_entry(entry, input);
            if let (Some(place), Ok(at)) =
                (index.get_mut(usize::from(entry.slot)), u8::try_from(at))
            {
                *place = at;
            }
        }
        AssignmentsMut {
            pool: self,
            owner,
            base: None,
            index,
        }
    }

    /// [`Self::read_view`] for the copy a freeze edits: `overlay`'s entries
    /// read off `input`, over `base`'s, which the live instance reads
    /// itself (journal/D-049); a change it makes goes to `overlay`.
    pub fn read_overlay_view(
        &mut self,
        base: Owner,
        overlay: Owner,
        input: &InputSnapshot,
    ) -> AssignmentsMut<'_> {
        self.read(overlay, input);
        let index = self.merged_index(base, overlay);
        AssignmentsMut {
            pool: self,
            owner: overlay,
            base: Some(base),
            index,
        }
    }

    /// Reads the input of each of `owner`'s entries off `input` (see
    /// [`Self::read_view`]).
    pub fn read(&mut self, owner: Owner, input: &InputSnapshot) {
        for entry in self.entries.iter_mut().filter(|entry| entry.owner == owner) {
            Self::read_entry(entry, input);
        }
    }

    /// Reads `entry`'s input off `input`.
    fn read_entry(entry: &mut Entry, input: &InputSnapshot) {
        entry.raw = entry.assign.raw(input).unwrap_or(0);
        entry.port_name = match entry.assign.input {
            Some(Source::Lane { slot, port }) => input
                .bus
                .port(usize::from(slot), usize::from(port))
                .map(|port| port.name),
            _ => None,
        };
    }

    /// Frees every entry of `owner`.
    pub fn clear(&mut self, owner: Owner) {
        for entry in &mut self.entries {
            if entry.owner == owner {
                *entry = Entry::FREE;
            }
        }
    }

    /// Applies `overlay`'s changes to `base`, slot by slot, and frees them:
    /// what a freeze publishes. The others of `base` stay as they were. It
    /// always fits: each change frees its own entry before it takes one.
    pub fn publish(&mut self, overlay: Owner, base: Owner) {
        let mut changes = [(0, Assign::NONE); MAX_SLOTS];
        let mut count = 0;
        for entry in self.entries.iter().filter(|entry| entry.owner == overlay) {
            if let Some(change) = changes.get_mut(count) {
                *change = (usize::from(entry.slot), entry.assign);
                count += 1;
            }
        }
        self.clear(overlay);
        for &(slot, assign) in &changes[..count] {
            let _ = self.set(base, slot, assign);
        }
    }

    /// Gives `owner`, whose entries are cleared, the assignments `defaults`
    /// asks for, by slot.
    ///
    /// # Errors
    ///
    /// [`Full`] when not all of them fit; those that do are taken.
    pub fn seed(&mut self, owner: Owner, defaults: &[(usize, Assign)]) -> Result<(), Full> {
        self.clear(owner);
        let mut result = Ok(());
        for &(slot, assign) in defaults {
            if self.set(owner, slot, assign).is_err() {
                result = Err(Full);
            }
        }
        result
    }

    /// How many entries are taken.
    #[must_use]
    pub fn used(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.owner != Owner::FREE)
            .count()
    }

    /// Where each of `owner`'s slots has its entry: one walk through the
    /// pool.
    fn index(&self, owner: Owner) -> SlotIndex {
        let mut index = [NO_ENTRY; MAX_SLOTS];
        for (at, entry) in self.entries.iter().enumerate() {
            if entry.owner == owner
                && let (Some(place), Ok(at)) =
                    (index.get_mut(usize::from(entry.slot)), u8::try_from(at))
            {
                *place = at;
            }
        }
        index
    }

    /// `base`'s entries, with `overlay`'s in place of theirs.
    fn merged_index(&self, base: Owner, overlay: Owner) -> SlotIndex {
        let mut index = self.index(base);
        for (at, entry) in self.entries.iter().enumerate() {
            if entry.owner == overlay
                && let (Some(place), Ok(at)) =
                    (index.get_mut(usize::from(entry.slot)), u8::try_from(at))
            {
                *place = at;
            }
        }
        index
    }

    /// The copy a freeze edits, to read: `base`'s part with `overlay`'s
    /// changes over it.
    #[must_use]
    pub fn overlay_view(&self, base: Owner, overlay: Owner) -> Assignments<'_> {
        Assignments {
            pool: self,
            index: self.merged_index(base, overlay),
        }
    }

    /// `owner`'s part, to read.
    #[must_use]
    pub fn view(&self, owner: Owner) -> Assignments<'_> {
        Assignments {
            pool: self,
            index: self.index(owner),
        }
    }

    /// `owner`'s part, to change.
    pub fn view_mut(&mut self, owner: Owner) -> AssignmentsMut<'_> {
        let index = self.index(owner);
        AssignmentsMut {
            pool: self,
            owner,
            base: None,
            index,
        }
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
/// `observe` see.
#[derive(Debug, Clone, Copy)]
pub struct Assignments<'a> {
    pool: &'a AssignPool,
    index: SlotIndex,
}

impl Assignments<'static> {
    /// No assignment at all: what an applet built before any host sees.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            pool: &EMPTY,
            index: [NO_ENTRY; MAX_SLOTS],
        }
    }
}

impl Assignments<'_> {
    /// The entry of `slot`, if it has one.
    fn entry(&self, slot: usize) -> Option<&Entry> {
        let at = *self.index.get(slot)?;
        self.pool.entries.get(usize::from(at))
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
        self.entry(slot)
            .and_then(|entry| entry.assign.reading(entry.raw))
    }

    /// What `slot`'s input read last, unshaped.
    #[must_use]
    pub fn raw(&self, slot: usize) -> MilliVolts {
        self.entry(slot).map_or(0, |entry| entry.raw)
    }

    /// The name of the port `slot`'s input reads, if it reads one that is
    /// there.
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
        super::draw_input(
            frame,
            &self.assign(slot),
            self.port_name(slot),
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
    base: Option<Owner>,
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

    /// Gives parameter `slot` the assignment `assign`, and finds its entry
    /// again: taken, moved or freed.
    ///
    /// # Errors
    ///
    /// [`Full`] for a new entry the pool has no room for.
    pub fn set(&mut self, slot: usize, assign: Assign) -> Result<(), Full> {
        if let Some(base) = self.base {
            let result = self.pool.set_overlay(self.owner, slot, assign);
            self.index = self.pool.merged_index(base, self.owner);
            result
        } else {
            let result = self.pool.set(self.owner, slot, assign);
            self.index = self.pool.index(self.owner);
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
    /// for is not taken, and the submenu says so.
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
        let open = sweep.is_some_and(|sweep| editor.follow(&mut assign, input, sweep));
        if assign != before {
            self.full = assigned.set(*slot, assign).is_err();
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
        pool.read(owner(1), &input);
        assert_eq!(pool.raw(owner(0), 1), 0, "only the owner's entries");
        pool.read(owner(0), &input);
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
        pool.seed(owner(2), &[(0, on(CvChannel::One))]).unwrap();
        assert_eq!(pool.get(owner(2), 7), Assign::NONE);
        assert_eq!(pool.get(owner(2), 0), on(CvChannel::One));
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
    fn owners_stop_at_the_last_slot_and_the_copy_has_its_own() {
        assert!(Owner::instance(crate::apps::MAX_INSTANCES).is_none());
        assert_ne!(owner(0), Owner::EDITED);
    }
}
