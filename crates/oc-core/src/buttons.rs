//! Debouncing, edge detection and chord arbitration for the front-panel buttons.
//!
//! Every applet used to debounce the buttons itself. With more than one applet
//! that duplication stops being harmless: the `up` + `down` chord that opens the
//! app menu has to be arbitrated *before* an applet sees anything, otherwise the
//! first of the two buttons fires its own action long before the chord is even
//! detectable — a human pressing "both together" lands the two presses twenty to
//! fifty milliseconds apart, while the debouncer settles in three.
//!
//! The chord's arbitration is deliberately timer-free: `up` and `down` act on
//! **release**, and only when the chord did not form while they were down, so
//! the chord has no delay to tune. Only the long press below counts time.
//!
//! The two encoder switches have a chord of their own, both held together
//! (journal/D-075): it fires once, on the press that completes it, and gives
//! both switches to it, so that neither fires a tap or a long press. Their
//! press still fires at once, for the engine's pages, which take no chord;
//! an applet, whose screen does, acts on the tap, the release, so that the
//! first switch of a chord does nothing there.
//!
//! Every button also tells a long press from a short one (journal/D-046):
//! held [`LONG_PRESS_TICKS`], it fires its long action once, while still
//! down; released before, it was a tap. `up` and `down` act on release only
//! when the press was short, so a long press never also changes the
//! applet; an encoder switch has fired on press already, and an applet that
//! gives it a long action reads its tap instead. Counted in ticks, so the
//! same on every backend.

use crate::debounce::{DEFAULT_STABLE_SAMPLES, Debouncer, Edge};
use crate::platform::{BUTTONS, Button, ControlEvents};

/// How long a button is held for a long press: one second of ticks at the
/// 1 kHz loop (journal/D-046), to be tuned on the module.
pub const LONG_PRESS_TICKS: u32 = 1_000;

/// The two buttons taking part in the menu chord.
///
/// Their position here is what `ButtonReader::pending` is indexed by.
const CHORD_BUTTONS: [Button; 2] = [Button::Up, Button::Down];

/// What the buttons did during one tick, after debouncing and arbitration.
///
/// `pressed` is the *action* of a button, true for exactly one tick; an applet
/// reacts to it and never to a raw level. `held` is the debounced level, for the
/// rare case where an applet wants to know a button is still down; a button
/// whose press was a page's reads as not held until it is released.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ButtonEvents {
    pressed: [bool; BUTTONS],
    held: [bool; BUTTONS],
    long: [bool; BUTTONS],
    tapped: [bool; BUTTONS],
    menu_chord: bool,
    encoder_chord: bool,
    /// Whether any button went down on this tick, whatever its action.
    touched: bool,
}

impl ButtonEvents {
    /// Whether this button's action fires on this tick.
    #[must_use]
    pub fn pressed(&self, button: Button) -> bool {
        self.pressed.get(button.index()).copied().unwrap_or(false)
    }

    /// Whether this button is currently held, after debouncing, its press not
    /// swallowed by the page it closed.
    #[must_use]
    pub fn held(&self, button: Button) -> bool {
        self.held.get(button.index()).copied().unwrap_or(false)
    }

    /// Whether this button has been held [`LONG_PRESS_TICKS`] on this
    /// tick: its long action, once a press. Never for `up` or `down` held
    /// in the chord.
    #[must_use]
    pub fn long_pressed(&self, button: Button) -> bool {
        self.long.get(button.index()).copied().unwrap_or(false)
    }

    /// Whether this button was released on this tick before its long press
    /// fired: the short action of a button that has a long one too.
    #[must_use]
    pub fn tapped(&self, button: Button) -> bool {
        self.tapped.get(button.index()).copied().unwrap_or(false)
    }

    /// Whether `up` and `down` became held together on this tick.
    #[must_use]
    pub const fn menu_chord(&self) -> bool {
        self.menu_chord
    }

    /// Whether both encoder switches became held together on this tick,
    /// neither having fired a long press nor been taken by a page.
    #[must_use]
    pub const fn encoder_chord(&self) -> bool {
        self.encoder_chord
    }

    /// Whether any button went down on this tick, after debouncing: the
    /// press itself, before `up` or `down` knows whether it is a tap, a
    /// long press or half of the chord. What wakes the screen from the
    /// screensaver (journal/D-070).
    #[must_use]
    pub const fn touched(&self) -> bool {
        self.touched
    }

