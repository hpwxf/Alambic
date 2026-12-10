//! The DAC's side of the real-time path (journal/D-033, D-040): the PIT
//! that times each burst, the DMA that copies the ring to the bus, the
//! voices the interrupt fills the ring with, and what the loop hands them.

use teensy4_bsp::hal::dma::channel::Channel;
use teensy4_bsp::hal::pit::{self, Pit};
use teensy4_bsp::ral::lpspi::TCR;

use cortex_m::peripheral::DWT;

use oc_core::calibration::CvOutputCalibration;
use oc_core::platform::{AnalogOut, CV_CHANNELS, CvChannel, MilliVolts};
use oc_core::playback::{Changes, Follower, Patch, Voices};
use oc_core::profile::Stat;
use oc_drivers::dac8565::channel_word;
use oc_drivers::wait::{Outcome, Reading, Runs, Ticks, Wait};

use super::irq::{SLOT_WORDS, SLOTS};
use super::{Bus, MAILBOX, STATE, periods};
use oc_board as board;

/// The PIT channel that triggers the DMA ([`board::AUDIO_DMA_CHANNEL`]).
const DAC_TIMER: pit::Channel = pit::Channel::Chan0;

/// The command the DMA queues before each DAC word: a 24-bit frame on
/// PCS0, mode 0, most significant bit first, the echo kept (it counts the
/// bursts). `imxrt-hal`'s `Transaction` has no raw value to put in a buffer.
const DAC_TCR: u32 = (23 << TCR::FRAMESZ::offset) | ((board::DAC_PCS as u32) << TCR::PCS::offset);

/// The DAC's half of the mailbox: what the loop leaves for the samples,
/// what the interrupt played and measured of them.
pub(super) struct DacMail {
    /// What the engine's patch changed since the interrupt last took it:
    /// the setups prepared for the slots that moved, every route and held
    /// level.
    changes: Changes,
    calibration: [CvOutputCalibration; CV_CHANNELS],
    /// Set when `changes` or `calibration` changed since the interrupt took
    /// them.
    fresh: bool,
    /// The levels of the last sample the interrupt computed, for the engine
    /// to report (`oc_core::Engine::set_played`).
    played: [MilliVolts; CV_CHANNELS],
    /// DAC bursts the interrupt has seen, wrapping.
    pub(super) bursts: u32,
    /// Rendering one sample, in core cycles.
    pub(super) voice: Stat,
    /// Taking new parameters, in core cycles.
    pub(super) voice_params: Stat,
}

impl DacMail {
    /// Nothing to play: every output at rest, the factory calibration.
    pub(super) const fn new() -> Self {
        Self {
            changes: Changes::SILENCE,
            calibration: [CvOutputCalibration::FACTORY; CV_CHANNELS],
            fresh: false,
            played: [0; CV_CHANNELS],
            bursts: 0,
            voice: Stat::new(),
            voice_params: Stat::new(),
        }
    }
}

/// The DAC's side: the trigger, the DMA that copies the ring, the voices
/// that fill it.
pub(super) struct Audio {
    pit: Pit,
    pub(super) dma: Channel,
    voices: Voices,
    calibration: [CvOutputCalibration; CV_CHANNELS],
    /// The ring slot the DMA reads at its next trigger.
    dma_next: usize,
    /// DAC bursts whose four echoes came back, wrapping.
    completed: usize,
}

/// Writes 0 V, by `calibration`, in every slot of the ring, while the
/// interrupt cannot run: before the DMA and the interrupt start
/// ([`Audio::start`]: the DMA reads no slot), or inside a critical section
/// with the DMA's requests stopped ([`Publisher::rest_outputs`]: the DMA
/// reads no slot once [`settle_dma`] saw its channel idle; otherwise a
/// minor loop may still read, word by word, see `irq::write_slot`).
fn fill_ring(calibration: &[CvOutputCalibration; CV_CHANNELS]) {
    let rest = slot_words(&core::array::from_fn(|index| calibration[index].to_code(0)));
    for slot in 0..SLOTS {
        super::irq::write_slot(slot, &rest);
    }
}

/// The ring slot for `codes`.
fn slot_words(codes: &[u16; CV_CHANNELS]) -> [u32; SLOT_WORDS] {
    let mut words = [0; SLOT_WORDS];
    for channel in CvChannel::ALL {
        let index = channel.index();
        words[2 * index] = DAC_TCR;
        words[2 * index + 1] = channel_word(channel, codes[index]);
    }
    words
}

impl Audio {
    /// Fills the ring with 0 V (factory calibration), sets the PIT's period
    /// and programs the DMA to `tdr`, LPSPI4's transmit data register; the
    /// trigger waits for [`Self::enable_trigger`].
    pub(super) fn start(mut pit: Pit, mut dma: Channel, tdr: *const u32) -> Self {
        fill_ring(&[CvOutputCalibration::FACTORY; CV_CHANNELS]);
        pit.disable(DAC_TIMER);
        pit.set_load_timer_value(DAC_TIMER, board::AUDIO_PERIOD_COUNTS);
        pit.clear_elapsed(DAC_TIMER);
        super::irq::start_dma(&mut dma, tdr);
        Self {
            pit,
            dma,
            voices: Voices::new(board::AUDIO_RATE_HZ),
            calibration: [CvOutputCalibration::FACTORY; CV_CHANNELS],
            dma_next: 0,
            completed: 0,
        }
    }

