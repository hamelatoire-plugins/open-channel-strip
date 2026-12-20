use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

mod accessibility;
pub mod colour;
pub mod dynamics;
mod editor;
pub mod filter;
pub mod gate;
#[cfg(test)]
mod host_tests;
mod presets;
pub mod stereo;
pub mod strip;
pub mod update_check;
pub mod user_presets;

use dynamics::{gain_to_db, FLOOR_DB};
use gate::GateSettings;
use colour::Character;
use strip::{Band, CompressorSettings, Order, Settings, Strip, BANDS, MAX_CHANNELS};

/// Ratio values at or above this are ∞:1.
pub const RATIO_INFINITE: f32 = 30.0;

/// What the audio thread hands to the editor. Levels are in dB.
pub struct Shared {
    /// The peak of each channel after the input trim, and at the output, since the editor last
    /// read them. The editor swaps them back to the floor, so peaks between frames aren't lost.
    pub input_peak: [AtomicF32; MAX_CHANNELS],
    pub output_peak: [AtomicF32; MAX_CHANNELS],
    /// The gate's lowest gain and the compressor's deepest gain reduction since the editor last
    /// read them.
    pub gate_db: AtomicF32,
    pub compressor_db: AtomicF32,
    pub channels: AtomicUsize,
    pub sample_rate: AtomicF32,
}

impl Default for Shared {
    fn default() -> Self {
        let floor = || AtomicF32::new(FLOOR_DB);
        Self {
            input_peak: [floor(), floor()],
            output_peak: [floor(), floor()],
            gate_db: AtomicF32::new(0.0),
            compressor_db: AtomicF32::new(0.0),
            channels: AtomicUsize::new(2),
            sample_rate: AtomicF32::new(48_000.0),
        }
    }
}

fn store_max(atomic: &AtomicF32, value: f32) {
    if value > atomic.load(Ordering::Relaxed) {
        atomic.store(value, Ordering::Relaxed);
    }
}

fn store_min(atomic: &AtomicF32, value: f32) {
    if value < atomic.load(Ordering::Relaxed) {
        atomic.store(value, Ordering::Relaxed);
    }
}

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderParam {
    #[id = "eq_comp"]
    #[name = "EQ → Compressor"]
    EqThenCompressor,
    #[id = "comp_eq"]
    #[name = "Compressor → EQ"]
    CompressorThenEq,
}

/// One EQ band's knobs. Shelves have no Q knob.
#[derive(Params)]
pub struct BandParams {
    #[id = "freq"]
    pub freq: FloatParam,
    #[id = "gain"]
    pub gain: FloatParam,
    #[id = "q"]
    pub q: FloatParam,
}

impl BandParams {
    fn new(name: &str, freq: f32, min: f32, max: f32, q: f32) -> Self {
        Self {
            freq: hertz(&format!("{name} frequency"), freq, min, max),
            gain: decibels(&format!("{name} gain"), 0.0, -15.0, 15.0),
            q: FloatParam::new(
                format!("{name} Q"),
                q,
                FloatRange::Skewed { min: 0.3, max: 6.0, factor: FloatRange::skew_factor(-1.0) },
            )
            .with_step_size(0.01),
        }
    }

    fn band(&self) -> Band {
        Band { freq: self.freq.smoothed.next(), gain_db: self.gain.smoothed.next(), q: self.q.value() }
    }
}

#[derive(Params)]
pub struct StripParams {
    /// Whether the editor shows every control or only the main ones (ADR 0014). Saved with
    /// the session but not a parameter: it changes nothing in the sound.
    #[persist = "advanced_view"]
    pub advanced_view: Arc<AtomicBool>,

    /// The name of the selected user preset (ADR 0017). Saved with the session but not a
    /// parameter, and never read by the audio thread.
    #[persist = "user-preset"]
    pub user_preset: Arc<RwLock<String>>,

    /// The console character (ADR 0009): the colour stage's harmonics and tilt, the EQ's curves
    /// and the compressor's knee and detector.
    #[id = "colour"]
    pub colour: EnumParam<Character>,

    #[id = "trim"]
    pub trim: FloatParam,
    #[id = "invert"]
    pub invert: BoolParam,

