//! The sections wired together in console order (ADR 0003):
//!
//! input trim → phase → high-pass and low-pass → gate → EQ ⇄ compressor → colour → output gain
//! → width and balance.
//!
//! The EQ and the compressor can swap places. The colour (ADR 0009) shapes the EQ's curves, the
//! compressor's knee and detector, and the colour stage. Every section from the filters to the
//! colour stage has
//! its own switch, and turning one on or off crossfades over [`FADE_MS`] so it doesn't click.

use crate::dynamics::detector::{Detection, LevelDetector};
use crate::dynamics::envelope::Ballistics;
use crate::dynamics::gain_computer::GainComputer;
use crate::dynamics::{db_to_gain, FLOOR_DB};
use crate::filter::{Filter, FilterSettings, Shape};
use crate::gate::{Gate, GateSettings};
use crate::colour::{Character, ColourStage};
use crate::stereo;

pub const MAX_CHANNELS: usize = 2;
/// How long a section's switch takes to fade it in or out.
pub const FADE_MS: f32 = 10.0;
/// The EQ's bands, in order: low shelf, low mid, high mid, high shelf.
pub const BANDS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    EqThenCompressor,
    CompressorThenEq,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    pub freq: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressorSettings {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_db: f32,
    pub auto_makeup: bool,
    /// How much of the compression to hear, 0 to 1 (ADR 0023): below 1 the uncompressed level is
    /// mixed back in, in parallel.
    pub blend: f32,
    /// A two-stage release: a fast stage for short peaks, and a slow one at the release time.
    pub two_stage: bool,
    /// Detects the RMS level whatever the colour's detector is.
    pub rms: bool,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        Self { threshold_db: -18.0, ratio: 4.0, attack_ms: 10.0, release_ms: 200.0, makeup_db: 0.0, auto_makeup: false, blend: 1.0, two_stage: false, rms: false }
    }
}

impl CompressorSettings {
    /// The static curve, with the colour's knee.
    pub fn curve(&self, character: Character) -> GainComputer {
        GainComputer { threshold_db: self.threshold_db, ratio: self.ratio, knee_db: character.profile().knee_db }
    }

    /// The makeup gain applied, in dB: the knob's, or with auto makeup half the gain reduction
    /// the curve applies at 0 dBFS (the same rule as Open Compressor's).
    pub fn makeup(&self, character: Character) -> f32 {
        if self.auto_makeup {
            -0.5 * self.curve(character).gain_reduction(0.0)
        } else {
            self.makeup_db
        }
    }
}

/// Everything the strip is set to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub trim_db: f32,
    pub invert: bool,

    pub filters_on: bool,
    pub high_pass_on: bool,
    pub high_pass_hz: f32,
    pub low_pass_on: bool,
    pub low_pass_hz: f32,

    pub gate_on: bool,
    pub gate: GateSettings,

    pub eq_on: bool,
    pub bands: [Band; BANDS],

    pub compressor_on: bool,
    pub compressor: CompressorSettings,

    pub order: Order,

    /// The console character (ADR 0009).
    pub character: Character,
    pub colour_on: bool,
    /// How much of the colour stage, 0 to 1. Zero passes the audio untouched.
    pub colour_amount: f32,

    pub output_db: f32,
    /// -1 (left) to 1 (right).
    pub pan: f32,
    /// 0 (mono) to 2.
    pub width: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            trim_db: 0.0,
            invert: false,
            filters_on: false,
            high_pass_on: true,
            high_pass_hz: 80.0,
            low_pass_on: true,
            low_pass_hz: 16_000.0,
            gate_on: false,
            gate: GateSettings::default(),
            eq_on: true,
            bands: [
                Band { freq: 100.0, gain_db: 0.0, q: 0.707 },
                Band { freq: 400.0, gain_db: 0.0, q: 1.0 },
                Band { freq: 2_500.0, gain_db: 0.0, q: 1.0 },
                Band { freq: 8_000.0, gain_db: 0.0, q: 0.707 },
            ],
            compressor_on: true,
            compressor: CompressorSettings::default(),
            order: Order::EqThenCompressor,
            character: Character::Clean,
            colour_on: true,
            colour_amount: 0.0,
            output_db: 0.0,
            pan: 0.0,
            width: 1.0,
        }
    }
}

