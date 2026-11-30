//! The gate/expander (ADR 0005): turns the signal down when it falls under the threshold.
//!
//! A downward expander with a range: below the threshold, every dB the level falls takes
//! `ratio` dB off the output, down to the range. A high ratio makes it a gate. The level comes
//! from a peak envelope (instant attack, [`DETECTOR_RELEASE_MS`] release), linked across the
//! channels so the stereo image holds still. The gain then opens with the attack time, holds,
//! and closes with the release time.

use crate::dynamics::{envelope::coefficient, gain_to_db};

/// How fast the level detector falls, so it doesn't drop between the cycles of a low note.
pub const DETECTOR_RELEASE_MS: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateSettings {
    pub threshold_db: f32,
    /// 1 passes everything; 20 or so is a gate.
    pub ratio: f32,
    /// How far down the expander turns the signal at most, in dB (zero or negative).
    pub range_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
}

impl Default for GateSettings {
    fn default() -> Self {
        Self { threshold_db: -50.0, ratio: 4.0, range_db: -40.0, attack_ms: 1.0, hold_ms: 50.0, release_ms: 150.0 }
    }
}

/// The expander's static curve: the gain in dB for a level in dB.
pub fn expander_gain_db(level_db: f32, threshold_db: f32, ratio: f32, range_db: f32) -> f32 {
    if level_db >= threshold_db {
        0.0
    } else {
        ((level_db - threshold_db) * (ratio.max(1.0) - 1.0)).max(range_db.min(0.0))
    }
}

#[derive(Debug, Clone)]
pub struct Gate {
    sample_rate: f32,
    settings: GateSettings,
    attack: f32,
    release: f32,
    detector_release: f32,
    hold_samples: usize,
    /// The peak envelope, linear.
    envelope: f32,
    hold: usize,
    /// The gain now, in dB.
    gain_db: f32,
}

impl Gate {
    pub fn new(sample_rate: f32) -> Self {
        let mut gate = Self {
            sample_rate,
            settings: GateSettings::default(),
            attack: 0.0,
            release: 0.0,
            detector_release: coefficient(DETECTOR_RELEASE_MS, sample_rate),
            hold_samples: 0,
            envelope: 0.0,
            hold: 0,
            gain_db: 0.0,
        };
        gate.update_times();
        gate
    }

    fn update_times(&mut self) {
        self.attack = coefficient(self.settings.attack_ms, self.sample_rate);
        self.release = coefficient(self.settings.release_ms, self.sample_rate);
        self.hold_samples = (self.settings.hold_ms.max(0.0) * 0.001 * self.sample_rate) as usize;
    }

    pub fn set(&mut self, settings: &GateSettings) {
        let times_changed = settings.attack_ms != self.settings.attack_ms
            || settings.release_ms != self.settings.release_ms
            || settings.hold_ms != self.settings.hold_ms;
        self.settings = *settings;
        if times_changed {
            self.update_times();
        }
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
        self.hold = 0;
        self.gain_db = 0.0;
    }

    /// Works out the gain for one frame of samples (all channels) and applies it. Returns the
    /// gain applied, in dB.
    pub fn process(&mut self, frame: &mut [f32]) -> f32 {
        let peak = frame.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        self.envelope = if peak > self.envelope { peak } else { peak + self.detector_release * (self.envelope - peak) };
        let level = gain_to_db(self.envelope);
        let s = &self.settings;
        let target = expander_gain_db(level, s.threshold_db, s.ratio, s.range_db);
        if level >= s.threshold_db {
            self.hold = self.hold_samples;
        }
        if target >= self.gain_db {
            self.gain_db = target + self.attack * (self.gain_db - target);
        } else if self.hold > 0 {
            self.hold -= 1;
        } else {
            self.gain_db = target + self.release * (self.gain_db - target);
        }
        let gain = 10f32.powf(self.gain_db / 20.0);
        for x in frame.iter_mut() {
            *x *= gain;
        }
        self.gain_db
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;

    fn amp(db: f32) -> f32 {
        10f32.powf(db / 20.0)
    }

    /// Runs a 200 Hz sine at each (level, ms) segment and returns the gain at the end of each.
    fn run(gate: &mut Gate, segments: &[(f32, f32)]) -> Vec<f32> {
        let mut n = 0;
        let mut out = vec![];
        for &(db, ms) in segments {
            let mut gain = 0.0;
            for _ in 0..(ms * 0.001 * RATE) as usize {
                let mut frame = [amp(db) * (TAU * 200.0 * n as f32 / RATE).sin()];
                gain = gate.process(&mut frame);
                n += 1;
            }
            out.push(gain);
        }
        out
    }

    #[test]
    fn the_curve_follows_its_formula() {
        assert_eq!(expander_gain_db(-30.0, -40.0, 4.0, -40.0), 0.0);
        assert_eq!(expander_gain_db(-45.0, -40.0, 4.0, -40.0), -15.0);
        assert_eq!(expander_gain_db(-80.0, -40.0, 4.0, -40.0), -40.0, "stops at the range");
        assert_eq!(expander_gain_db(-80.0, -40.0, 1.0, -40.0), 0.0, "1:1 is off");
    }

    #[test]
    fn opens_above_the_threshold_and_closes_by_the_range_below_it() {
        let mut gate = Gate::new(RATE);
        gate.set(&GateSettings { threshold_db: -40.0, ratio: 20.0, range_db: -30.0, ..GateSettings::default() });
        let gains = run(&mut gate, &[(-20.0, 200.0), (-60.0, 1_500.0), (-20.0, 50.0)]);
        assert!(gains[0].abs() < 0.01, "open: {}", gains[0]);
        assert!((gains[1] + 30.0).abs() < 0.1, "closed: {}", gains[1]);
        assert!(gains[2].abs() < 0.1, "reopened: {}", gains[2]);
    }

    #[test]
    fn hold_keeps_it_open_after_the_signal_drops() {
        let mut gate = Gate::new(RATE);
        gate.set(&GateSettings { threshold_db: -40.0, ratio: 20.0, hold_ms: 200.0, release_ms: 5.0, ..GateSettings::default() });
        let gains = run(&mut gate, &[(-20.0, 100.0), (-80.0, 150.0), (-80.0, 150.0)]);
        assert!(gains[1].abs() < 0.01, "still held: {}", gains[1]);
        assert!(gains[2] < -30.0, "closed after the hold: {}", gains[2]);
    }

    #[test]
    fn low_notes_do_not_chatter() {
        // A 40 Hz note above the threshold: the gain must stay put between the cycles.
        let mut gate = Gate::new(RATE);
        gate.set(&GateSettings { threshold_db: -30.0, ratio: 20.0, hold_ms: 0.0, release_ms: 5.0, ..GateSettings::default() });
        let mut lowest: f32 = 0.0;
        for n in 0..48_000 {
            let mut frame = [amp(-12.0) * (TAU * 40.0 * n as f32 / RATE).sin()];
            let gain = gate.process(&mut frame);
            if n > 4_800 {
                lowest = lowest.min(gain);
            }
        }
        assert!(lowest > -1.0, "{lowest}");
    }
}
