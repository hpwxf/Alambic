//! The four CV inputs converted by the hardware, with no wait (journal/D-055).
//!
//! Channel 1 of the PIT pulses its trigger output at a fixed period; XBAR1
//! routes that pulse to `ADC_ETC`'s trigger 0, whose *chain* converts the four
//! CV pads on ADC1 back to back, one segment per input. Each result stays in
//! an `ADC_ETC` register until the next chain overwrites it: the loop reads the
//! four latest codes whenever it likes, a few register reads, at any rate of
//! its own. Nothing runs on the CPU, and no interrupt sits beside the audio
//! path.
//!
//! The chain's length is measured at boot, a chain started by software and
//! timed on the cycle counter, rather than written down: the ADC's
//! asynchronous clock differs from one chip to the next. The PIT's period is
//! that length plus a quarter, so that a trigger never arrives while a chain
//! runs. A boot check then counts the chains the hardware completes; if the
//! PIT, XBAR or `ADC_ETC` do not run them, the inputs fall back to a chain
//! started by software and waited for on every tick, as blocking as before
//! but still correct, and the log says so.
//!
//! The register numbers come from the i.MX RT1060 reference manual: XBAR1
//! input 57 is `PIT_TRIGGER1`, output 103 `ADC_ETC_TRIG00` (the same numbers
//! as Teensyduino's `XBARA1_IN_PIT_TRIGGER1` and `XBARA1_OUT_ADC_ETC_TRIG00`);
//! `ADC_HCn[ADCH] = 16` hands HC `n` to `ADC_ETC`.
//!
//! `unsafe` here only takes register-block instances the BSP does not hand
//! out (CCM, ADC1, `ADC_ETC`, XBAR1), at boot, before any interrupt runs
//! (AGENTS.md: a module of its own, a `SAFETY:` comment on every block).

#![expect(
    unsafe_code,
    reason = "register blocks the BSP does not hand out, taken at boot (journal/D-055)"
)]

use cortex_m::peripheral::DWT;
use teensy4_bsp::board::PERCLK_FREQUENCY;
use teensy4_bsp::hal::pit::{Channel, Pit};
use teensy4_bsp::ral;

use oc_board as board;
use oc_core::platform::CV_CHANNELS;

/// The PIT channel that paces the chain; channel 0 paces the DAC
/// (journal/D-033).
const PIT_CHANNEL: Channel = Channel::Chan1;

/// XBAR1 input carrying channel 1 of the PIT's trigger.
const XBAR_IN_PIT_TRIGGER1: u16 = 57;

/// XBAR1 inputs held low and high, for the boot diagnosis.
const XBAR_IN_LOGIC_LOW: u16 = 0;
const XBAR_IN_LOGIC_HIGH: u16 = 1;

/// `ADC_HCn[ADCH]` value that hands the control register to `ADC_ETC`.
const ADCH_FROM_ETC: u32 = 16;

/// The longest a chain may take before the ADC is deemed not to answer, in
/// microseconds: far past four slow conversions.
const CHAIN_TIMEOUT_MICROS: u32 = 5_000;

/// How long the boot check counts the chains the hardware completes.
const CHECK_MICROS: u32 = 10_000;

/// Segments of the chain: one per CV input.
const CHAIN_SEGMENTS: u32 = 4;
const _: () = assert!(CHAIN_SEGMENTS as usize == CV_CHANNELS);

/// Reads between two readings of the PIT for the codes' age: every access
/// to the PIT waits on its 1 MHz clock, about 4 us on the module; the
/// chain's phase slides against the tick, so one in sixteen still sees
/// every age.
const AGE_EVERY: u32 = 16;

/// Chains timed at boot; the longest sets the period.
const MEASURED_CHAINS: u32 = 4;

/// Microseconds since `start`, a reading of the cycle counter.
fn micros_since(start: u32) -> u32 {
    DWT::cycle_count().wrapping_sub(start) / (board::CORE_CLOCK_HZ / 1_000_000)
}