impl Settings {
    /// Whether the colour stage runs: it is on, with some amount.
    pub fn colour_active(&self) -> bool {
        self.colour_on && self.colour_amount > 0.0
    }

    /// The high-pass filter's settings.
    pub fn high_pass(&self) -> FilterSettings {
        FilterSettings::new(Shape::HighPass, self.high_pass_hz, 0.0, 0.707)
    }

    pub fn low_pass(&self) -> FilterSettings {
        FilterSettings::new(Shape::LowPass, self.low_pass_hz, 0.0, 0.707)
    }

    /// The EQ bands' filter settings, from the low shelf up.
    pub fn band(&self, index: usize) -> FilterSettings {
        let shape = match index {
            0 => Shape::LowShelf,
            n if n == BANDS - 1 => Shape::HighShelf,
            _ => Shape::Bell,
        };
        let b = self.bands[index];
        let profile = self.character.profile();
        let q = if shape == Shape::Bell { profile.bell_q(b.q, b.gain_db) } else { profile.shelf_q };
        FilterSettings::new(shape, b.freq, b.gain_db, q)
    }
}

/// A section's on/off switch, faded so it doesn't click.
#[derive(Debug, Clone)]
struct Fade {
    amount: f32,
    step: f32,
}

impl Fade {
    fn new(sample_rate: f32, on: bool) -> Self {
        Self { amount: if on { 1.0 } else { 0.0 }, step: 1.0 / (FADE_MS * 0.001 * sample_rate) }
    }

    /// Whether the section is fully off, so it isn't running and what it holds is old.
    fn is_off(&self) -> bool {
        self.amount <= 0.0
    }

    /// Moves toward on or off and returns how much of the section to hear.
    fn next(&mut self, on: bool) -> f32 {
        self.amount = if on { (self.amount + self.step).min(1.0) } else { (self.amount - self.step).max(0.0) };
        self.amount
    }
}

/// Runs `section` on the frame with the fade's share of it: nothing at all when off, so a
/// bypassed section passes the audio bit for bit.
fn faded<R: Default>(frame: &mut [f32], amount: f32, section: impl FnOnce(&mut [f32]) -> R) -> R {
    if amount <= 0.0 {
        return R::default();
    }
    if amount >= 1.0 {
        return section(frame);
    }
    let mut dry = [0.0; MAX_CHANNELS];
    dry[..frame.len()].copy_from_slice(frame);
    let result = section(frame);
    for (x, d) in frame.iter_mut().zip(dry) {
        *x = d + (*x - d) * amount;
    }
    result
}

/// The two-stage release's fast stage (ADR 0023).
const FAST_RELEASE_MS: f32 = 50.0;
/// How long the slow stage takes to build up behind the fast one.
const SLOW_BUILD_MS: f32 = 400.0;

/// The compressor section: the family's feed-forward compressor, fully stereo-linked.
#[derive(Debug, Clone)]
struct Compressor {
    detectors: [LevelDetector; MAX_CHANNELS],
    ballistics: Ballistics,
    /// The two-stage release's stages, the slow one following the fast one. They always run, so
    /// switching to them doesn't start from no reduction.
    fast: Ballistics,
    slow: Ballistics,
    times: (f32, f32),
}

impl Compressor {
    fn new(sample_rate: f32) -> Self {
        Self {
            detectors: [LevelDetector::new(sample_rate), LevelDetector::new(sample_rate)],
            ballistics: Ballistics::new(sample_rate),
            fast: Ballistics::new(sample_rate),
            slow: Ballistics::new(sample_rate),
            times: (f32::NAN, f32::NAN),
        }
    }

    fn reset(&mut self) {
        self.detectors.iter_mut().for_each(LevelDetector::reset);
        self.ballistics.reset();
        self.fast.reset();
        self.slow.reset();
    }