    #[id = "filters_on"]
    pub filters_on: BoolParam,
    #[id = "hpf_on"]
    pub high_pass_on: BoolParam,
    #[id = "hpf_freq"]
    pub high_pass_freq: FloatParam,
    #[id = "lpf_on"]
    pub low_pass_on: BoolParam,
    #[id = "lpf_freq"]
    pub low_pass_freq: FloatParam,

    #[id = "gate_on"]
    pub gate_on: BoolParam,
    #[id = "gate_threshold"]
    pub gate_threshold: FloatParam,
    #[id = "gate_ratio"]
    pub gate_ratio: FloatParam,
    #[id = "gate_range"]
    pub gate_range: FloatParam,
    #[id = "gate_attack"]
    pub gate_attack: FloatParam,
    #[id = "gate_hold"]
    pub gate_hold: FloatParam,
    #[id = "gate_release"]
    pub gate_release: FloatParam,

    #[id = "eq_on"]
    pub eq_on: BoolParam,
    #[nested(id_prefix = "lf", group = "Low shelf")]
    pub low: BandParams,
    #[nested(id_prefix = "lmf", group = "Low mid")]
    pub low_mid: BandParams,
    #[nested(id_prefix = "hmf", group = "High mid")]
    pub high_mid: BandParams,
    #[nested(id_prefix = "hf", group = "High shelf")]
    pub high: BandParams,

    #[id = "comp_on"]
    pub compressor_on: BoolParam,
    #[id = "comp_threshold"]
    pub threshold: FloatParam,
    #[id = "comp_ratio"]
    pub ratio: FloatParam,
    #[id = "comp_attack"]
    pub attack: FloatParam,
    #[id = "comp_release"]
    pub release: FloatParam,
    #[id = "comp_makeup"]
    pub makeup: FloatParam,
    #[id = "comp_auto_makeup"]
    pub auto_makeup: BoolParam,
    /// How much of the compression to hear, 0 to 100 % (ADR 0023).
    #[id = "comp_blend"]
    pub blend: FloatParam,
    #[id = "comp_two_stage"]
    pub two_stage: BoolParam,
    #[id = "comp_rms"]
    pub rms: BoolParam,

    /// Whether the EQ comes before the compressor or after it.
    #[id = "order"]
    pub order: EnumParam<OrderParam>,

    #[id = "colour_on"]
    pub colour_on: BoolParam,
    /// How hard the colour stage drives, 0 to 100 %.
    #[id = "colour_amount"]
    pub colour_amount: FloatParam,

    #[id = "output"]
    pub output: FloatParam,
    #[id = "pan"]
    pub pan: FloatParam,
    #[id = "width"]
    pub width: FloatParam,
}

fn decibels(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_step_size(0.1)
        .with_unit(" dB")
}

fn hertz(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-2.0) })
        .with_smoother(SmoothingStyle::Logarithmic(30.0))
        .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
        .with_string_to_value(formatters::s2v_f32_hz_then_khz())
}

fn milliseconds(name: &str, default: f32, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max, factor: FloatRange::skew_factor(-2.0) })
        .with_unit(" ms")
        .with_value_to_string(Arc::new(|v| if v < 10.0 { format!("{v:.1}") } else { format!("{v:.0}") }))
}

fn percent(name: &str, default: f32, max: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Linear { min: 0.0, max })
        .with_smoother(SmoothingStyle::Linear(30.0))
        .with_unit("%")
        .with_value_to_string(formatters::v2s_f32_percentage(0))
        .with_string_to_value(formatters::s2v_f32_percentage())
}

fn ratio(name: &str, default: f32, min: f32) -> FloatParam {
    FloatParam::new(name, default, FloatRange::Skewed { min, max: RATIO_INFINITE, factor: FloatRange::skew_factor(-2.0) })
        .with_step_size(0.1)
        .with_value_to_string(Arc::new(ratio_to_string))
        .with_string_to_value(Arc::new(string_to_ratio))
}

/// "4.0:1", or "∞:1" at the top of the range.
pub fn ratio_to_string(ratio: f32) -> String {
    if ratio >= RATIO_INFINITE {
        "∞:1".to_owned()
    } else if ratio < 10.0 {
        format!("{ratio:.1}:1")
    } else {
        format!("{ratio:.0}:1")
    }
}