/// How the four codes are obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// The PIT starts every chain; reading waits for nothing.
    Hardware,
    /// The hardware did not run the chain: each read starts one and waits
    /// for it.
    Software,
    /// The ADC never finished a chain: the codes stay at 0.
    Failed,
}

impl Mode {
    /// One word for the log, without the formatting machinery of `Debug`.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Hardware => "hardware",
            Self::Software => "software",
            Self::Failed => "failed",
        }
    }
}

/// What the boot found, for the log.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChainReport {
    /// The longest of the chains timed, in microseconds.
    pub(crate) chain_micros: u32,
    /// The PIT's period, in microseconds.
    pub(crate) period_micros: u32,
    /// Chains the hardware completed during the boot check.
    pub(crate) chains_seen: u32,
    /// Chains it should have completed in that time.
    pub(crate) chains_expected: u32,
    /// How the inputs are read from now on.
    pub(crate) mode: Mode,
    /// What the boot found in each link, when the hardware ran no chain.
    pub(crate) diagnosis: Option<Diagnosis>,
}

/// The state of each link of the chain, read back when the hardware ran
/// none, for the log: which of the PIT, XBAR1 and `ADC_ETC` is at fault.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Diagnosis {
    /// Whether PIT channel 1 timed out at least once.
    pub(crate) pit_elapsed: bool,
    /// Whether a rising edge made by XBAR1 itself (its input switched from
    /// low to high) started a chain: if so, the PIT's link is at fault.
    pub(crate) xbar_edge_runs_chain: bool,
    /// `XBARA1_SEL51` (output 103 in its high byte).
    pub(crate) xbar_sel51: u16,
    /// `ADC_ETC_CTRL`.
    pub(crate) etc_ctrl: u32,
    /// `ADC_ETC_TRIG0_CTRL`.
    pub(crate) etc_trig0_ctrl: u32,
    /// `ADC_ETC_DONE2_ERR_IRQ`.
    pub(crate) etc_done2_err: u32,
    /// `ADC1_CFG`.
    pub(crate) adc_cfg: u32,
    /// `ADC1_HC0`.
    pub(crate) adc_hc0: u32,
    /// `CCM_CCGR2`.
    pub(crate) ccgr2: u32,
}

impl ChainReport {
    /// The oldest a code read by the loop can be, in microseconds, counted
    /// from the start of its own conversion: a period plus one conversion,
    /// for a code read just before its segment of the running chain ends,
    /// `ADC_ETC` updating each result at the end of its own segment
    /// ([`code_age_micros`]). What the trigger delay must exceed for an
    /// edge to be paired with a CV converted after it (journal/D-055).
    pub(crate) fn max_age_micros(&self) -> u32 {
        let conversion = self.chain_micros / CHAIN_SEGMENTS;
        match self.mode {
            Mode::Hardware => self.period_micros + conversion,
            Mode::Software | Mode::Failed => self.chain_micros,
        }
    }
}

/// `ADC_ETC`'s chain over the four CV inputs.
pub(crate) struct AdcChain {
    etc: ral::adc_etc::ADC_ETC,
    /// The PIT, only to read channel 1's counter: when the running chain
    /// started (journal/D-055).
    pit: ral::pit::PIT,
    mode: Mode,
    /// The chain's length and period, as measured at boot, in microseconds.
    chain_micros: u32,
    period_micros: u32,
    /// Cycle count at the last read that found a chain completed.
    last_done: u32,
    /// Reads since the PIT was last read for the age.
    reads: u32,
    /// PIT channel 1's reload value, as set: kept rather than read back,
    /// for every access to the PIT waits on its 1 MHz clock (a few
    /// microseconds each, seen in the `sample` stage).
    load_counts: u32,
}

