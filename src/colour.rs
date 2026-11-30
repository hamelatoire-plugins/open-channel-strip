//! The strip's colour: the tonal character of an analog console (ADR 0009), and the colour stage
//! that saturates and tilts the sound (ADR 0007).
//!
//! One [`Character`] sets how every coloured part of the strip behaves, through its
//! [`Profile`]:
//!
//! - the colour stage's **harmonics**: how hard it can drive, and how much even harmonics it
//!   adds to the odd ones;
//! - the colour stage's **tilt**: a low bump and a high shelf, both scaled by the amount;
//! - the **EQ's curves**: how wide the bells are, whether their Q narrows as they boost
//!   (proportional Q), and how the shelves are shaped;
//! - the **compressor's** knee and detector.
//!
//! The colour stage is a waveshaper `(tanh(g·x) + e·tanh²(g·x)) / g`: the slope is one around
//! zero, so quiet parts keep their level, `g` sets how hard the peaks round off and `e` adds
//! even harmonics. It is antialiased with first-order antiderivative antialiasing (ADAA), so it
//! needs no oversampling and adds no latency.

use crate::dynamics::detector::Detection;
use crate::filter::{Filter, FilterSettings, Shape};
use nice_plug::prelude::Enum;

/// The console characters.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Character {
    /// Transparent: the digital strip as it is.
    #[id = "clean"]
    #[name = "Clean"]
    Clean,
    /// A classic British console: transformer saturation with even and odd harmonics, a low-end
    /// bump, a soft top, broad overlapping EQ bells and a soft, RMS-sensing compressor.
    #[id = "british"]
    #[name = "British"]
    British,
    /// A classic American console: punchy, mostly odd harmonics, proportional-Q EQ and a
    /// hard-knee, peak-sensing compressor.
    #[id = "american"]
    #[name = "American"]
    American,
    /// A modern large-format console: tight and clean, a brighter top and a fast VCA compressor.
    #[id = "modern"]
    #[name = "Modern"]
    Modern,
    /// Valves: warm, mostly even harmonics, gentle EQ and soft transients.
    #[id = "tube"]
    #[name = "Tube"]
    Tube,
    /// Tape: soft saturation, a head bump in the lows, a gentle high roll-off and slow, soft
    /// compression.
    #[id = "tape"]
    #[name = "Tape"]
    Tape,
}

impl Character {
    pub const ALL: [Character; 6] =
        [Character::Clean, Character::British, Character::American, Character::Modern, Character::Tube, Character::Tape];

    pub fn name(self) -> &'static str {
        match self {
            Character::Clean => "Clean",
            Character::British => "British",
            Character::American => "American",
            Character::Modern => "Modern",
            Character::Tube => "Tube",
            Character::Tape => "Tape",
        }
    }

    /// One line on what it sounds like, for the editor.
    pub fn description(self) -> &'static str {
        match self {
            Character::Clean => "Transparent. The colour stage only rounds off peaks as you raise the amount",
            Character::British => "Transformer warmth with even and odd harmonics, a low-end bump, a soft top, broad EQ bells and a soft RMS compressor",
            Character::American => "Punchy, mostly odd harmonics, proportional-Q EQ that narrows as it boosts, and a hard-knee peak compressor",
            Character::Modern => "Tight and clean, a brighter top, and a fast hard-ish VCA compressor",
            Character::Tube => "Warm, mostly even harmonics, gentle wide EQ and a very soft compressor that smooths transients",
            Character::Tape => "Soft saturation, a head bump in the lows, a gentle high roll-off and soft RMS compression",
        }
    }

    pub fn profile(self) -> Profile {
        let tilt = |bump_hz, bump_q, bump_db, shelf_hz, shelf_db| Tilt { bump_hz, bump_q, bump_db, shelf_hz, shelf_db };
        let flat = tilt(100.0, 0.7, 0.0, 10_000.0, 0.0);
        match self {
            Character::Clean => Profile {
                max_drive: 8.0,
                even: 0.0,
                tilt: flat,
                bell_q_scale: 1.0,
                proportional_q: false,
                shelf_q: 0.707,
                knee_db: 6.0,
                detection: Detection::Peak,
            },
            Character::British => Profile {
                max_drive: 8.0,
                even: 0.3,
                tilt: tilt(90.0, 0.7, 1.5, 14_000.0, -2.0),
                bell_q_scale: 0.75,
                proportional_q: false,
                shelf_q: 1.0,
                knee_db: 10.0,
                detection: Detection::Rms,
            },
            Character::American => Profile {
                max_drive: 12.0,
                even: 0.04,
                tilt: tilt(100.0, 0.8, 0.5, 6_000.0, 0.5),
                bell_q_scale: 1.0,
                proportional_q: true,
                shelf_q: 0.707,
                knee_db: 2.0,
                detection: Detection::Peak,
            },
            Character::Modern => Profile {
                max_drive: 4.0,
                even: 0.08,
                tilt: tilt(100.0, 0.7, 0.0, 10_000.0, 1.5),
                bell_q_scale: 1.1,
                proportional_q: false,
                shelf_q: 0.8,
                knee_db: 4.0,
                detection: Detection::Peak,
            },
            Character::Tube => Profile {
                max_drive: 6.0,
                even: 0.6,
                tilt: tilt(150.0, 0.6, 1.0, 12_000.0, -1.5),
                bell_q_scale: 0.7,
                proportional_q: false,
                shelf_q: 0.6,
                knee_db: 12.0,
                detection: Detection::Rms,
            },
            Character::Tape => Profile {
                max_drive: 6.0,
                even: 0.1,
                tilt: tilt(70.0, 1.2, 2.0, 9_000.0, -3.0),
                bell_q_scale: 0.85,
                proportional_q: false,
                shelf_q: 0.707,
                knee_db: 9.0,
                detection: Detection::Rms,
            },
        }
    }
}

