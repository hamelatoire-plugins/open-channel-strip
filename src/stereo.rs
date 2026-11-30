//! The output section's stereo controls (ADR 0008): width in mid/side, then balance.

/// Scales the side signal: 0 is mono, 1 leaves the image alone, 2 doubles the side.
pub fn width(left: f32, right: f32, width: f32) -> (f32, f32) {
    // (mid ± side·width) written out, so a width of one gives back the input exactly.
    let (near, far) = ((1.0 + width) * 0.5, (1.0 - width) * 0.5);
    (left * near + right * far, right * near + left * far)
}

/// The left and right gains for a balance from -1 (left) to 1 (right). The centre is unity
/// on both sides, and turning toward one side only turns the other one down, so it never
/// boosts.
pub fn balance_gains(pan: f32) -> (f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    // The far side follows a quarter cosine: 3 dB down half way, silent at the end.
    let far = |p: f32| (p * std::f32::consts::FRAC_PI_2).cos();
    if pan >= 0.0 {
        (far(pan), 1.0)
    } else {
        (1.0, far(-pan))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn width_one_is_unchanged_and_zero_is_mono() {
        assert_eq!(width(0.7, -0.2, 1.0), (0.7, -0.2));
        let (l, r) = width(0.7, -0.2, 0.0);
        assert_eq!(l, r);
        assert!((l - 0.25).abs() < 1e-6);
        let (l, r) = width(1.0, 0.0, 2.0);
        assert!((l - 1.5).abs() < 1e-6 && (r + 0.5).abs() < 1e-6);
    }

    #[test]
    fn balance_is_unity_in_the_centre_and_mutes_the_far_side_at_the_end() {
        assert_eq!(balance_gains(0.0), (1.0, 1.0));
        let (l, r) = balance_gains(1.0);
        assert!(l.abs() < 1e-6 && r == 1.0);
        let (l, r) = balance_gains(-1.0);
        assert!(r.abs() < 1e-6 && l == 1.0);
        let (l, _) = balance_gains(0.5);
        assert!((l - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-6, "-3 dB half way");
    }
}