impl AdcChain {
    /// Hands ADC1 to `ADC_ETC`, sets the chain over `channels` (`CV1..CV4`),
    /// times it and lets PIT channel 1 run it; `pit` must still be stopped
    /// on that channel. ADC1 keeps the resolution, averaging and speed it
    /// was given.
    pub(crate) fn start(channels: [u32; CV_CHANNELS], pit: &mut Pit) -> (Self, ChainReport) {
        // SAFETY: at boot, before any interrupt is enabled; the BSP does not
        // hand these blocks out, and nothing else in the firmware touches
        // XBAR1 or ADC_ETC. CCM is shared with the BSP's drivers, which only
        // touch it while they are built, before this; ADC1's driver was
        // used for its set-up and is not used again (`CvInputs` drops it).
        // The PIT's block is only read, channel 1's counters, which
        // oc-realtime (channel 0) never touches.
        let (ccm, adc, etc, xbar, pit_registers) = unsafe {
            (
                ral::ccm::CCM::instance(),
                ral::adc::ADC1::instance(),
                ral::adc_etc::ADC_ETC::instance(),
                ral::xbara1::XBARA1::instance(),
                ral::pit::PIT::instance(),
            )
        };
        // XBAR1's clock; the BSP gates off what it does not hand out.
        ral::modify_reg!(ral::ccm, ccm, CCGR2, CG11: 0b11);

        // Hardware triggers, HC0 to HC3 driven by ADC_ETC. ADTRG first: a
        // write to HC0 in software mode would start a conversion.
        ral::modify_reg!(ral::adc, adc, CFG, ADTRG: 1);
        ral::write_reg!(ral::adc, adc, HC0, ADCH: ADCH_FROM_ETC);
        for hc in adc.HC.iter().take(CV_CHANNELS - 1) {
            hc.write(ADCH_FROM_ETC);
        }

        // Out of reset, trigger 0 enabled, a chain of four, back to back,
        // DONE0 at the end of the last segment; started by software until
        // it is timed.
        // Out of reset first: a write in the same access as the release of
        // SOFTRST is not taken, and TRIG_ENABLE, which the PIT's trigger
        // through XBAR needs (a software start does not), stayed clear on
        // the module.
        ral::write_reg!(ral::adc_etc, etc, CTRL, TSC_BYPASS: 1);
        ral::write_reg!(ral::adc_etc, etc, CTRL, TSC_BYPASS: 1, TRIG_ENABLE: 1);
        ral::write_reg!(ral::adc_etc, etc, TRIG0_COUNTER, 0);
        ral::write_reg!(ral::adc_etc, etc, TRIG0_CHAIN_1_0,
            CSEL0: channels[0], HWTS0: 0b0001, B2B0: 1,
            CSEL1: channels[1], HWTS1: 0b0010, B2B1: 1);
        ral::write_reg!(ral::adc_etc, etc, TRIG0_CHAIN_3_2,
            CSEL2: channels[2], HWTS2: 0b0100, B2B2: 1,
            CSEL3: channels[3], HWTS3: 0b1000, B2B3: 1, IE3: 1);
        ral::write_reg!(ral::adc_etc, etc, TRIG0_CTRL,
            TRIG_CHAIN: CHAIN_SEGMENTS - 1, TRIG_MODE: 1);

        let mut chain = Self {
            etc,
            pit: pit_registers,
            mode: Mode::Software,
            chain_micros: 0,
            period_micros: 0,
            last_done: DWT::cycle_count(),
            load_counts: 0,
            reads: 0,
        };
        let mut chain_micros = 0;
        for _ in 0..MEASURED_CHAINS {
            let Some(micros) = chain.run_once() else {
                chain.mode = Mode::Failed;
                let report = ChainReport {
                    chain_micros: CHAIN_TIMEOUT_MICROS,
                    period_micros: 0,
                    chains_seen: 0,
                    chains_expected: 0,
                    mode: Mode::Failed,
                    diagnosis: None,
                };
                return (chain, report);
            };
            chain_micros = chain_micros.max(micros);
        }
        let period_micros = chain_micros + chain_micros / 4 + 1;
        chain.chain_micros = chain_micros;
        chain.period_micros = period_micros;

        // PIT channel 1 → XBAR1 → ADC_ETC trigger 0.
        ral::modify_reg!(ral::xbara1, xbar, SEL51, SEL103: XBAR_IN_PIT_TRIGGER1);
        ral::modify_reg!(ral::adc_etc, chain.etc, TRIG0_CTRL, TRIG_MODE: 0);
        pit.disable(PIT_CHANNEL);
        let load_counts = period_micros * (PERCLK_FREQUENCY / 1_000_000);
        chain.load_counts = load_counts;
        pit.set_load_timer_value(PIT_CHANNEL, load_counts);
        pit.clear_elapsed(PIT_CHANNEL);
        pit.enable(PIT_CHANNEL);

        let chains_seen = chain.count_chains(CHECK_MICROS);
        let chains_expected = CHECK_MICROS / period_micros;
        let mut diagnosis = None;
        if chains_seen >= chains_expected / 2 && chains_seen > 0 {
            chain.mode = Mode::Hardware;
        } else {
            let pit_elapsed = pit.is_elapsed(PIT_CHANNEL);
            pit.disable(PIT_CHANNEL);
            // A rising edge made by XBAR1 alone: low, then high.
            ral::modify_reg!(ral::xbara1, xbar, SEL51, SEL103: XBAR_IN_LOGIC_LOW);
            chain.clear_done();
            ral::modify_reg!(ral::xbara1, xbar, SEL51, SEL103: XBAR_IN_LOGIC_HIGH);
            let start = DWT::cycle_count();
            while !chain.done() && micros_since(start) < CHAIN_TIMEOUT_MICROS {}
            let xbar_edge_runs_chain = chain.done();
            ral::modify_reg!(ral::xbara1, xbar, SEL51, SEL103: XBAR_IN_LOGIC_LOW);
            diagnosis = Some(Diagnosis {
                pit_elapsed,
                xbar_edge_runs_chain,
                xbar_sel51: ral::read_reg!(ral::xbara1, xbar, SEL51),
                etc_ctrl: ral::read_reg!(ral::adc_etc, chain.etc, CTRL),
                etc_trig0_ctrl: ral::read_reg!(ral::adc_etc, chain.etc, TRIG0_CTRL),
                etc_done2_err: ral::read_reg!(ral::adc_etc, chain.etc, DONE2_ERR_IRQ),
                adc_cfg: ral::read_reg!(ral::adc, adc, CFG),
                adc_hc0: ral::read_reg!(ral::adc, adc, HC0),
                ccgr2: ral::read_reg!(ral::ccm, ccm, CCGR2),
            });
            // Back to a chain started by software at every read.
            ral::modify_reg!(ral::adc_etc, chain.etc, TRIG0_CTRL, TRIG_MODE: 1);
        }
        let report = ChainReport {
            chain_micros,
            period_micros,
            chains_seen,
            chains_expected,
            mode: chain.mode,
            diagnosis,
        };
        (chain, report)
    }

