//! The factory presets (ADR 0016).
//!
//! A preset is a list of parameter values by ID, in plain units (switches 0 or 1, choices by
//! their index). Any parameter a preset leaves out goes back to its default, so applying a
//! preset always lands on the same sound. The editor applies them through the host like any
//! other knob move, so they're undoable and automatable, and it shows a preset's name for as
//! long as every parameter still matches it.

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub values: &'static [(&'static str, f32)],
}

pub const PRESETS: [Preset; 5] = [
    Preset {
        name: "Warm Bus",
        description: "A British console's glue: a low-end bump, a soft top and a gentle compressor",
        values: &[
            ("eq_on", 1.0), ("lf_gain", 2.0), ("lmf_freq", 300.0), ("lmf_gain", -1.5), ("hf_gain", 1.0),
            ("comp_on", 1.0), ("comp_threshold", -16.0), ("comp_ratio", 2.5),
            ("colour_on", 1.0), ("colour", 1.0), ("colour_amount", 0.4),
        ],
    },
    Preset {
        name: "Bright Air",
        description: "A modern desk's sheen: a lifted top, a tighter low end and a light squeeze",
        values: &[
            ("filters_on", 1.0), ("hpf_freq", 100.0), ("lpf_freq", 18_000.0),
            ("eq_on", 1.0), ("lf_gain", -1.0), ("hf_freq", 10_000.0), ("hf_gain", 3.5),
            ("comp_on", 1.0), ("comp_threshold", -20.0), ("comp_ratio", 2.0),
            ("colour_on", 1.0), ("colour", 3.0), ("colour_amount", 0.3),
        ],
    },
    Preset {
        name: "Smooth Vocal",
        description: "A warm valve chain for a voice: less mud, a little presence and steady levels",
        values: &[
            ("filters_on", 1.0), ("hpf_freq", 90.0),
            ("eq_on", 1.0), ("lmf_freq", 300.0), ("lmf_gain", -2.5), ("hmf_freq", 3_500.0), ("hmf_gain", 2.0), ("hf_freq", 9_000.0), ("hf_gain", 2.0),
            ("comp_on", 1.0), ("comp_threshold", -22.0), ("comp_ratio", 3.0),
            ("colour_on", 1.0), ("colour", 4.0), ("colour_amount", 0.35),
        ],
    },
    Preset {
        name: "Tape Glue",
        description: "Tape on the mix bus: soft compression, a little warmth and the top rolled off",
        values: &[
            ("filters_on", 1.0), ("lpf_freq", 14_000.0),
            ("eq_on", 1.0), ("lf_gain", 1.0), ("hf_freq", 7_000.0), ("hf_gain", -1.0),
            ("comp_on", 1.0), ("comp_threshold", -14.0), ("comp_ratio", 2.0),
            ("colour_on", 1.0), ("colour", 5.0), ("colour_amount", 0.6),
        ],
    },
    Preset {
        name: "Telephone",
        description: "A narrow, boxy line: band-limited, mid-forward and driven through an American desk",
        values: &[
            ("filters_on", 1.0), ("hpf_freq", 400.0), ("lpf_freq", 3_400.0),
            ("eq_on", 1.0), ("lf_gain", -6.0), ("lmf_freq", 1_200.0), ("lmf_gain", 3.0), ("hf_gain", -4.0),
            ("comp_on", 1.0), ("comp_threshold", -20.0), ("comp_ratio", 4.0),
            ("colour_on", 1.0), ("colour", 2.0), ("colour_amount", 0.7),
        ],
    },
];

/// The parameters a preset doesn't set itself: the input and output levels and the stereo
/// placement, which stay where the user put them.
pub const KEPT: [&str; 5] = ["trim", "invert", "output", "pan", "width"];

