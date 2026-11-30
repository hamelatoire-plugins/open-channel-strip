//! The drive (ADR 0007): a gentle tanh soft clipper.
//!
//! `tanh(g·x) / g` has a slope of one at zero for any drive `g`, so quiet parts keep their
//! level and only the peaks round off: more drive means more harmonics, not more volume. It is
//! symmetric, so it adds odd harmonics and no DC.

/// The drive's output for one sample, at a linear drive gain (at least 1).
pub fn saturate(x: f32, drive_gain: f32) -> f32 {
    (drive_gain * x).tanh() / drive_gain
}

/// Drive with a dry/wet mix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriveSettings {
    pub drive_db: f32,
    pub mix: f32,
}

impl Default for DriveSettings {
    fn default() -> Self {
        Self { drive_db: 6.0, mix: 1.0 }
    }
}

impl DriveSettings {
    /// The linear drive gain.
    pub fn gain(&self) -> f32 {
        10f32.powf(self.drive_db.max(0.0) / 20.0)
    }

    pub fn process(&self, x: f32) -> f32 {
        self.process_with_gain(x, self.gain())
    }

    /// [`Self::process`] with the gain worked out once for a whole frame.
    pub fn process_with_gain(&self, x: f32, gain: f32) -> f32 {
        x + (saturate(x, gain) - x) * self.mix
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn quiet_signals_keep_their_level() {
        for drive_db in [0.0, 12.0, 24.0] {
            let s = DriveSettings { drive_db, mix: 1.0 };
            let x = 0.001;
            assert!((s.process(x) / x - 1.0).abs() < 1e-3, "{drive_db}");
        }
    }

    #[test]
    fn loud_peaks_round_off_and_never_pass_the_ceiling() {
        let s = DriveSettings { drive_db: 12.0, mix: 1.0 };
        let ceiling = 1.0 / 10f32.powf(12.0 / 20.0);
        for x in [0.5, 1.0, 4.0] {
            let y = s.process(x);
            assert!(y < x && y <= ceiling + 1e-6, "{x}: {y}");
        }
        assert_eq!(s.process(-1.0), -s.process(1.0), "symmetric");
    }

    #[test]
    fn more_drive_adds_more_third_harmonic() {
        // The third harmonic against the fundamental of a 1 kHz sine, by correlation over whole
        // cycles.
        let third = |drive_db: f32| {
            let s = DriveSettings { drive_db, mix: 1.0 };
            let harmonic = |k: f32| {
                let (mut re, mut im) = (0.0f32, 0.0f32);
                for n in 0..4_800 {
                    let t = n as f32 / 48_000.0;
                    let y = s.process(0.5 * (TAU * 1_000.0 * t).sin());
                    re += y * (TAU * 1_000.0 * k * t).cos();
                    im += y * (TAU * 1_000.0 * k * t).sin();
                }
                (re * re + im * im).sqrt()
            };
            harmonic(3.0) / harmonic(1.0)
        };
        assert!(third(0.0) > 0.001, "{}", third(0.0));
        assert!(third(12.0) > third(3.0) * 2.0, "{} {}", third(12.0), third(3.0));
    }

    #[test]
    fn a_dry_mix_passes_the_input() {
        let s = DriveSettings { drive_db: 24.0, mix: 0.0 };
        assert_eq!(s.process(0.9), 0.9);
    }
}