    /// Drops every action and level, keeping the events otherwise valid.
    ///
    /// Used when the panel belongs to something other than the running applet.
    pub const fn silence(&mut self) {
        self.pressed = [false; BUTTONS];
        self.held = [false; BUTTONS];
        self.long = [false; BUTTONS];
        self.tapped = [false; BUTTONS];
        self.menu_chord = false;
        self.encoder_chord = false;
        self.touched = false;
    }
}

/// Debounces the four buttons and resolves the `up` + `down` chord.
#[derive(Debug, Clone, Copy)]
pub struct ButtonReader {
    debouncers: [Debouncer; BUTTONS],
    /// Whether `up` / `down` is down with its action not yet resolved.
    pending: [bool; 2],
    /// Whether a chord is standing, so holding both does not fire it again.
    chord_active: bool,
    /// The same for the encoders' chord.
    encoder_chord_active: bool,
    /// Ticks each button has been held, from its debounced press.
    held_ticks: [u32; BUTTONS],
    /// Whether each button's long press fired since it went down.
    long_fired: [bool; BUTTONS],
    /// Whether each button's press was taken by something else (the page
    /// it closed), so its long press and its tap fire nothing, and it is
    /// not held for anyone.
    swallowed: [bool; BUTTONS],
}

impl ButtonReader {
    /// A reader with every button released.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            debouncers: [Debouncer::new(DEFAULT_STABLE_SAMPLES); BUTTONS],
            pending: [false; 2],
            chord_active: false,
            encoder_chord_active: false,
            held_ticks: [0; BUTTONS],
            long_fired: [false; BUTTONS],
            swallowed: [false; BUTTONS],
        }
    }

    /// Gives every button held now to whatever acted on it: until released,
    /// none fires a long press, a tap or, for `up` and `down`, its action,
    /// nor reads as held (`CONTOUR`'s gate by hand).
    /// The engine calls it when one of its pages closes on a click, so the
    /// click that launched an applet from the menu, or closed any other
    /// page, does not also reach the applet shown after it.
    pub fn swallow(&mut self) {
        for (index, debouncer) in self.debouncers.iter().enumerate() {
            if debouncer.state() {
                self.swallowed[index] = true;
            }
        }
        self.pending = [false; 2];
    }

    /// Consumes one poll of the raw controls and returns the resulting actions.
    pub fn update(&mut self, controls: &ControlEvents) -> ButtonEvents {
        let mut events = ButtonEvents::default();
        let mut edges = [None; BUTTONS];

        for (index, debouncer) in self.debouncers.iter_mut().enumerate() {
            let Some(button) = Button::from_index(index) else {
                continue;
            };
            edges[index] = debouncer.update(controls.is_down(button));
            events.held[index] = debouncer.state();
            events.touched |= edges[index] == Some(Edge::Rising);
        }

        for button in [Button::LeftEncoder, Button::RightEncoder] {
            events.pressed[button.index()] = edges[button.index()] == Some(Edge::Rising);
        }

        for (slot, button) in CHORD_BUTTONS.into_iter().enumerate() {
            if edges[button.index()] == Some(Edge::Rising) {
                self.pending[slot] = true;
            }
        }

        // Both held at once is the chord, whatever the gap between the two
        // presses. It fires once and swallows both pending actions; releasing
        // either button arms it again, so `up`+`down`, release `up`, press `up`
        // again is a second chord rather than a dead gesture. A swallowed
        // button is not half of one: its press already did what it did, as
        // waking the screen from the screensaver (journal/D-070).
        let both_held = events.held[Button::Up.index()] && events.held[Button::Down.index()];
        let swallowed = self.swallowed[Button::Up.index()] || self.swallowed[Button::Down.index()];
        if both_held {
            if !self.chord_active && !swallowed {
                events.menu_chord = true;
                self.chord_active = true;
                self.pending = [false; 2];
            }
        } else {
            self.chord_active = false;
        }

        // The encoders' chord: once both are held, unless either was spent
        // already, by a long press or a page it closed. It takes both
        // switches, as a page takes the click that closed it. A page that
        // took one takes the other with it: that chord was meant for the
        // page, and its second switch must not reach what is shown next.
        let encoders = [Button::LeftEncoder.index(), Button::RightEncoder.index()];
        if encoders.iter().all(|&index| events.held[index]) {
            let taken = encoders.iter().any(|&index| self.swallowed[index]);
            let long = encoders.iter().any(|&index| self.long_fired[index]);
            if !self.encoder_chord_active && !taken && !long {
                events.encoder_chord = true;
            }
            if events.encoder_chord || taken {
                for index in encoders {
                    self.swallowed[index] = true;
                }
            }
            self.encoder_chord_active = true;
        } else {
            self.encoder_chord_active = false;
        }

        // A long press fires while the button is still down; `up` and
        // `down` only while their action is pending, so never in the chord,
        // and their release then fires nothing.
        for index in 0..BUTTONS {
            if !events.held[index] {
                continue;
            }
            self.held_ticks[index] = self.held_ticks[index].saturating_add(1);
            let chord_slot = CHORD_BUTTONS.iter().position(|b| b.index() == index);
            let armed = chord_slot.is_none_or(|slot| self.pending[slot]);
            if armed
                && !self.long_fired[index]
                && !self.swallowed[index]
                && self.held_ticks[index] >= LONG_PRESS_TICKS
            {
                events.long[index] = true;
                self.long_fired[index] = true;
                if let Some(slot) = chord_slot {
                    self.pending[slot] = false;
                }
            }
        }

        for (slot, button) in CHORD_BUTTONS.into_iter().enumerate() {
            if edges[button.index()] != Some(Edge::Falling) {
                continue;
            }
            if self.pending[slot] {
                events.pressed[button.index()] = true;
                events.tapped[button.index()] = true;
            }
            self.pending[slot] = false;
        }

        for button in [Button::LeftEncoder, Button::RightEncoder] {
            let index = button.index();
            if edges[index] == Some(Edge::Falling)
                && !self.long_fired[index]
                && !self.swallowed[index]
            {
                events.tapped[index] = true;
            }
        }

        for index in 0..BUTTONS {
            if !events.held[index] {
                self.held_ticks[index] = 0;
                self.long_fired[index] = false;
                self.swallowed[index] = false;
            }
            events.held[index] &= !self.swallowed[index];
        }

        events
    }
}