/// The colour stage's tilt at full amount: a bell for the low bump and a high shelf.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    pub bump_hz: f32,
    pub bump_q: f32,
    pub bump_db: f32,
    pub shelf_hz: f32,
    pub shelf_db: f32,
}

/// How a character shapes each coloured part of the strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    /// The colour stage's drive `g` at full amount.
    pub max_drive: f32,
    /// The weight `e` of the even-harmonic term.
    pub even: f32,
    pub tilt: Tilt,
    /// The EQ bells' Q is multiplied by this.
    pub bell_q_scale: f32,
    /// Whether the bells narrow as they boost or cut.
    pub proportional_q: bool,
    /// The EQ shelves' Q: above 0.707 they overshoot a little, like many console shelves.
    pub shelf_q: f32,
    pub knee_db: f32,
    pub detection: Detection,
}

impl Profile {
    /// The Q an EQ bell gets for the Q knob and its gain.
    pub fn bell_q(&self, q: f32, gain_db: f32) -> f32 {
        let q = q * self.bell_q_scale;
        if self.proportional_q {
            // Broad for gentle moves, narrow for big ones: 0.5× the knob at 0 dB, 2× at 15 dB.
            q * (0.5 + 0.1 * gain_db.abs())
        } else {
            q
        }
    }
}

/// `ln(cosh(y))` without overflow.
fn ln_cosh(y: f64) -> f64 {
    let a = y.abs();
    a + (-2.0 * a).exp().ln_1p() - std::f64::consts::LN_2
}

/// The waveshaper and its antiderivative.
#[derive(Debug, Clone, Copy)]
pub struct Shaper {
    /// The drive, at least [`MIN_DRIVE`].
    g: f64,
    e: f64,
}

/// The lowest drive the shaper uses, so its antiderivative stays well conditioned.
const MIN_DRIVE: f64 = 0.01;

impl Shaper {
    pub fn new(drive: f32, even: f32) -> Self {
        Self { g: (drive as f64).max(MIN_DRIVE), e: even as f64 }
    }

    /// The curve itself: `(tanh(g·x) + e·tanh²(g·x)) / g`.
    pub fn curve(&self, x: f64) -> f64 {
        let t = (self.g * x).tanh();
        (t + self.e * t * t) / self.g
    }

    /// Its antiderivative: `ln cosh(g·x) / g² + e·(x − tanh(g·x)/g) / g`.
    fn antiderivative(&self, x: f64) -> f64 {
        let y = self.g * x;
        ln_cosh(y) / (self.g * self.g) + self.e * (x - y.tanh() / self.g) / self.g
    }

    /// The antialiased output for the step from `x0` to `x1`: the curve's mean over the step.
    pub fn antialiased(&self, x0: f64, x1: f64) -> f64 {
        let d = x1 - x0;
        if d.abs() < 1e-5 {
            self.curve(0.5 * (x0 + x1))
        } else {
            (self.antiderivative(x1) - self.antiderivative(x0)) / d
        }
    }
}

