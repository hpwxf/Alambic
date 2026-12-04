//! The four CV inputs, read through ADC1.
//!
//! All four Ornament & Crime CV pads (Teensy pins 19, 18, 20 and 17) are wired
//! to `GPIO_AD_B1_*` pads, which `imxrt-iomuxc` exposes on both ADC1 and ADC2.
//! Using a single bank keeps the four readings in a predictable order at the
//! cost of serialising them. The conversions run in the hardware, chained by
//! `ADC_ETC` (`adc_chain.rs`, journal/D-055): the `sample` stage of the USB
//! profile (journal/D-029) no longer waits for them.
//!
//! The channel numbers are resolved from the pad *types*, never hand-written,
//! which removes the classic "the inputs are shuffled" failure mode.

use teensy4_bsp::hal::adc::{Adc, AnalogInput, AveragingCount, ConversionSpeed, ResolutionBits};
use teensy4_bsp::hal::pit::Pit;

use oc_core::platform::{AnalogIn, CV_CHANNELS, CvChannel};

use crate::adc_chain::{AdcChain, ChainReport};

/// The four CV inputs.
pub(crate) struct CvInputs {
    chain: AdcChain,
    raw: [u16; CV_CHANNELS],
}

impl CvInputs {
    /// Sets ADC1 up for the four analog inputs, in `CV1..CV4` order, and
    /// hands it to the hardware chain that converts them continuously
    /// (journal/D-055), paced by channel 1 of `pit`.
    ///
    /// The bank is configured for 12-bit conversions with four hardware
    /// averages: the extra averaging costs a little time but visibly steadies
    /// the reading, and the module's own noise floor is well above one code.
    pub(crate) fn new(
        mut adc: Adc,
        inputs: [AnalogInput; CV_CHANNELS],
        pit: &mut Pit,
    ) -> (Self, ChainReport) {
        adc.set_resolution(ResolutionBits::Res12);
        adc.set_averaging(AveragingCount::Avg4);
        adc.set_conversion_speed(ConversionSpeed::Medium);
        // The driver set ADC1 up and calibrated it; the chain owns it now,
        // and the driver is not used again.
        let _ = adc;
        let (chain, report) = AdcChain::start(inputs.map(|input| input.channel()), pit);
        (
            Self {
                chain,
                raw: [0; CV_CHANNELS],
            },
            report,
        )
    }

    /// Takes the four latest conversions, so the tick sees one coherent
    /// snapshot: register reads, no wait (journal/D-055). How old they
    /// are, in microseconds, when the hardware converts them.
    pub(crate) fn sample(&mut self) -> Option<u32> {
        self.chain.read(&mut self.raw)
    }
}

impl AnalogIn for CvInputs {
    /// The raw 12-bit code from the last [`Self::sample`]; the engine
    /// calibrates it (journal/D-027).
    fn read_code(&mut self, channel: CvChannel) -> u16 {
        self.raw[channel.index()]
    }
}

impl core::fmt::Debug for CvInputs {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CvInputs")
            .field("raw", &self.raw)
            .finish_non_exhaustive()
    }
}
