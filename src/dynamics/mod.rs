//! The compressor's building blocks, shared with the rest of the family (they come from Open
//! Compressor unchanged), each tested on its own:
//!
//! - [`detector`]: how loud the signal is, in decibels, and stereo linking.
//! - [`gain_computer`]: the static curve, from a level to the gain reduction it calls for.
//! - [`envelope`]: the attack and release that smooth the gain reduction over time.
//!
//! The flow is feed-forward and in the log domain: detector (dB) → link → gain computer →
//! envelope → gain applied to the audio.

pub mod detector;
pub mod envelope;
pub mod gain_computer;

/// The quietest level the detector reports, in dB. Silence reads as this rather than -∞.
pub const FLOOR_DB: f32 = -120.0;

/// A level in decibels from a linear amplitude.
pub fn gain_to_db(gain: f32) -> f32 {
    if gain <= 1e-6 {
        FLOOR_DB
    } else {
        (20.0 * gain.log10()).max(FLOOR_DB)
    }
}

/// A linear amplitude from a level in decibels.
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A level in decibels from a power (a squared amplitude).
pub fn power_to_db(power: f32) -> f32 {
    if power <= 1e-12 {
        FLOOR_DB
    } else {
        (10.0 * power.log10()).max(FLOOR_DB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_decibels() {
        assert!((gain_to_db(1.0)).abs() < 1e-6);
        assert!((gain_to_db(0.5) + 6.0206).abs() < 1e-3);
        assert!((db_to_gain(-6.0206) - 0.5).abs() < 1e-4);
        assert!((power_to_db(0.25) - gain_to_db(0.5)).abs() < 1e-4);
        assert_eq!(gain_to_db(0.0), FLOOR_DB);
        assert_eq!(power_to_db(0.0), FLOOR_DB);
    }
}