fn string_to_ratio(text: &str) -> Option<f32> {
    let text = text.trim().trim_end_matches(":1").trim();
    if matches!(text, "∞" | "inf" | "Inf") {
        Some(RATIO_INFINITE)
    } else {
        text.parse().ok()
    }
}

/// The ratio a parameter value means: the top of the range is ∞.
pub fn ratio_value(param: f32) -> f32 {
    if param >= RATIO_INFINITE {
        f32::INFINITY
    } else {
        param
    }
}

/// "C", "L40" or "R100".
pub fn pan_to_string(pan: f32) -> String {
    let percent = (pan * 100.0).round();
    if percent == 0.0 {
        "C".to_owned()
    } else if percent < 0.0 {
        format!("L{:.0}", -percent)
    } else {
        format!("R{percent:.0}")
    }
}

fn string_to_pan(text: &str) -> Option<f32> {
    let text = text.trim();
    match text.chars().next()?.to_ascii_uppercase() {
        'C' => Some(0.0),
        'L' => text[1..].trim().parse::<f32>().ok().map(|v| -v / 100.0),
        'R' => text[1..].trim().parse::<f32>().ok().map(|v| v / 100.0),
        _ => text.parse::<f32>().ok().map(|v| v / 100.0),
    }
}

impl Default for StripParams {
    fn default() -> Self {
        Self {
            advanced_view: Arc::new(AtomicBool::new(false)),
            user_preset: Arc::new(RwLock::new(String::new())),
            colour: EnumParam::new("Colour", Character::Clean),
            trim: decibels("Input trim", 0.0, -24.0, 24.0),
            invert: BoolParam::new("Phase invert", false),
            filters_on: BoolParam::new("Filters on", false),
            high_pass_on: BoolParam::new("High-pass on", true),
            high_pass_freq: hertz("High-pass frequency", 80.0, 20.0, 1_000.0),
            low_pass_on: BoolParam::new("Low-pass on", true),
            low_pass_freq: hertz("Low-pass frequency", 16_000.0, 1_000.0, 20_000.0),
            gate_on: BoolParam::new("Gate on", false),
            gate_threshold: FloatParam::new("Gate threshold", -50.0, FloatRange::Linear { min: -80.0, max: 0.0 })
                .with_step_size(0.1)
                .with_unit(" dB"),
            gate_ratio: ratio("Gate ratio", 4.0, 1.0),
            gate_range: FloatParam::new("Gate range", -40.0, FloatRange::Linear { min: -80.0, max: 0.0 })
                .with_step_size(0.1)
                .with_unit(" dB"),
            gate_attack: milliseconds("Gate attack", 1.0, 0.1, 50.0),
            gate_hold: FloatParam::new("Gate hold", 50.0, FloatRange::Skewed { min: 0.0, max: 1_000.0, factor: FloatRange::skew_factor(-2.0) })
                .with_step_size(1.0)
                .with_unit(" ms"),
            gate_release: milliseconds("Gate release", 150.0, 5.0, 2_000.0),
            eq_on: BoolParam::new("EQ on", true),
            low: BandParams::new("Low shelf", 100.0, 30.0, 450.0, 0.707),
            low_mid: BandParams::new("Low mid", 400.0, 100.0, 2_000.0, 1.0),
            high_mid: BandParams::new("High mid", 2_500.0, 600.0, 8_000.0, 1.0),
            high: BandParams::new("High shelf", 8_000.0, 1_500.0, 16_000.0, 0.707),
            compressor_on: BoolParam::new("Compressor on", true),
            threshold: FloatParam::new("Threshold", -18.0, FloatRange::Linear { min: -60.0, max: 0.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_step_size(0.1)
                .with_unit(" dB"),
            ratio: ratio("Ratio", 4.0, 1.0),
            attack: milliseconds("Attack", 10.0, 0.1, 100.0),
            release: milliseconds("Release", 200.0, 20.0, 2_000.0),
            makeup: decibels("Makeup", 0.0, -12.0, 24.0),
            auto_makeup: BoolParam::new("Auto makeup", false),
            blend: percent("Compressor blend", 1.0, 1.0),
            two_stage: BoolParam::new("Two-stage release", false),
            rms: BoolParam::new("RMS detector", false),
            order: EnumParam::new("Order", OrderParam::EqThenCompressor),
            colour_on: BoolParam::new("Colour on", true),
            colour_amount: percent("Colour amount", 0.0, 1.0),
            output: decibels("Output", 0.0, -24.0, 24.0),
            pan: FloatParam::new("Balance", 0.0, FloatRange::Linear { min: -1.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(30.0))
                .with_step_size(0.01)
                .with_value_to_string(Arc::new(pan_to_string))
                .with_string_to_value(Arc::new(string_to_pan)),
            width: percent("Width", 1.0, 2.0),
        }
    }
}

impl StripParams {
    /// The names of the controls only the advanced view shows that are away from their
    /// defaults while they shape the sound, so the simple view can say that something it hides
    /// is changing it. A section's hidden settings only count while the section is on: the
    /// gate counts as a whole, since the simple view hides its switch too.
    pub fn hidden_changes(&self) -> Vec<&'static str> {
        fn changed<P: Param>(param: &P) -> bool {
            param.unmodulated_normalized_value() != param.default_normalized_value()
        }
        let compressor = self.compressor_on.value();
        let eq = self.eq_on.value();
        // A bell with no gain is flat whatever its Q.
        let q = |band: &BandParams| eq && band.gain.value() != 0.0 && changed(&band.q);
        [
            ("Trim", changed(&self.trim)),
            ("Phase invert", changed(&self.invert)),
            ("Gate", self.gate_on.value()),
            ("LMF Q", q(&self.low_mid)),
            ("HMF Q", q(&self.high_mid)),
            ("Attack", compressor && changed(&self.attack)),
            ("Release", compressor && changed(&self.release)),
            ("Makeup", compressor && !self.auto_makeup.value() && changed(&self.makeup)),
            ("Auto makeup", compressor && changed(&self.auto_makeup)),
            ("Blend", compressor && changed(&self.blend)),
            ("2-stage", compressor && changed(&self.two_stage)),
            ("RMS", compressor && changed(&self.rms)),
            ("Order", compressor && eq && changed(&self.order)),
            ("Balance", changed(&self.pan)),
            ("Width", changed(&self.width)),
        ]
        .into_iter()
        .filter_map(|(name, changed)| changed.then_some(name))
        .collect()
    }

    pub fn bands(&self) -> [&BandParams; BANDS] {
        [&self.low, &self.low_mid, &self.high_mid, &self.high]
    }

    pub fn compressor(&self) -> CompressorSettings {
        CompressorSettings {
            threshold_db: self.threshold.value(),
            ratio: ratio_value(self.ratio.value()),
            attack_ms: self.attack.value(),
            release_ms: self.release.value(),
            makeup_db: self.makeup.value(),
            auto_makeup: self.auto_makeup.value(),
            blend: self.blend.value(),
            two_stage: self.two_stage.value(),
            rms: self.rms.value(),
        }
    }

    /// The settings as the knobs show them, without smoothing, for the editor's curves.
    pub fn target_settings(&self) -> Settings {
        let band = |b: &BandParams| Band { freq: b.freq.value(), gain_db: b.gain.value(), q: b.q.value() };
        Settings {
            high_pass_hz: self.high_pass_freq.value(),
            low_pass_hz: self.low_pass_freq.value(),
            bands: self.bands().map(band),
            compressor: self.compressor(),
            ..self.common_settings()
        }
    }

    /// The settings for the next sample, with the smoothed values advanced by one.
    fn next_settings(&self) -> Settings {
        Settings {
            trim_db: self.trim.smoothed.next(),
            high_pass_hz: self.high_pass_freq.smoothed.next(),
            low_pass_hz: self.low_pass_freq.smoothed.next(),
            bands: self.bands().map(BandParams::band),
            compressor: CompressorSettings {
                threshold_db: self.threshold.smoothed.next(),
                makeup_db: self.makeup.smoothed.next(),
                blend: self.blend.smoothed.next(),
                ..self.compressor()
            },
            colour_amount: self.colour_amount.smoothed.next(),
            output_db: self.output.smoothed.next(),
            pan: self.pan.smoothed.next(),
            width: self.width.smoothed.next(),
            ..self.common_settings()
        }
    }

    /// The settings that aren't smoothed.
    fn common_settings(&self) -> Settings {
        Settings {
            trim_db: self.trim.value(),
            invert: self.invert.value(),
            filters_on: self.filters_on.value(),
            high_pass_on: self.high_pass_on.value(),
            high_pass_hz: self.high_pass_freq.value(),
            low_pass_on: self.low_pass_on.value(),
            low_pass_hz: self.low_pass_freq.value(),
            gate_on: self.gate_on.value(),
            gate: GateSettings {
                threshold_db: self.gate_threshold.value(),
                ratio: ratio_value(self.gate_ratio.value()).min(1_000.0),
                range_db: self.gate_range.value(),
                attack_ms: self.gate_attack.value(),
                hold_ms: self.gate_hold.value(),
                release_ms: self.gate_release.value(),
            },
            eq_on: self.eq_on.value(),
            bands: Settings::default().bands,
            compressor_on: self.compressor_on.value(),
            compressor: self.compressor(),
            order: match self.order.value() {
                OrderParam::EqThenCompressor => Order::EqThenCompressor,
                OrderParam::CompressorThenEq => Order::CompressorThenEq,
            },
            character: self.colour.value(),
            colour_on: self.colour_on.value(),
            colour_amount: self.colour_amount.value(),
            output_db: self.output.value(),
            pan: self.pan.value(),
            width: self.width.value(),
        }
    }
}

pub struct OpenChannelStrip {
    params: Arc<StripParams>,
    editor_state: Arc<EguiEditorState>,
    shared: Arc<Shared>,
    /// Created in `activate()`, once the sample rate is known.
    strip: Option<Strip>,
}

impl Default for OpenChannelStrip {
    fn default() -> Self {
        Self {
            params: Arc::new(StripParams::default()),
            editor_state: editor::default_state(),
            shared: Arc::new(Shared::default()),
            strip: None,
        }
    }
}

const fn layout(channels: u32) -> AudioIOLayout {
    AudioIOLayout {
        main_input_channels: NonZeroU32::new(channels),
        main_output_channels: NonZeroU32::new(channels),
        names: PortNames {
            layout: None,
            main_input: Some("Input"),
            main_output: Some("Output"),
            aux_inputs: &[],
            aux_outputs: &[],
        },
        ..AudioIOLayout::const_default()
    }
}

impl Plugin for OpenChannelStrip {
    const NAME: &'static str = "Open Channel Strip";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[layout(2), layout(1)];

    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.editor_state.clone(), self.params.clone(), self.shared.clone())
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let sample_rate = buffer_config.sample_rate;
        self.strip = Some(Strip::new(sample_rate, &self.params.target_settings()));
        self.shared.sample_rate.store(sample_rate, Ordering::Relaxed);
        let channels = audio_io_layout.main_output_channels.map_or(2, |c| c.get() as usize);
        self.shared.channels.store(channels.min(MAX_CHANNELS), Ordering::Relaxed);
        true
    }

