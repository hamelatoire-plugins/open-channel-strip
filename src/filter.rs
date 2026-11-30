//! The filters and EQ bands: one trapezoidal (TPT) state-variable filter whose outputs are
//! mixed into each shape (ADR 0004).
//!
//! A stage computes a low-pass `v2` and a band-pass `v1` of its input `v0`, and outputs
//! `m0·v0 + m1·v1 + m2·v2`. In the analog prototype, normalised so the cutoff is 1, that is
//!
//! ```text
//!         m0·s² + (m0·k + m1)·s + (m0 + m2)
//! H(s) = ─────────────────────────────────
//!                  s² + k·s + 1
//! ```
//!
//! and the trapezoidal integrators make the digital filter the bilinear transform of it,
//! prewarped so the cutoff lands exactly. Each shape below is one of RBJ's Audio EQ Cookbook
//! filters, so the response is the cookbook's, while the structure stays stable when the knobs
//! move the coefficients every sample (the same design as Open Parametric EQ's).

use std::f64::consts::{FRAC_1_SQRT_2, PI};

/// The highest cutoff, as a fraction of the sample rate, so `tan` stays finite.
const MAX_CUTOFF: f64 = 0.49;

/// The shapes the strip uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// 12 dB per octave, Butterworth.
    HighPass,
    /// 12 dB per octave, Butterworth.
    LowPass,
    LowShelf,
    HighShelf,
    Bell,
}

/// What one filter is set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilterSettings {
    pub shape: Shape,
    /// In Hz.
    pub freq: f32,
    /// In dB. Only bells and shelves use it.
    pub gain_db: f32,
    /// The bells' width and the shelves' shape (0.707 is the cookbook's slope of 1, above it
    /// they overshoot a little). The passes are always Butterworth.
    pub q: f32,
}

impl FilterSettings {
    pub fn new(shape: Shape, freq: f32, gain_db: f32, q: f32) -> Self {
        Self { shape, freq, gain_db, q }
    }
}

/// A stage's coefficients: the cutoff as `g = tan(π·f/fs)`, the damping `k = 1/Q` and the
/// output mix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefs {
    pub g: f32,
    pub k: f32,
    pub m0: f32,
    pub m1: f32,
    pub m2: f32,
}

impl Coefs {
    /// The coefficients for a filter at a sample rate.
    pub fn design(settings: &FilterSettings, sample_rate: f32) -> Self {
        let g = warp(settings.freq, sample_rate);
        let a = 10f64.powf(settings.gain_db as f64 / 40.0);
        let stage = |g: f64, k: f64, m0: f64, m1: f64, m2: f64| Coefs {
            g: g as f32,
            k: k as f32,
            m0: m0 as f32,
            m1: m1 as f32,
            m2: m2 as f32,
        };
        let k_butterworth = 1.0 / FRAC_1_SQRT_2;
        let k_shelf = 1.0 / (settings.q as f64).max(0.3);
        match settings.shape {
            // s² / (s² + s/Q + 1)
            Shape::HighPass => stage(g, k_butterworth, 1.0, -k_butterworth, -1.0),
            // 1 / (s² + s/Q + 1)
            Shape::LowPass => stage(g, k_butterworth, 0.0, 0.0, 1.0),
            // A·(s² + s·√A/Q + A) / (A·s² + s·√A/Q + 1)
            Shape::LowShelf => stage(g / a.sqrt(), k_shelf, 1.0, k_shelf * (a - 1.0), a * a - 1.0),
            // A·(A·s² + s·√A/Q + 1) / (s² + s·√A/Q + A)
            Shape::HighShelf => stage(g * a.sqrt(), k_shelf, a * a, k_shelf * (1.0 - a) * a, 1.0 - a * a),
            // (s² + s·A/Q + 1) / (s² + s/(A·Q) + 1)
            Shape::Bell => {
                let q = (settings.q as f64).max(0.05);
                let k = 1.0 / (q * a);
                stage(g, k, 1.0, k * (a * a - 1.0), 0.0)
            }
        }
    }

    /// The gain at a frequency, in dB, from the analog prototype that the bilinear transform
    /// maps onto the digital filter exactly.
    pub fn magnitude_db(&self, freq: f32, sample_rate: f32) -> f32 {
        let s = warp(freq, sample_rate) / self.g as f64;
        let (k, m0, m1, m2) = (self.k as f64, self.m0 as f64, self.m1 as f64, self.m2 as f64);
        let (num_re, num_im) = (m0 + m2 - m0 * s * s, (m0 * k + m1) * s);
        let (den_re, den_im) = (1.0 - s * s, k * s);
        let power = (num_re * num_re + num_im * num_im) / (den_re * den_re + den_im * den_im);
        (10.0 * power.max(1e-20).log10()) as f32
    }
}

/// The prewarped cutoff for `freq`.
pub fn warp(freq: f32, sample_rate: f32) -> f64 {
    let f = (freq as f64 / sample_rate as f64).clamp(1e-6, MAX_CUTOFF);
    (PI * f).tan()
}