    /// Lets the PIT trigger the DMA, one burst a period from now on.
    pub(super) fn enable_trigger(&mut self) {
        self.pit.enable(DAC_TIMER);
    }

    /// Counts the bursts whose echo is complete, four words each, and finds
    /// the slot the DMA reads next; the one just queued, if its echo is not
    /// complete, is in flight. The DMA has read every slot of both.
    pub(super) fn count_bursts(&mut self, bus: &mut Bus, mail: &mut DacMail) {
        let received = usize::from(bus.spi.fifo_status().rxcount);
        let bursts = received / CV_CHANNELS;
        for _ in 0..bursts * CV_CHANNELS {
            let _ = bus.spi.read_data();
        }
        self.completed = self.completed.wrapping_add(bursts);
        mail.bursts = mail.bursts.wrapping_add(u32::try_from(bursts).unwrap_or(0));
        let in_flight = usize::from(!bus.burst_out());
        self.dma_next = (self.completed + in_flight) % SLOTS;
    }

    /// Takes what the loop left, then computes the next sample and writes it
    /// two slots ahead of the DMA: the one after its next read.
    pub(super) fn write_next(&mut self, mail: &mut DacMail) {
        // Timed apart from the rest (journal/D-039): within the wait for
        // the burst's echo, `audio` cannot see them. The parameters come
        // prepared: taking them is a copy (journal/D-040).
        if mail.fresh {
            let start = DWT::cycle_count();
            self.voices.apply(&mail.changes);
            mail.changes.applied();
            mail.voice_params
                .record(DWT::cycle_count().wrapping_sub(start));
            self.calibration = mail.calibration;
            mail.fresh = false;
        }
        let start = DWT::cycle_count();
        let samples = self.voices.next_sample();
        mail.voice.record(DWT::cycle_count().wrapping_sub(start));
        mail.played = samples;
        let mut codes = [0; CV_CHANNELS];
        for channel in CvChannel::ALL {
            let index = channel.index();
            codes[index] = self.calibration[index].to_code(samples[index]);
        }
        super::irq::write_slot(self.dma_next + 1, &slot_words(&codes));
    }
}

/// What the loop last handed the interrupt, so that a tick where nothing
/// changed costs a comparison of a revision and of the calibration, outside
/// any critical section: comparing the whole parameters under one cost
/// 1.5 µs a tick. Owned by the loop, the only writer of the mailbox.
#[derive(Debug)]
pub struct Publisher {
    /// The patch last prepared, by its revisions; forgotten when the
    /// mailbox holds something else (the outputs at rest).
    follower: Follower,
    calibration: Option<[CvOutputCalibration; CV_CHANNELS]>,
}

impl Publisher {
    /// Nothing handed yet: the first [`Self::publish`] copies everything.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            follower: Follower::new(),
            calibration: None,
        }
    }

    /// Hands the interrupt what the outputs carry and how to convert it,
    /// from the next period on; copies only when something changed. New
    /// parameters are prepared here, outside the critical section, so the
    /// interrupt never waits for their divisions (journal/D-040).
    pub fn publish(&mut self, patch: &Patch, calibration: &[CvOutputCalibration; CV_CHANNELS]) {
        let changes = self.follower.follow(patch, board::AUDIO_RATE_HZ);
        let new_calibration = self.calibration.as_ref() != Some(calibration);
        if changes.is_none() && !new_calibration {
            return;
        }
        hand_over(changes.as_ref(), calibration);
        self.calibration = Some(*calibration);
    }

    /// Puts every output at 0 V, waits until the DAC has it, then pauses the
    /// DMA: before a flash operation, during which the firmware's
    /// `flash_store` masks the interrupts around each boot ROM call
    /// (journal/D-033), and the bursts would pile up in the FIFO.
    /// [`resume_outputs`] restarts it; the next [`Self::publish`] brings the
    /// parameters back.
    ///
    /// The wait counts the interrupt's periods, bounded by
    /// [`WAIT_BUDGET_MICROS`] on the cycle counter: an interrupt that stopped
    /// (a DMA error, which the boot survives) would otherwise hang the loop,
    /// USB included. The DMA is paused either way, so that no flash
    /// operation runs with it live. [`Outcome::TimedOut`] says that 0 V was
    /// not seen to reach the DAC, which may hold the last level sent; the
    /// ring is then filled with 0 V, so that whatever [`resume_outputs`]
    /// plays before the interrupt writes again is at rest, not the last
    /// slots replayed. Nothing to wait for while the path is not running:
    /// [`Outcome::Counted`].
    #[must_use]
    pub fn rest_outputs(&mut self, calibration: &[CvOutputCalibration; CV_CHANNELS]) -> Outcome {
        hand_over(Some(&Changes::SILENCE), calibration);
        self.follower.forget();
        self.calibration = Some(*calibration);
        let running = critical_section::with(|cs| STATE.borrow_ref(cs).is_some());
        if !running {
            return Outcome::Counted;
        }
        // Taken in one period, written two slots ahead, sent two later: five
        // periods leave one to spare.
        let outcome = wait_periods(5);
        critical_section::with(|cs| {
            if let Some(state) = STATE.borrow_ref_mut(cs).as_mut() {
                state.audio.dma.disable();
                if outcome == Outcome::TimedOut {
                    // Filled even if the channel does not go idle in
                    // time: each word is written whole (`irq::write_slot`).
                    let _ = settle_dma(&state.audio.dma);
                    fill_ring(calibration);
                }
            }
        });
        outcome
    }
}