    fn reset(&mut self) {
        if let Some(strip) = self.strip.as_mut() {
            strip.reset();
        }
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        self.run(buffer);
        ProcessStatus::Normal
    }
}

impl OpenChannelStrip {
    /// One host block. Apart from `process` so the tests can drive it without a host.
    fn run(&mut self, buffer: &mut Buffer) {
        let Some(strip) = self.strip.as_mut() else {
            return;
        };
        let (params, shared) = (&self.params, &self.shared);

        let mut frame = [0.0; MAX_CHANNELS];
        let mut in_peak = [0.0f32; MAX_CHANNELS];
        let mut out_peak = [0.0f32; MAX_CHANNELS];
        let (mut gate_db, mut compressor_db) = (0.0f32, 0.0f32);
        for mut samples in buffer.iter_samples() {
            let settings = params.next_settings();
            strip.set(&settings);
            let channels = samples.len().min(MAX_CHANNELS);
            let trim = dynamics::db_to_gain(settings.trim_db);
            for c in 0..channels {
                frame[c] = samples.get_mut(c).copied().unwrap_or(0.0);
                in_peak[c] = in_peak[c].max((frame[c] * trim).abs());
            }
            let result = strip.process(&mut frame[..channels]);
            for c in 0..channels {
                if let Some(sample) = samples.get_mut(c) {
                    *sample = frame[c];
                }
                out_peak[c] = out_peak[c].max(frame[c].abs());
            }
            gate_db = gate_db.min(result.gate_db);
            compressor_db = compressor_db.min(result.compressor_db);
        }

        for c in 0..MAX_CHANNELS {
            store_max(&shared.input_peak[c], gain_to_db(in_peak[c]));
            store_max(&shared.output_peak[c], gain_to_db(out_peak[c]));
        }
        store_min(&shared.gate_db, gate_db);
        store_min(&shared.compressor_db, compressor_db);
    }
}