    /// Compresses one frame and returns the gain reduction heard, in dB.
    fn process(&mut self, frame: &mut [f32], settings: &CompressorSettings, character: Character) -> f32 {
        if self.times != (settings.attack_ms, settings.release_ms) {
            self.times = (settings.attack_ms, settings.release_ms);
            self.ballistics.set_times(settings.attack_ms, settings.release_ms, false);
            self.fast.set_times(settings.attack_ms, FAST_RELEASE_MS, false);
            self.slow.set_times(SLOW_BUILD_MS, settings.release_ms, false);
        }
        let detection = if settings.rms { Detection::Rms } else { character.profile().detection };
        let mut level = FLOOR_DB;
        for (detector, &x) in self.detectors.iter_mut().zip(frame.iter()) {
            detector.set_mode(detection);
            level = level.max(detector.process(x));
        }
        let target = settings.curve(character).gain_reduction(level);
        let single = self.ballistics.process(target);
        let fast = self.fast.process(target);
        let two = fast.min(self.slow.process(fast));
        let reduction = if settings.two_stage { two } else { single };
        let makeup = settings.makeup(character);
        if settings.blend >= 1.0 {
            let gain = db_to_gain(reduction + makeup);
            frame.iter_mut().for_each(|x| *x *= gain);
            return reduction;
        }
        let blend = settings.blend.max(0.0);
        let mix = 1.0 - blend + blend * db_to_gain(reduction);
        let gain = mix * db_to_gain(makeup);
        frame.iter_mut().for_each(|x| *x *= gain);
        crate::dynamics::gain_to_db(mix)
    }
}

/// What one frame did, for the meters.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Frame {
    /// The gate's gain, in dB (zero or negative). Zero while the gate is off.
    pub gate_db: f32,
    /// The compressor's gain reduction, in dB (zero or negative). Zero while it is off.
    pub compressor_db: f32,
}

pub struct Strip {
    sample_rate: f32,
    settings: Settings,
    high_pass: Filter,
    low_pass: Filter,
    bands: [Filter; BANDS],
    gate: Gate,
    compressor: Compressor,
    colour: ColourStage,
    fades: [Fade; 5],
}

/// The fades' indices.
const FILTERS: usize = 0;
const GATE: usize = 1;
const EQ: usize = 2;
const COMPRESSOR: usize = 3;
const COLOUR: usize = 4;