    /// Whether the last segment of a chain finished since the flag was
    /// cleared.
    fn done(&self) -> bool {
        ral::read_reg!(ral::adc_etc, self.etc, DONE0_1_IRQ, TRIG0_DONE0 == 1)
    }

    /// Clears the end-of-chain flag (written one to clear).
    fn clear_done(&self) {
        ral::write_reg!(ral::adc_etc, self.etc, DONE0_1_IRQ, TRIG0_DONE0: 1);
    }

    /// Starts a chain by software and waits for its end: how long it took,
    /// `None` past [`CHAIN_TIMEOUT_MICROS`].
    fn run_once(&mut self) -> Option<u32> {
        self.clear_done();
        let start = DWT::cycle_count();
        ral::modify_reg!(ral::adc_etc, self.etc, TRIG0_CTRL, SW_TRIG: 1);
        loop {
            let elapsed = micros_since(start);
            if self.done() {
                return Some(elapsed);
            }
            if elapsed > CHAIN_TIMEOUT_MICROS {
                return None;
            }
        }
    }

    /// Counts the chains the hardware ends in `micros`.
    fn count_chains(&self, micros: u32) -> u32 {
        self.clear_done();
        let start = DWT::cycle_count();
        let mut seen = 0;
        while micros_since(start) < micros {
            if self.done() {
                self.clear_done();
                seen += 1;
            }
        }
        seen
    }