impl ClapPlugin for OpenChannelStrip {
    const CLAP_ID: &'static str = "com.hamelatoire.channel-strip";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("A console channel strip: filters, gate, EQ, compressor and output, with British, American, Modern, Tube and Tape colours");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Equalizer,
        ClapFeature::Compressor,
        ClapFeature::Mixing,
        ClapFeature::Mono,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for OpenChannelStrip {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireChst_";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Eq, Vst3SubCategory::Dynamics];
}

nice_export_clap!(OpenChannelStrip);
nice_export_vst3!(OpenChannelStrip);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips() {
        assert_eq!(ratio_to_string(4.0), "4.0:1");
        assert_eq!(ratio_to_string(RATIO_INFINITE), "∞:1");
        assert_eq!(string_to_ratio("∞:1"), Some(RATIO_INFINITE));
        assert!(ratio_value(RATIO_INFINITE).is_infinite());
        assert_eq!(pan_to_string(0.0), "C");
        assert_eq!(pan_to_string(-0.4), "L40");
        assert_eq!(pan_to_string(1.0), "R100");
        assert_eq!(string_to_pan("L40"), Some(-0.4));
        assert_eq!(string_to_pan("r 25"), Some(0.25));
        assert_eq!(string_to_pan("C"), Some(0.0));
    }