impl Default for ButtonReader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{ButtonEvents, ButtonReader};
    use crate::platform::{BUTTONS, Button, ControlEvents, ENCODERS};

    /// What a run of ticks produced, summed. `no_std` rules out collecting the
    /// events into a `Vec`, and a tally is what every test here asks for anyway.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    struct Tally {
        chords: u32,
        presses: [u32; BUTTONS],
        last: ButtonEvents,
    }

    impl Tally {
        fn add(&mut self, events: ButtonEvents) {
            self.chords += u32::from(events.menu_chord());
            for button in Button::ALL {
                self.presses[button.index()] += u32::from(events.pressed(button));
            }
            self.last = events;
        }

        const fn presses(&self, button: Button) -> u32 {
            self.presses[button.index()]
        }
    }

    /// Feeds one sample with exactly `held` down.
    fn step(reader: &mut ButtonReader, held: &[Button]) -> ButtonEvents {
        let mut controls = ControlEvents {
            encoder_delta: [0; ENCODERS],
            button_down: [false; BUTTONS],
        };
        for button in held {
            controls.button_down[button.index()] = true;
        }
        reader.update(&controls)
    }

    /// Feeds `count` identical samples into `tally`.
    fn steps(reader: &mut ButtonReader, held: &[Button], count: usize, tally: &mut Tally) {
        for _ in 0..count {
            tally.add(step(reader, held));
        }
    }

    #[test]
    fn a_lone_press_only_fires_once_the_button_is_released() {
        let mut reader = ButtonReader::new();
        let mut down = Tally::default();
        steps(&mut reader, &[Button::Up], 10, &mut down);
        assert_eq!(
            down.presses(Button::Up),
            0,
            "holding up must not fire anything: the chord may still form"
        );
        assert!(down.last.held(Button::Up));

        let mut released = Tally::default();
        steps(&mut reader, &[], 10, &mut released);
        assert_eq!(
            released.presses(Button::Up),
            1,
            "releasing fires the action exactly once"
        );
    }

    #[test]
    fn any_button_touches_once_as_it_goes_down() {
        for button in Button::ALL {
            let mut reader = ButtonReader::new();
            let touches = (0..10)
                .filter(|_| step(&mut reader, &[button]).touched())
                .count();
            assert_eq!(touches, 1, "{button:?}: once, while held");
            assert!(
                (0..10).all(|_| !step(&mut reader, &[]).touched()),
                "{button:?}: not on its release"
            );
        }
    }

    #[test]
    fn two_successive_presses_fire_twice() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        for _ in 0..2 {
            steps(&mut reader, &[Button::Down], 6, &mut tally);
            steps(&mut reader, &[], 6, &mut tally);
        }
        assert_eq!(tally.presses(Button::Down), 2);
    }

    #[test]
    fn a_slow_chord_fires_once_and_swallows_both_presses() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        // Forty ticks apart: far wider than the three-sample debounce window,
        // and representative of a real two-thumb press.
        steps(&mut reader, &[Button::Up], 40, &mut tally);
        steps(&mut reader, &[Button::Up, Button::Down], 20, &mut tally);
        steps(&mut reader, &[], 20, &mut tally);

        assert_eq!(tally.chords, 1, "the chord fires exactly once");
        assert_eq!(
            (tally.presses(Button::Up), tally.presses(Button::Down)),
            (0, 0),
            "neither button fires its own action"
        );
    }

    #[test]
    fn pressing_both_in_the_same_tick_is_one_chord() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        steps(&mut reader, &[Button::Up, Button::Down], 20, &mut tally);
        assert_eq!(tally.chords, 1, "holding the chord does not repeat it");
        steps(&mut reader, &[], 10, &mut tally);
        assert_eq!(tally.chords, 1, "releasing does not fire another");
    }

    #[test]
    fn one_after_the_other_is_two_single_presses_and_no_chord() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        steps(&mut reader, &[Button::Up], 8, &mut tally);
        steps(&mut reader, &[], 8, &mut tally);
        steps(&mut reader, &[Button::Down], 8, &mut tally);
        steps(&mut reader, &[], 8, &mut tally);

        assert_eq!(
            tally.chords, 0,
            "the presses never overlap, so there is no chord"
        );
        assert_eq!(
            (tally.presses(Button::Up), tally.presses(Button::Down)),
            (1, 1)
        );
    }

    #[test]
    fn releasing_one_button_arms_the_chord_again() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        steps(&mut reader, &[Button::Up, Button::Down], 10, &mut tally);
        // Let go of up only; down stays held throughout.
        steps(&mut reader, &[Button::Down], 10, &mut tally);
        steps(&mut reader, &[Button::Up, Button::Down], 10, &mut tally);
        assert_eq!(
            tally.chords, 2,
            "pressing up again while down is held is a second chord"
        );

        steps(&mut reader, &[], 10, &mut tally);
        assert_eq!(
            (tally.presses(Button::Up), tally.presses(Button::Down)),
            (0, 0),
            "every press was consumed by a chord"
        );
    }

    #[test]
    fn a_bouncing_contact_still_fires_a_single_press() {
        let mut reader = ButtonReader::new();
        for raw in [true, false, true, false, true, true, true, true] {
            let held: &[Button] = if raw { &[Button::Up] } else { &[] };
            step(&mut reader, held);
        }
        let mut tally = Tally::default();
        steps(&mut reader, &[], 8, &mut tally);
        assert_eq!(tally.presses(Button::Up), 1);
    }

    #[test]
    fn the_encoder_switches_still_act_on_press() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        steps(
            &mut reader,
            &[Button::LeftEncoder, Button::RightEncoder],
            6,
            &mut tally,
        );
        assert_eq!(
            (
                tally.presses(Button::LeftEncoder),
                tally.presses(Button::RightEncoder)
            ),
            (1, 1),
            "encoder presses are not deferred to release"
        );
        assert_eq!(
            tally.chords, 0,
            "the encoder switches take no part in the chord"
        );
    }

    #[test]
    fn held_follows_the_debounced_level_through_a_chord() {
        let mut reader = ButtonReader::new();
        let mut tally = Tally::default();
        steps(&mut reader, &[Button::Up, Button::Down], 8, &mut tally);
        assert!(tally.last.held(Button::Up) && tally.last.held(Button::Down));

        steps(&mut reader, &[], 8, &mut tally);
        assert!(!tally.last.held(Button::Up) && !tally.last.held(Button::Down));
    }

    #[test]
    fn silencing_drops_every_action() {
        let mut reader = ButtonReader::new();
        step(&mut reader, &[Button::LeftEncoder]);
        step(&mut reader, &[Button::LeftEncoder]);
        let mut events = step(&mut reader, &[Button::LeftEncoder]);
        assert!(events.held(Button::LeftEncoder));

        events.silence();
        assert!(!events.held(Button::LeftEncoder));
        assert!(!events.pressed(Button::LeftEncoder));
        assert!(!events.menu_chord());
    }

    #[test]
    fn a_long_press_fires_once_while_held_and_its_release_nothing() {
        use super::LONG_PRESS_TICKS;
        let ticks = usize::try_from(LONG_PRESS_TICKS).unwrap();
        for button in Button::ALL {
            let mut reader = ButtonReader::new();
            let mut held = Tally::default();
            let mut longs = 0;
            for _ in 0..ticks + 50 {
                let events = step(&mut reader, &[button]);
                longs += u32::from(events.long_pressed(button));
                held.add(events);
            }
            assert_eq!(longs, 1, "{button:?}: once, while held");
            let mut released = Tally::default();
            let mut taps = 0;
            for _ in 0..10 {
                let events = step(&mut reader, &[]);
                taps += u32::from(events.tapped(button));
                released.add(events);
            }
            assert_eq!(taps, 0, "{button:?}: a long press is no tap");
            if matches!(button, Button::Up | Button::Down) {
                assert_eq!(
                    held.presses(button) + released.presses(button),
                    0,
                    "{button:?}: a long press is not also the short action"
                );
            }
        }
    }

    #[test]
    fn a_short_press_is_a_tap() {
        for button in Button::ALL {
            let mut reader = ButtonReader::new();
            let mut tally = Tally::default();
            steps(&mut reader, &[button], 20, &mut tally);
            let mut taps = 0;
            for _ in 0..10 {
                taps += u32::from(step(&mut reader, &[]).tapped(button));
            }
            assert_eq!(taps, 1, "{button:?}");
        }
    }

    #[test]
    fn the_chord_held_long_fires_no_long_press() {
        use super::LONG_PRESS_TICKS;
        let mut reader = ButtonReader::new();
        let mut longs = 0;
        for _ in 0..LONG_PRESS_TICKS + 50 {
            let events = step(&mut reader, &[Button::Up, Button::Down]);
            longs +=
                u32::from(events.long_pressed(Button::Up) || events.long_pressed(Button::Down));
        }
        assert_eq!(longs, 0);
    }

    /// Counts each event of a run: chords of the encoders, taps and long
    /// presses of either switch.
    fn encoder_events(reader: &mut ButtonReader, run: &[(&[Button], u32)]) -> [u32; 3] {
        let mut counts = [0; 3];
        for &(held, ticks) in run {
            for _ in 0..ticks {
                let events = step(reader, held);
                let encoders = [Button::LeftEncoder, Button::RightEncoder];
                counts[0] += u32::from(events.encoder_chord());
                counts[1] += encoders
                    .iter()
                    .map(|&b| u32::from(events.tapped(b)))
                    .sum::<u32>();
                counts[2] += encoders
                    .iter()
                    .map(|&b| u32::from(events.long_pressed(b)))
                    .sum::<u32>();
            }
        }
        counts
    }

    #[test]
    fn both_encoder_switches_held_are_one_chord_and_no_tap() {
        use super::LONG_PRESS_TICKS;
        const BOTH: &[Button] = &[Button::LeftEncoder, Button::RightEncoder];
        for first in [Button::LeftEncoder, Button::RightEncoder] {
            let mut reader = ButtonReader::new();
            let counts = encoder_events(
                &mut reader,
                &[
                    (&[first], 30),
                    (BOTH, LONG_PRESS_TICKS + 50),
                    (&[first], 30),
                    (&[], 10),
                ],
            );
            assert_eq!(counts, [1, 0, 0], "{first:?} first");
        }
    }

    #[test]
    fn a_switch_spent_makes_no_encoder_chord() {
        use super::LONG_PRESS_TICKS;
        const BOTH: &[Button] = &[Button::LeftEncoder, Button::RightEncoder];
        // Its long press fired first.
        let mut reader = ButtonReader::new();
        let long = [
            (&[Button::LeftEncoder][..], LONG_PRESS_TICKS + 5),
            (BOTH, 20),
        ];
        assert_eq!(encoder_events(&mut reader, &long), [0, 0, 1]);
        // Its press taken by a page.
        let mut reader = ButtonReader::new();
        encoder_events(&mut reader, &[(&[Button::LeftEncoder], 10)]);
        reader.swallow();
        let counts = encoder_events(&mut reader, &[(BOTH, 20), (&[], 10)]);
        assert_eq!(
            counts,
            [0, 0, 0],
            "taken with it, the other one taps nothing"
        );
    }
}