/// The colour stage for up to two channels: the antialiased shaper, a DC blocker for the even
/// harmonics' offset, then the character's tilt.
#[derive(Debug, Clone)]
pub struct ColourStage {
    sample_rate: f32,
    character: Character,
    amount: f32,
    shaper: Shaper,
    previous: [f64; 2],
    dc_in: [f64; 2],
    dc_out: [f64; 2],
    dc_pole: f64,
    bump: Filter,
    shelf: Filter,
}

/// The DC blocker's corner.
const DC_HZ: f64 = 8.0;

impl ColourStage {
    pub fn new(sample_rate: f32) -> Self {
        let mut stage = Self {
            sample_rate,
            character: Character::Clean,
            amount: f32::NAN,
            shaper: Shaper::new(0.0, 0.0),
            previous: [0.0; 2],
            dc_in: [0.0; 2],
            dc_out: [0.0; 2],
            dc_pole: 1.0 - std::f64::consts::TAU * DC_HZ / sample_rate as f64,
            bump: Filter::default(),
            shelf: Filter::default(),
        };
        stage.set(Character::Clean, 0.0);
        stage
    }

    /// Sets the character and the amount (0 to 1).
    pub fn set(&mut self, character: Character, amount: f32) {
        if character == self.character && amount == self.amount {
            return;
        }
        self.character = character;
        self.amount = amount.clamp(0.0, 1.0);
        let p = character.profile();
        self.shaper = Shaper::new(p.max_drive * self.amount, p.even);
        let t = p.tilt;
        let sr = self.sample_rate;
        self.bump.set(&FilterSettings::new(Shape::Bell, t.bump_hz, t.bump_db * self.amount, t.bump_q), sr);
        self.shelf.set(&FilterSettings::new(Shape::HighShelf, t.shelf_hz, t.shelf_db * self.amount, 0.707), sr);
    }

    pub fn reset(&mut self) {
        self.previous = [0.0; 2];
        self.dc_in = [0.0; 2];
        self.dc_out = [0.0; 2];
        self.bump.reset();
        self.shelf.reset();
    }