impl Preset {
    /// The normalized value this preset gives the parameter, or `None` for one it keeps.
    ///
    /// # Safety
    ///
    /// `param` must point into parameters that are still alive.
    pub unsafe fn target(&self, id: &str, param: ParamPtr) -> Option<f32> {
        if KEPT.contains(&id) {
            return None;
        }
        unsafe {
            let normalized = match self.values.iter().find(|(i, _)| *i == id) {
                Some(&(_, plain)) => param.preview_normalized(plain),
                None => param.default_normalized_value(),
            };
            // Snapped to the parameter's step as the host stores it, so the match is exact: a
            // default can sit off a step (a Q of 0.707 with steps of 0.01).
            Some(param.preview_normalized(param.preview_plain(normalized)))
        }
    }

    /// Whether every parameter matches this preset.
    pub fn matches(&self, params: &dyn Params) -> bool {
        params.param_map().into_iter().all(|(id, ptr, _)| unsafe {
            self.target(&id, ptr).is_none_or(|t| (ptr.unmodulated_normalized_value() - t).abs() < 1e-4)
        })
    }

    /// Sets every parameter through the host, as one gesture per parameter.
    pub fn apply(&self, params: &dyn Params, gui: &GuiContext) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = self.target(&id, ptr) {
                    gui.raw_begin_set_parameter(ptr);
                    gui.raw_set_parameter_normalized(ptr, t);
                    gui.raw_end_set_parameter(ptr);
                }
            }
        }
    }
}

/// The preset the parameters match, if any.
pub fn current(params: &dyn Params) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.matches(params))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strip::Strip;
    use crate::StripParams;

    const SR: f32 = 48_000.0;

    /// Sets a parameter the way a host does.
    fn set_plain<P: Param>(param: &P, value: P::Plain) {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
    }

    /// Sets every parameter the preset gives, as applying it through the host would.
    fn apply(preset: &Preset, params: &StripParams) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = preset.target(&id, ptr) {
                    ptr._internal_set_normalized_value(t);
                }
            }
        }
    }

    #[test]
    fn presets_name_real_parameters_in_range() {
        let params = StripParams::default();
        let map = params.param_map();
        let names: Vec<_> = PRESETS.iter().map(|p| p.name).collect();
        assert_eq!(names, ["Warm Bus", "Bright Air", "Smooth Vocal", "Tape Glue", "Telephone"]);
        for preset in &PRESETS {
            for &(id, plain) in preset.values {
                let (_, ptr, _) = map.iter().find(|(i, _, _)| i == id).unwrap_or_else(|| panic!("{}: no parameter {id}", preset.name));
                let back = unsafe { ptr.preview_plain(ptr.preview_normalized(plain)) };
                assert!((back - plain).abs() <= plain.abs() * 1e-3 + 1e-3, "{}: {id} = {plain} comes back as {back}", preset.name);
            }
        }
    }

    #[test]
    fn an_applied_preset_is_recognised_until_a_knob_moves() {
        let params = StripParams::default();
        assert!(current(&params).is_none());
        for preset in &PRESETS {
            apply(preset, &params);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
            // The kept controls don't count.
            set_plain(&params.output, -3.0);
            set_plain(&params.pan, 0.2);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
        }
        set_plain(&params.threshold, -40.0);
        assert!(current(&params).is_none());
    }

    #[test]
    fn every_preset_processes_finite_audio() {
        for preset in &PRESETS {
            let params = StripParams::default();
            apply(preset, &params);
            let mut strip = Strip::new(SR, &params.target_settings());
            let mut peak = 0.0f32;
            for i in 0..SR as usize {
                let t = i as f32 / SR;
                let x = 0.5 * (t * 220.0 * std::f32::consts::TAU).sin();
                let mut frame = [x, x];
                strip.process(&mut frame);
                assert!(frame.iter().all(|v| v.is_finite()), "{}: {i}: {frame:?}", preset.name);
                peak = peak.max(frame[0].abs()).max(frame[1].abs());
            }
            assert!(peak > 0.01, "{}: silent", preset.name);
        }
    }
}
