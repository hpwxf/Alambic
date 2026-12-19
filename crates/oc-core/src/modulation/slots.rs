//! Where an applet's assignable parameters keep their CV inputs
//! (journal/D-045): a parameter's slot is its rank among the
//! [`ParamSpec::assignable`] parameters of its applet ([`slot_of`]), so that
//! the parameter's index alone names its input, without a table of its own
//! in each applet. The inputs themselves are the host's, in its pool
//! (`super::pool`, journal/D-056).

use crate::apps::param::ParamSpec;

/// The slot of parameter `index` among `specs`: its rank among the
/// assignable ones, `None` for one that takes no input or past the last.
#[must_use]
pub fn slot_of(specs: &[ParamSpec], index: usize) -> Option<usize> {
    let spec = specs.get(index)?;
    spec.assignable
        .then(|| specs[..index].iter().filter(|spec| spec.assignable).count())
}

/// The parameter among `specs` whose slot is `slot`, `None` past the last
/// assignable one: [`slot_of`] the other way.
#[must_use]
pub fn param_at(specs: &[ParamSpec], slot: usize) -> Option<usize> {
    let mut assignable = specs.iter().enumerate().filter(|(_, spec)| spec.assignable);
    assignable.nth(slot).map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::slot_of;
    use crate::apps::param::{ParamSpec, Unit};

    #[test]
    fn a_slot_is_the_rank_among_the_assignable_parameters() {
        let number = ParamSpec::number("N", (0, 9), 1, 0, Unit::None);
        let specs = [
            number.assignable(),
            ParamSpec::toggle("T"),
            number.assignable(),
            number,
            number.assignable(),
        ];
        assert_eq!(slot_of(&specs, 0), Some(0));
        assert_eq!(slot_of(&specs, 1), None, "takes no input");
        assert_eq!(slot_of(&specs, 2), Some(1));
        assert_eq!(slot_of(&specs, 3), None);
        assert_eq!(slot_of(&specs, 4), Some(2));
        assert_eq!(slot_of(&specs, 5), None, "past the last");
    }
}