impl Default for Publisher {
    fn default() -> Self {
        Self::new()
    }
}

/// Puts `changes`, when there are some, and `calibration` in the mailbox
/// for the interrupt to take at its next period; changes it has not taken
/// yet are merged, the newer setup of a slot replacing the older.
fn hand_over(changes: Option<&Changes>, calibration: &[CvOutputCalibration; CV_CHANNELS]) {
    critical_section::with(|cs| {
        let mail = &mut MAILBOX.borrow_ref_mut(cs).dac;
        if let Some(changes) = changes {
            mail.changes.merge(changes);
        }
        mail.calibration = *calibration;
        mail.fresh = true;
    });
}

/// The levels of the last sample the interrupt computed: what the outputs
/// carry, for the engine to report instead of rendering them a second time
/// (journal/D-040).
#[must_use]
pub fn played() -> [MilliVolts; CV_CHANNELS] {
    critical_section::with(|cs| MAILBOX.borrow_ref(cs).dac.played)
}

/// Restarts the DMA paused by [`Publisher::rest_outputs`], where it stopped
/// in the ring, then has the interrupt learn the period's phase again.
///
/// The restarted DMA may answer a trigger latched while it was off, out of
/// the period's phase. The interrupt's phase reference only ever moves
/// earlier ([`super::Timing`]), so one such run would leave it early for
/// good: every period would then look too far gone for a piece of the
/// screen, and the screen would freeze while the sound plays on (seen on the
/// module after `SAVE`). A few periods on, the runs follow the trigger
/// again, and the reference is learnt anew from them.
pub fn resume_outputs() {
    let running = critical_section::with(|cs| {
        let mut state = STATE.borrow_ref_mut(cs);
        let Some(state) = state.as_mut() else {
            return false;
        };
        super::irq::resume_dma(&state.audio.dma);
        true
    });
    if !running {
        return;
    }
    // Three periods, or the budget if the interrupt does not run: the phase
    // is forgotten all the same, and learnt again whenever it runs.
    let _ = wait_periods(3);
    critical_section::with(|cs| {
        if let Some(state) = STATE.borrow_ref_mut(cs).as_mut() {
            state.timing.forget();
        }
    });
}

/// How long [`settle_dma`] waits for a minor loop to finish, at most: one
/// copies a slot, eight words, in well under a microsecond.
const SETTLE_MICROS: u32 = 5;

/// Once `dma`'s requests are stopped (`disable` writes `CERQ` alone), waits
/// for a minor loop already running, or started before the store reached
/// the controller, to finish: the barrier completes the store, then the
/// channel's `ACTIVE` flag is read until clear, at most [`SETTLE_MICROS`].
/// [`Outcome::Counted`] when the channel was seen idle.
fn settle_dma(dma: &Channel) -> Outcome {
    cortex_m::asm::dsb();
    let now = || Reading {
        counter: u32::from(!dma.is_active()),
        clock: DWT::cycle_count(),
    };
    Wait::new(
        Reading {
            counter: 0,
            clock: DWT::cycle_count(),
        },
        Runs(1),
        Ticks(SETTLE_MICROS * super::CYCLES_PER_MICRO),
    )
    .run(now)
}

/// How long the loop waits for the interrupt's periods around a flash
/// operation, at most: about 47 periods, where 3 or 5 are asked for.
pub const WAIT_BUDGET_MICROS: u32 = 1_000;

/// Waits for `count` runs of the period interrupt, at most
/// [`WAIT_BUDGET_MICROS`].
fn wait_periods(count: u32) -> Outcome {
    let now = || Reading {
        counter: periods(),
        clock: DWT::cycle_count(),
    };
    Wait::new(
        now(),
        Runs(count),
        Ticks(WAIT_BUDGET_MICROS * super::CYCLES_PER_MICRO),
    )
    .run(now)
}

/// The engine's outputs on the module, never written: the audio interrupt
/// writes the DAC from [`Publisher::publish`], and the loop never calls
/// [`oc_core::Engine::write_outputs`] (journal/D-040).
#[derive(Debug)]
pub struct MutedOutputs;

impl AnalogOut for MutedOutputs {
    fn write_code(&mut self, _channel: CvChannel, _code: u16) {}

    fn flush(&mut self) {}
}