/// One filter for up to two channels. It redesigns itself only when its settings change.
#[derive(Clone, Debug)]
pub struct Filter {
    settings: Option<FilterSettings>,
    coefs: Coefs,
    /// The two integrators' states, per channel.
    ic1: [f32; 2],
    ic2: [f32; 2],
}

impl Default for Filter {
    fn default() -> Self {
        Self {
            settings: None,
            coefs: Coefs { g: 0.1, k: 1.0, m0: 1.0, m1: 0.0, m2: 0.0 },
            ic1: [0.0; 2],
            ic2: [0.0; 2],
        }
    }
}

impl Filter {
    /// Moves the filter and keeps its state, so it can change while playing.
    pub fn set(&mut self, settings: &FilterSettings, sample_rate: f32) {
        if self.settings.as_ref() != Some(settings) {
            self.coefs = Coefs::design(settings, sample_rate);
            self.settings = Some(*settings);
        }
    }

    pub fn coefs(&self) -> &Coefs {
        &self.coefs
    }

    pub fn reset(&mut self) {
        self.ic1 = [0.0; 2];
        self.ic2 = [0.0; 2];
    }

    pub fn process(&mut self, channel: usize, x: f32) -> f32 {
        let Coefs { g, k, m0, m1, m2 } = self.coefs;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let (ic1, ic2) = (&mut self.ic1[channel], &mut self.ic2[channel]);
        let v3 = x - *ic2;
        let v1 = a1 * *ic1 + a2 * v3;
        let v2 = *ic2 + a2 * *ic1 + a3 * v3;
        *ic1 = 2.0 * v1 - *ic1;
        *ic2 = 2.0 * v2 - *ic2;
        m0 * x + m1 * v1 + m2 * v2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dynamics::gain_to_db;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    /// The measured gain of a filter on a sine, in dB, from the RMS of the last half second
    /// (a peak would miss the top of a high sine between samples).
    fn measured(settings: FilterSettings, hz: f32) -> f32 {
        let mut filter = Filter::default();
        filter.set(&settings, RATE);
        let mut sum = 0.0f64;
        for i in 0..96_000 {
            let y = filter.process(0, (TAU * hz * i as f32 / RATE).sin());
            if i >= 72_000 {
                sum += (y as f64).powi(2);
            }
        }
        gain_to_db(((sum / 24_000.0) * 2.0).sqrt() as f32)
    }

    #[test]
    fn passes_are_three_decibels_down_at_the_cutoff_and_twelve_per_octave_beyond() {
        let hp = FilterSettings::new(Shape::HighPass, 100.0, 0.0, 0.707);
        assert!((measured(hp, 100.0) + 3.01).abs() < 0.1);
        assert!((measured(hp, 25.0) + 24.0).abs() < 0.6, "{}", measured(hp, 25.0));
        assert!(measured(hp, 5_000.0).abs() < 0.05);
        let lp = FilterSettings::new(Shape::LowPass, 5_000.0, 0.0, 0.707);
        assert!((measured(lp, 5_000.0) + 3.01).abs() < 0.1);
        assert!(measured(lp, 100.0).abs() < 0.05);
    }

    #[test]
    fn bells_and_shelves_reach_their_gain() {
        let bell = FilterSettings::new(Shape::Bell, 1_000.0, 9.0, 1.0);
        assert!((measured(bell, 1_000.0) - 9.0).abs() < 0.05);
        assert!(measured(bell, 50.0).abs() < 0.1);
        let low = FilterSettings::new(Shape::LowShelf, 200.0, -6.0, 0.707);
        assert!((measured(low, 20.0) + 6.0).abs() < 0.1);
        assert!((measured(low, 200.0) + 3.0).abs() < 0.1, "half the gain at the corner");
        assert!(measured(low, 8_000.0).abs() < 0.05);
        let high = FilterSettings::new(Shape::HighShelf, 4_000.0, 6.0, 0.707);
        assert!((measured(high, 18_000.0) - 6.0).abs() < 0.2);
        assert!(measured(high, 100.0).abs() < 0.05);
    }

    #[test]
    fn the_drawn_response_is_the_measured_one() {
        for settings in [
            FilterSettings::new(Shape::HighPass, 80.0, 0.0, 0.707),
            FilterSettings::new(Shape::Bell, 2_500.0, -7.0, 2.0),
            FilterSettings::new(Shape::HighShelf, 6_000.0, 4.0, 0.707),
        ] {
            let coefs = Coefs::design(&settings, RATE);
            for hz in [40.0, 300.0, 2_000.0, 9_000.0] {
                let (drawn, heard) = (coefs.magnitude_db(hz, RATE), measured(settings, hz));
                assert!((drawn - heard).abs() < 0.1, "{settings:?} at {hz}: {drawn} vs {heard}");
            }
        }
    }

    #[test]
    fn zero_gain_bands_are_flat() {
        for shape in [Shape::Bell, Shape::LowShelf, Shape::HighShelf] {
            let coefs = Coefs::design(&FilterSettings::new(shape, 1_000.0, 0.0, 1.0), RATE);
            for hz in [30.0, 1_000.0, 15_000.0] {
                assert!(coefs.magnitude_db(hz, RATE).abs() < 1e-4);
            }
        }
    }
}
