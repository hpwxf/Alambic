//! The order the host updates its slots in (journal/D-048, revision of
//! 2026-12-05): a slot that reads a port of another comes after it, so that
//! it reads the level that slot publishes on this tick, not on the last.
//!
//! The graph is per slot, not per port, as one `update` computes every port
//! of an applet. It is rebuilt on every tick: with four slots that costs
//! less than keeping it in step with every change of route or assignment,
//! and no change is ever missed. A cycle is cut by a fixed rule: among the
//! slots left, the first updated is one whose links still waiting are all
//! CV assignments, else the lowest; the links still waiting into it read
//! the last tick. So an assignment is cut before a clock or trigger input,
//! and otherwise the link into the lowest slot.

use super::MAX_INSTANCES;

/// How one slot reads another's ports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Link {
    /// Not at all.
    #[default]
    None,
    /// A CV assignment of one of its settings reads one.
    Assign,
    /// One of its input ports (a clock, a trigger, a CV) reads one: the
    /// stronger link, the last a cycle is cut on.
    Input,
}

/// Every slot's links to the others: `links[reader][source]`. A slot's
/// link to itself is ignored: an applet reads its own ports as they were on
/// the last tick, whatever the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Links([[Link; MAX_INSTANCES]; MAX_INSTANCES]);

impl Links {
    /// No slot reads another: the slots' own order.
    pub const NONE: Self = Self([[Link::None; MAX_INSTANCES]; MAX_INSTANCES]);

    /// Notes that slot `reader` reads a port of slot `source` by `link`,
    /// keeping the stronger of two links; nothing for a slot past the last.
    pub fn add(&mut self, reader: usize, source: usize, link: Link) {
        if let Some(held) = self.0.get_mut(reader).and_then(|row| row.get_mut(source)) {
            *held = (*held).max(link);
        }
    }

    /// How `reader` reads `source`.
    #[must_use]
    pub fn get(&self, reader: usize, source: usize) -> Link {
        if reader == source {
            return Link::None;
        }
        self.0
            .get(reader)
            .and_then(|row| row.get(source))
            .copied()
            .unwrap_or_default()
    }

    /// The order to update the slots in: every slot once, each after the
    /// slots it reads, a cycle cut by the rule of the module.
    #[must_use]
    pub fn order(&self) -> [usize; MAX_INSTANCES] {
        let mut order = [0; MAX_INSTANCES];
        let mut done = [false; MAX_INSTANCES];
        for place in &mut order {
            // The strongest link from `reader` to a slot not updated yet.
            let waiting = |reader: usize| {
                (0..MAX_INSTANCES)
                    .filter(|&source| !done[source])
                    .map(|source| self.get(reader, source))
                    .max()
                    .unwrap_or_default()
            };
            let left = || (0..MAX_INSTANCES).filter(|&slot| !done[slot]);
            let next = left()
                .find(|&slot| waiting(slot) == Link::None)
                .or_else(|| left().find(|&slot| waiting(slot) == Link::Assign))
                .or_else(|| left().next())
                .unwrap_or(0);
            done[next] = true;
            *place = next;
        }
        order
    }
}

#[cfg(test)]
mod tests {
    use super::{Link, Links};

    #[test]
    fn without_links_the_slots_go_in_their_order() {
        assert_eq!(Links::NONE.order(), [0, 1, 2, 3]);
    }

    #[test]
    fn a_reader_comes_after_its_source() {
        let mut links = Links::NONE;
        // 0 reads 1's clock, 1 reads 3's CV.
        links.add(0, 1, Link::Input);
        links.add(1, 3, Link::Assign);
        assert_eq!(links.order(), [2, 3, 1, 0]);
    }

    #[test]
    fn a_cycle_cuts_an_assignment_before_an_input() {
        let mut links = Links::NONE;
        // 0 reads 1's trigger; 1 reads 0's level by an assignment.
        links.add(0, 1, Link::Input);
        links.add(1, 0, Link::Assign);
        assert_eq!(links.order(), [2, 3, 1, 0], "1's assignment cut");
    }

    #[test]
    fn a_cycle_of_inputs_cuts_the_link_into_the_lowest_slot() {
        let mut links = Links::NONE;
        links.add(1, 2, Link::Input);
        links.add(2, 1, Link::Input);
        assert_eq!(links.order(), [0, 3, 1, 2], "1 reads the last tick of 2");
    }

    #[test]
    fn its_own_ports_and_a_weaker_link_change_nothing() {
        let mut links = Links::NONE;
        links.add(2, 2, Link::Input);
        assert_eq!(links.order(), [0, 1, 2, 3]);
        links.add(0, 1, Link::Input);
        links.add(0, 1, Link::Assign);
        assert_eq!(links.get(0, 1), Link::Input, "the stronger kept");
        links.add(9, 0, Link::Input);
        assert_eq!(links.order(), [1, 0, 2, 3]);
    }
}