    /// Sets a parameter the way a host does.
    fn set_plain<P: Param>(param: &P, value: P::Plain) {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
    }

    #[test]
    fn simple_view_flags_hidden_controls_that_shape_the_sound() {
        let params = StripParams::default();
        assert!(params.hidden_changes().is_empty());
        // The gate's settings mean nothing while the gate is off, and a Q nothing while its
        // band is flat.
        set_plain(&params.gate_threshold, -30.0);
        set_plain(&params.low_mid.q, 3.0);
        assert!(params.hidden_changes().is_empty());
        set_plain(&params.gate_on, true);
        set_plain(&params.low_mid.gain, 6.0);
        set_plain(&params.attack, 30.0);
        assert_eq!(params.hidden_changes(), ["Gate", "LMF Q", "Attack"]);
        // A bypassed compressor's settings don't count.
        set_plain(&params.compressor_on, false);
        assert_eq!(params.hidden_changes(), ["Gate", "LMF Q"]);
        // Controls the simple view shows don't count.
        set_plain(&params.threshold, -30.0);
        set_plain(&params.output, -3.0);
        assert_eq!(params.hidden_changes().len(), 2);
    }

    #[test]
    fn the_view_is_saved_with_the_session() {
        let params = StripParams::default();
        params.advanced_view.store(true, Ordering::Relaxed);
        let saved = params.serialize_fields();
        let loaded = StripParams::default();
        assert!(!loaded.advanced_view.load(Ordering::Relaxed));
        loaded.deserialize_fields(&saved);
        assert!(loaded.advanced_view.load(Ordering::Relaxed));
    }

    #[test]
    fn default_params_match_the_strips_defaults() {
        let params = StripParams::default();
        let s = params.target_settings();
        let d = Settings::default();
        assert_eq!(s.bands, d.bands);
        assert_eq!(s.eq_on, d.eq_on);
        assert_eq!(s.compressor_on, d.compressor_on);
        assert_eq!(s.compressor, d.compressor);
        assert_eq!(s.gate, d.gate);
        assert_eq!(s.order, d.order);
        assert_eq!((s.character, s.colour_on, s.colour_amount), (d.character, d.colour_on, d.colour_amount));
    }
}