impl Strip {
    pub fn new(sample_rate: f32, settings: &Settings) -> Self {
        let ons = [settings.filters_on, settings.gate_on, settings.eq_on, settings.compressor_on, settings.colour_active()];
        let mut strip = Self {
            sample_rate,
            settings: *settings,
            high_pass: Filter::default(),
            low_pass: Filter::default(),
            bands: Default::default(),
            gate: Gate::new(sample_rate),
            compressor: Compressor::new(sample_rate),
            colour: ColourStage::new(sample_rate),
            fades: ons.map(|on| Fade::new(sample_rate, on)),
        };
        strip.set(settings);
        strip
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    /// Changes the settings. Filters only redesign themselves when theirs change.
    pub fn set(&mut self, settings: &Settings) {
        self.settings = *settings;
        let sr = self.sample_rate;
        self.high_pass.set(&settings.high_pass(), sr);
        self.low_pass.set(&settings.low_pass(), sr);
        for (i, band) in self.bands.iter_mut().enumerate() {
            band.set(&settings.band(i), sr);
        }
        self.gate.set(&settings.gate);
        self.colour.set(settings.character, settings.colour_amount);
    }

    pub fn reset(&mut self) {
        self.high_pass.reset();
        self.low_pass.reset();
        self.bands.iter_mut().for_each(Filter::reset);
        self.gate.reset();
        self.compressor.reset();
        self.colour.reset();
    }

    fn reset_section(&mut self, section: usize) {
        match section {
            FILTERS => {
                self.high_pass.reset();
                self.low_pass.reset();
            }
            GATE => self.gate.reset(),
            EQ => self.bands.iter_mut().for_each(Filter::reset),
            COMPRESSOR => self.compressor.reset(),
            _ => self.colour.reset(),
        }
    }

    /// Processes one frame (one sample of each channel, one or two channels) in place.
    pub fn process(&mut self, frame: &mut [f32]) -> Frame {
        let channels = frame.len().min(MAX_CHANNELS);
        let frame = &mut frame[..channels];
        let s = self.settings;
        let mut result = Frame::default();

        // A section coming back from fully off starts from silence: it didn't run while it was
        // off, so its filters and envelopes still hold the sound from when it was switched off.
        let ons = [s.filters_on, s.gate_on, s.eq_on, s.compressor_on, s.colour_active()];
        for (i, on) in ons.into_iter().enumerate() {
            if on && self.fades[i].is_off() {
                self.reset_section(i);
            }
        }

        let trim = db_to_gain(s.trim_db) * if s.invert { -1.0 } else { 1.0 };
        frame.iter_mut().for_each(|x| *x *= trim);

        let amount = self.fades[FILTERS].next(s.filters_on);
        let (hp, lp) = (&mut self.high_pass, &mut self.low_pass);
        faded(frame, amount, |frame| {
            for (c, x) in frame.iter_mut().enumerate() {
                if s.high_pass_on {
                    *x = hp.process(c, *x);
                }
                if s.low_pass_on {
                    *x = lp.process(c, *x);
                }
            }
        });

        let amount = self.fades[GATE].next(s.gate_on);
        let gate = &mut self.gate;
        result.gate_db = faded(frame, amount, |frame| gate.process(frame)) * amount;

        let eq_amount = self.fades[EQ].next(s.eq_on);
        let comp_amount = self.fades[COMPRESSOR].next(s.compressor_on);
        for step in match s.order {
            Order::EqThenCompressor => [EQ, COMPRESSOR],
            Order::CompressorThenEq => [COMPRESSOR, EQ],
        } {
            if step == EQ {
                let bands = &mut self.bands;
                faded(frame, eq_amount, |frame| {
                    for (c, x) in frame.iter_mut().enumerate() {
                        for band in bands.iter_mut() {
                            *x = band.process(c, *x);
                        }
                    }
                });
            } else {
                let compressor = &mut self.compressor;
                result.compressor_db =
                    faded(frame, comp_amount, |frame| compressor.process(frame, &s.compressor, s.character)) * comp_amount;
            }
        }

        let amount = self.fades[COLOUR].next(s.colour_active());
        let colour = &mut self.colour;
        faded(frame, amount, |frame| {
            for (c, x) in frame.iter_mut().enumerate() {
                *x = colour.process(c, *x);
            }
        });

        let output = db_to_gain(s.output_db);
        if let [left, right] = frame {
            let (l, r) = stereo::width(*left, *right, s.width);
            let (gl, gr) = stereo::balance_gains(s.pan);
            *left = l * gl * output;
            *right = r * gr * output;
        } else {
            frame.iter_mut().for_each(|x| *x *= output);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::gain_to_db;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    fn all_off() -> Settings {
        Settings { filters_on: false, gate_on: false, eq_on: false, compressor_on: false, colour_on: false, ..Settings::default() }
    }

    fn sine(hz: f32, amp: f32, n: usize) -> f32 {
        amp * (TAU * hz * n as f32 / RATE).sin()
    }

    /// Runs a stereo sine through the strip and returns the output's peak in dB per channel.
    fn peak_db(settings: &Settings, hz: f32, amp: f32) -> [f32; 2] {
        let mut strip = Strip::new(RATE, settings);
        let mut peak = [0.0f32; 2];
        for n in 0..48_000 {
            let mut frame = [sine(hz, amp, n); 2];
            strip.process(&mut frame);
            if n > 36_000 {
                peak[0] = peak[0].max(frame[0].abs());
                peak[1] = peak[1].max(frame[1].abs());
            }
        }
        peak.map(gain_to_db)
    }

    #[test]
    fn with_every_section_off_it_passes_audio_bit_for_bit() {
        let mut strip = Strip::new(RATE, &all_off());
        for n in 0..10_000 {
            let input = [sine(440.0, 0.7, n), sine(97.0, 0.3, n)];
            let mut frame = input;
            strip.process(&mut frame);
            assert_eq!(frame, input);
        }
    }

    #[test]
    fn trim_and_phase_and_output_gain() {
        let s = Settings { trim_db: -6.0, output_db: 2.0, ..all_off() };
        let [l, r] = peak_db(&s, 1_000.0, 0.5);
        assert!((l - (-6.02 - 6.0 + 2.0)).abs() < 0.05 && (r - l).abs() < 1e-4, "{l} {r}");
        let mut strip = Strip::new(RATE, &Settings { invert: true, ..all_off() });
        let mut frame = [0.25, -0.5];
        strip.process(&mut frame);
        assert_eq!(frame, [-0.25, 0.5]);
    }

    #[test]
    fn filters_section_cuts_lows_and_highs() {
        let s = Settings { filters_on: true, high_pass_on: true, high_pass_hz: 200.0, low_pass_on: true, low_pass_hz: 2_000.0, ..all_off() };
        assert!(peak_db(&s, 50.0, 1.0)[0] < -20.0);
        assert!(peak_db(&s, 8_000.0, 1.0)[0] < -20.0);
        assert!(peak_db(&s, 630.0, 1.0)[0].abs() < 0.5);
    }

    #[test]
    fn eq_section_boosts_its_bands() {
        let mut s = Settings { eq_on: true, ..all_off() };
        s.bands[1] = Band { freq: 500.0, gain_db: 6.0, q: 1.0 };
        s.bands[3] = Band { freq: 6_000.0, gain_db: -4.0, q: 0.707 };
        assert!((peak_db(&s, 500.0, 0.25)[0] - (-12.04 + 6.0)).abs() < 0.2);
        assert!((peak_db(&s, 18_000.0, 0.25)[0] - (-12.04 - 4.0)).abs() < 0.3);
    }

    #[test]
    fn gate_section_turns_quiet_signals_down() {
        let s = Settings {
            gate_on: true,
            gate: GateSettings { threshold_db: -30.0, ratio: 20.0, range_db: -40.0, ..GateSettings::default() },
            ..all_off()
        };
        assert!(peak_db(&s, 300.0, 0.003)[0] < -85.0, "below the threshold: closed by the range");
        assert!((peak_db(&s, 300.0, 0.3)[0] - gain_to_db(0.3)).abs() < 0.05, "above: open");
    }

    #[test]
    fn compressor_section_follows_its_curve_and_auto_makeup() {
        let comp = CompressorSettings { threshold_db: -20.0, ratio: 4.0, attack_ms: 1.0, release_ms: 50.0, ..Default::default() };
        let s = Settings { compressor_on: true, compressor: comp, ..all_off() };
        // A 0 dBFS square-ish level: a sine peaking at 0 dB is 20 dB over, so 15 dB down.
        let out = peak_db(&s, 1_000.0, 1.0)[0];
        assert!((out - (-15.0)).abs() < 0.5, "{out}");
        let auto = Settings { compressor: CompressorSettings { auto_makeup: true, ..comp }, ..s };
        assert!((auto.compressor.makeup(Character::Clean) - 7.5).abs() < 1e-4);
        let out = peak_db(&auto, 1_000.0, 1.0)[0];
        assert!((out - (-7.5)).abs() < 0.5, "{out}");
    }

    #[test]
    fn blend_mixes_the_uncompressed_level_back_in() {
        let comp = CompressorSettings { threshold_db: -20.0, ratio: 4.0, attack_ms: 1.0, release_ms: 500.0, ..Default::default() };
        let at = |blend| {
            let s = Settings { compressor_on: true, compressor: CompressorSettings { blend, ..comp }, ..all_off() };
            peak_db(&s, 1_000.0, 1.0)[0]
        };
        assert!(at(0.0).abs() < 1e-3, "0 % is uncompressed: {}", at(0.0));
        let half = gain_to_db(0.5 + 0.5 * db_to_gain(at(1.0)));
        assert!((at(0.5) - half).abs() < 0.2, "{} vs {half}", at(0.5));
    }

    /// How long the reduction takes to fall back under 1 dB after a burst, in ms.
    fn recovery_ms(two_stage: bool, burst_ms: f32) -> f32 {
        let settings = CompressorSettings { attack_ms: 1.0, release_ms: 600.0, two_stage, ..Default::default() };
        let mut compressor = Compressor::new(RATE);
        for n in 0..(burst_ms * 0.001 * RATE) as usize {
            compressor.process(&mut [sine(1_000.0, 1.0, n)], &settings, Character::Clean);
        }
        let mut n = 0;
        while compressor.process(&mut [0.0], &settings, Character::Clean) < -1.0 {
            n += 1;
        }
        n as f32 / RATE * 1_000.0
    }

    #[test]
    fn two_stage_release_is_program_dependent() {
        let (short, long) = (recovery_ms(true, 30.0), recovery_ms(true, 2_000.0));
        assert!(long > 2.5 * short, "{short} {long}");
        let (short_single, long_single) = (recovery_ms(false, 30.0), recovery_ms(false, 2_000.0));
        assert!(long_single < 1.3 * short_single, "{short_single} {long_single}");
    }

    #[test]
    fn rms_overrides_a_peak_colour() {
        // A sine's RMS is 3 dB under its peak, so RMS detection squeezes a 4:1 sine 2.25 dB less.
        let comp = CompressorSettings { threshold_db: -20.0, ratio: 4.0, attack_ms: 1.0, release_ms: 500.0, ..Default::default() };
        let s = Settings { compressor_on: true, compressor: comp, ..all_off() };
        let rms = Settings { compressor: CompressorSettings { rms: true, ..comp }, ..s };
        let difference = peak_db(&rms, 1_000.0, 1.0)[0] - peak_db(&s, 1_000.0, 1.0)[0];
        assert!((difference - 2.25).abs() < 0.5, "{difference}");
    }

    #[test]
    fn swapping_the_order_changes_what_the_compressor_hears() {
        // A 12 dB bell into a compressor gets compressed; after it, it doesn't.
        let mut s = Settings { eq_on: true, compressor_on: true, ..all_off() };
        s.bands[2] = Band { freq: 1_000.0, gain_db: 12.0, q: 1.0 };
        s.compressor = CompressorSettings { threshold_db: -20.0, ratio: 10.0, attack_ms: 1.0, release_ms: 50.0, ..Default::default() };
        let eq_first = peak_db(&s, 1_000.0, 0.1)[0];
        let comp_first = peak_db(&Settings { order: Order::CompressorThenEq, ..s }, 1_000.0, 0.1)[0];
        // EQ first: -20 + 12 = -8 dB in, 12 dB over, 1.2 dB through: about -18.8 dB.
        // Compressor first: -20 dB in, at the threshold (the knee takes a little), then +12.
        assert!((eq_first - (-18.8)).abs() < 0.5, "{eq_first}");
        assert!(comp_first > -9.0 && comp_first < -7.5, "{comp_first}");
    }

    #[test]
    fn clean_colour_at_zero_amount_is_bit_for_bit_transparent() {
        let s = Settings { colour_on: true, colour_amount: 0.0, character: Character::Clean, ..all_off() };
        let mut strip = Strip::new(RATE, &s);
        for n in 0..10_000 {
            let input = [sine(440.0, 0.9, n), sine(97.0, 0.3, n)];
            let mut frame = input;
            strip.process(&mut frame);
            assert_eq!(frame, input);
        }
    }

    #[test]
    fn colour_stage_rounds_peaks_but_keeps_quiet_levels() {
        for character in Character::ALL {
            let s = Settings { colour_on: true, colour_amount: 0.8, character, ..all_off() };
            // Quiet: within the tilt's few dB. Loud: rounded well under full scale.
            assert!((peak_db(&s, 1_000.0, 0.001)[0] - gain_to_db(0.001)).abs() < 1.0, "{character:?}");
            assert!(peak_db(&s, 1_000.0, 1.0)[0] < -3.0, "{character:?}");
        }
    }

    #[test]
    fn the_colour_shapes_the_eq_and_the_compressor() {
        let mut s = Settings::default();
        s.bands[1] = Band { freq: 1_000.0, gain_db: 12.0, q: 1.0 };
        let q = |character| Settings { character, ..s }.band(1).q;
        assert_eq!(q(Character::Clean), 1.0);
        assert!(q(Character::British) < 1.0, "broader bells");
        assert!(q(Character::American) > 1.5, "proportional Q narrows a big boost");
        let knee = |character| s.compressor.curve(character).knee_db;
        assert!(knee(Character::American) < knee(Character::Clean));
        assert!(knee(Character::Tube) > knee(Character::Clean));
    }

    #[test]
    fn output_width_and_balance() {
        let mut strip = Strip::new(RATE, &Settings { width: 0.0, ..all_off() });
        let mut frame = [1.0, 0.0];
        strip.process(&mut frame);
        assert_eq!(frame, [0.5, 0.5]);
        let mut strip = Strip::new(RATE, &Settings { pan: 1.0, ..all_off() });
        let mut frame = [1.0, 1.0];
        strip.process(&mut frame);
        assert!(frame[0].abs() < 1e-6 && frame[1] == 1.0);
        let mut strip = Strip::new(RATE, &Settings { pan: 1.0, width: 0.0, ..all_off() });
        let mut mono = [0.5];
        strip.process(&mut mono);
        assert_eq!(mono, [0.5], "a mono strip ignores width and balance");
    }

    #[test]
    fn switching_a_section_fades_instead_of_clicking() {
        let mut s = Settings { eq_on: false, ..all_off() };
        s.bands[2] = Band { freq: 1_000.0, gain_db: 15.0, q: 1.0 };
        let mut strip = Strip::new(RATE, &s);
        let mut last = 0.0f32;
        let mut largest_step = 0.0f32;
        for n in 0..20_000 {
            if n == 10_000 {
                strip.set(&Settings { eq_on: true, ..s });
            }
            let mut frame = [sine(1_000.0, 0.1, n)];
            strip.process(&mut frame);
            largest_step = largest_step.max((frame[0] - last).abs());
            last = frame[0];
        }
        // A 1 kHz sine at 0.56 (0.1 boosted 15 dB) moves at most 0.073 per sample.
        assert!(largest_step < 0.08, "{largest_step}");
    }

    #[test]
    fn a_section_switched_back_on_starts_from_silence() {
        // Ring the low shelf and squeeze the compressor, switch both off through silence, then
        // back on: silence in must give silence out, not what they held.
        let mut on = Settings { filters_on: true, eq_on: true, compressor_on: true, ..all_off() };
        on.high_pass_hz = 30.0;
        on.bands[0] = Band { freq: 40.0, gain_db: 15.0, q: 0.707 };
        let off = Settings { filters_on: false, eq_on: false, compressor_on: false, ..on };
        let mut strip = Strip::new(RATE, &on);
        for n in 0..4_800 {
            strip.process(&mut [sine(40.0, 0.9, n)]);
        }
        strip.set(&off);
        for _ in 0..2_000 {
            strip.process(&mut [0.0]);
        }
        strip.set(&on);
        for _ in 0..2_000 {
            let mut frame = [0.0];
            let result = strip.process(&mut frame);
            assert_eq!(frame, [0.0]);
            assert_eq!(result.compressor_db, 0.0);
        }
    }

    #[test]
    fn processing_never_allocates() {
        let mut strip = Strip::new(96_000.0, &Settings::default());
        nice_assert_no_alloc::assert_no_alloc(|| {
            for n in 0..20_000 {
                let mut s = Settings {
                    filters_on: n % 2 == 0,
                    gate_on: n % 3 == 0,
                    colour_amount: if n % 5 == 0 { 0.0 } else { 0.5 },
                    character: Character::ALL[n % 6],
                    order: if n % 7 == 0 { Order::CompressorThenEq } else { Order::EqThenCompressor },
                    ..Settings::default()
                };
                s.bands[1].freq = 200.0 + (n % 300) as f32;
                s.compressor.attack_ms = 1.0 + (n % 10) as f32;
                s.compressor.two_stage = n % 11 < 5;
                s.compressor.rms = n % 13 < 6;
                s.compressor.blend = (n % 4) as f32 / 3.0;
                strip.set(&s);
                let mut frame = [sine(440.0, 0.8, n), -sine(440.0, 0.8, n)];
                strip.process(&mut frame);
            }
        });
    }
}