    /// The four latest codes, `CV1..CV4`, and in [`Mode::Hardware`], on
    /// one read in [`AGE_EVERY`] or when no chain completed since the last
    /// read, how old they are, in microseconds; in [`Mode::Software`] a
    /// chain is run first.
    pub(crate) fn read(&mut self, codes: &mut [u16; CV_CHANNELS]) -> Option<u32> {
        let age = match self.mode {
            Mode::Hardware => self.age_micros(),
            Mode::Software => {
                if self.run_once().is_none() {
                    self.mode = Mode::Failed;
                }
                None
            }
            Mode::Failed => return None,
        };
        let low = ral::read_reg!(ral::adc_etc, self.etc, TRIG0_RESULT_1_0);
        let high = ral::read_reg!(ral::adc_etc, self.etc, TRIG0_RESULT_3_2);
        *codes = [low, low >> 16, high, high >> 16].map(code);
        age
    }

    /// How old the codes are now: since the start of the last chain that
    /// completed, read on PIT channel 1's counter, which reloads as each
    /// chain starts; one read in [`AGE_EVERY`]. A chain still running
    /// leaves the previous one's codes a period older. If no chain
    /// completed since the last read (one should, the period being shorter
    /// than a tick), the age is the time since a read last saw one, on
    /// every read: a stalled chain shows.
    fn age_micros(&mut self) -> Option<u32> {
        let now = DWT::cycle_count();
        if !self.done() {
            return Some(micros_since(self.last_done));
        }
        self.clear_done();
        self.last_done = now;
        self.reads += 1;
        if self.reads < AGE_EVERY {
            return None;
        }
        self.reads = 0;
        // LDVAL holds the reload value less one; CVAL counts down from it.
        let counts = self
            .load_counts
            .saturating_sub(1)
            .saturating_sub(self.pit.TIMER[1].CVAL.read());
        let since_start = counts / (PERCLK_FREQUENCY / 1_000_000);
        Some(oldest_code_micros(
            since_start,
            self.chain_micros,
            self.period_micros,
        ))
    }
}

/// How old code `segment` of the chain is, `since_start` microseconds after
/// the running chain started, counted from the start of its own
/// conversion: `ADC_ETC` updates each result as its segment ends, so a code
/// whose segment is done comes from this chain, one still converting from
/// the previous chain, a period earlier. Segments take `chain` / 4 each.
fn code_age_micros(segment: u32, since_start: u32, chain: u32, period: u32) -> u32 {
    let conversion = chain / CHAIN_SEGMENTS;
    let started = segment * conversion;
    if since_start >= started + conversion {
        since_start - started
    } else {
        since_start + period - started
    }
}

/// The oldest of the four codes, `since_start` microseconds after the
/// running chain started (see [`code_age_micros`]).
fn oldest_code_micros(since_start: u32, chain: u32, period: u32) -> u32 {
    (0..CHAIN_SEGMENTS)
        .map(|segment| code_age_micros(segment, since_start, chain, period))
        .max()
        .unwrap_or(since_start)
}

/// The 12-bit code in the low half of `word`.
fn code(word: u32) -> u16 {
    u16::try_from(word & 0x0fff).unwrap_or(0)
}
