//! Host compatibility checks (ADR 0020). Test-only: nothing here is built into the plugin.
//!
//! These drive the plugin's own block loop (`OpenChannelStrip::run`) the way a host does: the
//! parameters are set between blocks, and each block is one call. Offline bounces and real-time
//! playback use different block sizes, and both must give the same output.

use super::*;

const RATE: f32 = 48_000.0;
const BLOCKS: [usize; 9] = [1, 7, 64, 100, 441, 480, 512, 1024, 4096];

/// Sets a parameter the way a host does, with its smoother.
fn set_plain<P: Param>(param: &P, value: P::Plain) {
    // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
    unsafe {
        let ptr = param.as_ptr();
        ptr._internal_set_normalized_value(param.preview_normalized(value));
        ptr._internal_update_smoother(RATE, false);
    }
}

/// Every section on, with settings that keep the filters and envelopes busy.
fn busy(plugin: &OpenChannelStrip) {
    let p = &plugin.params;
    for on in [&p.filters_on, &p.gate_on, &p.eq_on, &p.compressor_on, &p.colour_on] {
        set_plain(on, true);
    }
    set_plain(&p.gate_threshold, -30.0);
    set_plain(&p.low.gain, 6.0);
    set_plain(&p.high_mid.gain, -4.0);
    set_plain(&p.threshold, -24.0);
    set_plain(&p.two_stage, true);
    set_plain(&p.colour, Character::British);
    set_plain(&p.colour_amount, 0.6);
    set_plain(&p.width, 1.5);
}

/// A plugin ready to play, as `activate` leaves it.
fn activated(rate: f32) -> OpenChannelStrip {
    let mut plugin = OpenChannelStrip::default();
    busy(&plugin);
    // The wrapper starts every smoother at its parameter's value before activating.
    for (_, ptr, _) in plugin.params.param_map() {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe { ptr._internal_update_smoother(rate, true) };
    }
    plugin.strip = Some(Strip::new(rate, &plugin.params.target_settings()));
    plugin
}

/// Bursts of 110 Hz with quiet gaps, so the gate and compressor both move.
fn input(frames: usize) -> [Vec<f32>; 2] {
    use std::f32::consts::TAU;
    [0.9f32, 0.6].map(|amp| {
        (0..frames)
            .map(|n| {
                let t = n as f32 / RATE;
                let env = if (t * 4.0).fract() < 0.5 { 1.0 } else { 0.01 };
                amp * env * (TAU * 110.0 * t).sin()
            })
            .collect()
    })
}

/// Runs `input` in blocks of `block` frames. At `change_at` the block is cut, as a host does for
/// an automation point, and several controls move.
fn run_as_host(channels: usize, block: usize, change_at: usize, input: &[Vec<f32>; 2]) -> Vec<Vec<f32>> {
    let mut plugin = activated(RATE);
    let mut out: Vec<Vec<f32>> = input[..channels].to_vec();
    let frames = out[0].len();
    let mut start = 0;
    while start < frames {
        if start == change_at {
            let p = &plugin.params;
            set_plain(&p.low_mid.gain, 9.0);
            set_plain(&p.threshold, -36.0);
            set_plain(&p.high_pass_freq, 200.0);
            set_plain(&p.eq_on, false);
            set_plain(&p.order, OrderParam::CompressorThenEq);
            set_plain(&p.output, -6.0);
            set_plain(&p.blend, 0.5);
        }
        let mut end = (start + block).min(frames);
        if start < change_at {
            end = end.min(change_at);
        }
        let mut buffer = Buffer::default();
        // SAFETY: the slices borrow `out`, which outlives the buffer.
        unsafe {
            buffer.set_slices(end - start, |slices| {
                *slices = out.iter_mut().map(|channel| &mut channel[start..end]).collect();
            });
        }
        plugin.run(&mut buffer);
        start = end;
    }
    out
}

#[test]
fn block_size_does_not_change_the_output() {
    let input = input(RATE as usize);
    for channels in [2, 1] {
        let reference = run_as_host(channels, input[0].len(), 20_000, &input);
        for block in BLOCKS {
            let out = run_as_host(channels, block, 20_000, &input);
            assert!(out == reference, "{channels} channel(s), host block {block}");
        }
    }
}

/// Hosts run at 44.1 to 192 kHz. The strip stays finite and audible at each, and it reports no
/// latency (nothing calls `set_latency_samples`, ADR 0007).
#[test]
fn every_common_sample_rate_gives_a_finite_signal() {
    for rate in [44_100.0f32, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let mut plugin = activated(rate);
        let mut out = input(rate as usize);
        for start in (0..out[0].len()).step_by(512) {
            let end = (start + 512).min(out[0].len());
            let mut buffer = Buffer::default();
            // SAFETY: the slices borrow `out`, which outlives the buffer.
            unsafe {
                buffer.set_slices(end - start, |slices| {
                    *slices = out.iter_mut().map(|channel| &mut channel[start..end]).collect();
                });
            }
            plugin.run(&mut buffer);
        }
        assert!(out.iter().flatten().all(|x| x.is_finite()), "{rate} Hz");
        assert!(out.iter().flatten().any(|x| x.abs() > 0.01), "{rate} Hz");
    }
}