    pub fn process(&mut self, channel: usize, x: f32) -> f32 {
        let x = x as f64;
        let shaped = self.shaper.antialiased(self.previous[channel], x);
        self.previous[channel] = x;
        let y = shaped - self.dc_in[channel] + self.dc_pole * self.dc_out[channel];
        self.dc_in[channel] = shaped;
        self.dc_out[channel] = y;
        let y = self.bump.process(channel, y as f32);
        self.shelf.process(channel, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// The magnitudes of harmonics 1 to 5 of a 1 kHz sine at `amp` through the stage.
    fn harmonics(character: Character, amount: f32, amp: f32) -> [f32; 5] {
        let mut stage = ColourStage::new(RATE);
        stage.set(character, amount);
        let out: Vec<f32> = (0..96_000).map(|n| stage.process(0, amp * (TAU * 1_000.0 * n as f32 / RATE).sin())).collect();
        let tail = &out[48_000..];
        let mut h = [0.0; 5];
        for (k, h) in h.iter_mut().enumerate() {
            let f = 1_000.0 * (k + 1) as f32;
            let (mut re, mut im) = (0.0f64, 0.0f64);
            for (n, &y) in tail.iter().enumerate() {
                let phase = (TAU * f * n as f32 / RATE) as f64;
                re += y as f64 * phase.cos();
                im += y as f64 * phase.sin();
            }
            *h = (2.0 * (re * re + im * im).sqrt() / tail.len() as f64) as f32;
        }
        h
    }

    #[test]
    fn the_antiderivative_is_right() {
        for (g, e) in [(0.5, 0.0), (4.0, 0.3), (12.0, 0.6), (0.01, 0.1)] {
            let s = Shaper::new(g, e);
            for i in -40..40 {
                let x = i as f64 * 0.05;
                let h = 1e-5;
                let slope = (s.antiderivative(x + h) - s.antiderivative(x - h)) / (2.0 * h);
                assert!((slope - s.curve(x)).abs() < 1e-5, "g {g} e {e} at {x}: {slope} vs {}", s.curve(x));
            }
        }
    }

    #[test]
    fn a_little_drive_is_transparent_and_the_slope_is_one() {
        for c in Character::ALL {
            let s = Shaper::new(c.profile().max_drive, c.profile().even);
            let x = 1e-4;
            assert!((s.curve(x) / x - 1.0).abs() < 2e-3, "{c:?}");
        }
        let h = harmonics(Character::Clean, 0.001, 0.5);
        assert!((h[0] - 0.5).abs() < 0.005, "{h:?}");
        assert!(h[1..].iter().all(|&x| x < 1e-4), "{h:?}");
    }

    #[test]
    fn clean_adds_only_odd_harmonics() {
        let h = harmonics(Character::Clean, 0.5, 0.5);
        assert!(h[2] > 0.01, "{h:?}");
        assert!(h[1] < h[2] * 0.01 && h[3] < h[2] * 0.01, "{h:?}");
    }

    #[test]
    fn each_character_has_its_harmonic_profile() {
        let at = |c| harmonics(c, 0.5, 0.5);
        let tube = at(Character::Tube);
        assert!(tube[1] > tube[2] * 1.5, "tube is mostly even: {tube:?}");
        let british = at(Character::British);
        assert!(british[1] > british[2] * 0.3 && british[2] > british[1] * 0.3, "british has both: {british:?}");
        let american = at(Character::American);
        assert!(american[2] > american[1] * 4.0, "american is mostly odd: {american:?}");
        let tape = at(Character::Tape);
        assert!(tape[2] > tape[1], "tape is odd-leaning: {tape:?}");
        let thd = |h: [f32; 5]| (h[1] * h[1] + h[2] * h[2] + h[3] * h[3] + h[4] * h[4]).sqrt() / h[0];
        let modern = at(Character::Modern);
        assert!(thd(modern) < thd(american) / 3.0, "modern is cleaner: {} vs {}", thd(modern), thd(american));
        assert!(thd(modern) > 0.001);
    }

    #[test]
    fn more_amount_means_more_harmonics() {
        for c in Character::ALL {
            let thd = |amount| {
                let h = harmonics(c, amount, 0.5);
                (h[1] + h[2]) / h[0]
            };
            assert!(thd(0.8) > thd(0.3) * 1.5, "{c:?}");
        }
    }

    #[test]
    fn stays_bounded_with_no_nans() {
        for c in Character::ALL {
            for amount in [0.0, 0.01, 0.5, 1.0] {
                let mut stage = ColourStage::new(RATE);
                stage.set(c, amount);
                for n in 0..20_000 {
                    // Silence, tiny values, full scale, way over full scale and jumps between.
                    let x = match n % 7 {
                        0 => 0.0,
                        1 => 1e-9,
                        2 => 1.0,
                        3 => -1.0,
                        4 => 50.0,
                        5 => -50.0,
                        _ => (n as f32 * 0.37).sin(),
                    };
                    let y = stage.process(0, x);
                    assert!(y.is_finite(), "{c:?} {amount}: {y}");
                    assert!(y.abs() < 60.0, "{c:?} {amount}: {y}");
                }
            }
        }
    }

    #[test]
    fn antialiasing_lowers_the_aliases() {
        // A 7 kHz sine driven hard folds harmonics back under Nyquist. Compare the energy away
        // from the real harmonics with and without ADAA.
        let alias_energy = |adaa: bool| {
            let s = Shaper::new(8.0, 0.0);
            let mut prev = 0.0;
            let out: Vec<f64> = (0..48_000)
                .map(|n| {
                    let x = 0.8 * (TAU * 7_000.0 * n as f32 / RATE).sin() as f64;
                    let y = if adaa { s.antialiased(prev, x) } else { s.curve(x) };
                    prev = x;
                    y
                })
                .collect();
            // The odd harmonics above Nyquist fold back onto odd kHz: 35 kHz to 13, 49 to 1,
            // 63 to 15, 77 to 19, 91 to 5, 105 to 9... Only 7 and 21 kHz are real harmonics.
            let bin = |f: f32| {
                let (mut re, mut im) = (0.0, 0.0);
                for (n, &y) in out.iter().enumerate() {
                    let p = (TAU * f * n as f32 / RATE) as f64;
                    re += y * p.cos();
                    im += y * p.sin();
                }
                (re * re + im * im).sqrt()
            };
            let aliases: f64 = [1_000.0, 5_000.0, 9_000.0, 13_000.0, 15_000.0, 19_000.0].iter().map(|&f| bin(f).powi(2)).sum();
            aliases.sqrt() / bin(7_000.0)
        };
        let (naive, adaa) = (alias_energy(false), alias_energy(true));
        assert!(adaa < naive * 0.5, "ADAA {adaa} vs naive {naive}");
    }

    #[test]
    fn proportional_q_narrows_as_it_boosts() {
        let american = Character::American.profile();
        assert!(american.bell_q(1.0, 15.0) > american.bell_q(1.0, 3.0) * 2.0);
        let clean = Character::Clean.profile();
        assert_eq!(clean.bell_q(1.4, 12.0), 1.4);
    }
}
