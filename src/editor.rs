use crate::accessibility::{keep_arrows, key_step, stepped};
use crate::dynamics::FLOOR_DB;
use crate::filter::Coefs;
use crate::presets::{current, KEPT, PRESETS};
use crate::update_check::{self, Notice, Updates};
use crate::user_presets::{Factory, PresetMenu};
use crate::strip::{Order, BANDS};
use crate::colour::Character;
use crate::{OpenChannelStrip, OrderParam, Shared, StripParams};
use egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Vec2};
use nice_plug::{context::gui::GuiContext, editor::dpi::LogicalSize, prelude::*};
use nice_plug_egui::{
    create_egui_editor, resizable_window::ResizableWindow, EguiEditor, EguiEditorState,
    EguiNiceSettings, NiceEguiApp, RepaintNotifier,
};
use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(1180.0, 640.0);
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(1060.0, 560.0);

/// The level meters' range, in dB.
const METER_MIN: f32 = -60.0;
const METER_MAX: f32 = 6.0;
/// The gate and gain reduction meters' depth, in dB.
const REDUCTION_RANGE: f32 = 24.0;
/// How fast the meters fall, in dB per second.
const FALL_DB_PER_SECOND: f32 = 30.0;
/// The response graph's range, in dB either side of zero.
const GRAPH_DB: f32 = 18.0;
const GRAPH_MIN_HZ: f32 = 20.0;
const GRAPH_MAX_HZ: f32 = 20_000.0;

pub type Editor = EguiEditor<StripEditor>;

/// Every colour the window draws with: the family's navy and blue.
struct Palette {
    background: Color32,
    panel: Color32,
    /// Behind meters and graphs.
    well: Color32,
    grid: Color32,
    text: Color32,
    label: Color32,
    dim: Color32,
    knob: Color32,
    knob_hover: Color32,
    pointer: Color32,
    accent: Color32,
    /// Meter colours near and over full scale.
    warn: Color32,
    hot: Color32,
    /// The gain reduction meters.
    reduction: Color32,
}

const PALETTE: Palette = Palette {
    background: Color32::from_rgb(18, 22, 28),
    panel: Color32::from_rgb(27, 34, 43),
    well: Color32::from_rgb(13, 17, 23),
    grid: Color32::from_rgb(44, 53, 66),
    text: Color32::from_gray(225),
    label: Color32::from_rgb(130, 142, 158),
    dim: Color32::from_gray(141),
    knob: Color32::from_gray(55),
    knob_hover: Color32::from_gray(70),
    pointer: Color32::WHITE,
    accent: Color32::from_rgb(72, 176, 235),
    warn: Color32::from_rgb(230, 200, 80),
    hot: Color32::from_rgb(235, 80, 70),
    reduction: Color32::from_rgb(240, 130, 70),
};

/// The sections, in the order they appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Input,
    Filters,
    Gate,
    Eq,
    Compressor,
    Colour,
    Output,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Section::Input => "INPUT",
            Section::Filters => "FILTERS",
            Section::Gate => "GATE",
            Section::Eq => "EQ",
            Section::Compressor => "COMPRESSOR",
            Section::Colour => "COLOUR",
            Section::Output => "OUTPUT",
        }
    }
}

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(WINDOW_SIZE, 1.0)
}

pub fn create(editor_state: Arc<EguiEditorState>, params: Arc<StripParams>, shared: Arc<Shared>) -> Option<Editor> {
    create_egui_editor(
        editor_state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_resize_hint(ResizeHint::resizable().with_min_logical_size(MIN_SIZE)),
        StripEditor {
            presets: PresetMenu::new(OpenChannelStrip::NAME, OpenChannelStrip::CLAP_ID, &KEPT, params.user_preset.clone()),
            params,
            shared,
            gui: None,
            meters: Meters::default(),
            updates: Updates::new(),
        },
    )
}

/// The meters as drawn: they jump up to a new peak and fall back slowly.
struct Meters {
    input: [f32; 2],
    output: [f32; 2],
    gate: f32,
    compressor: f32,
    last: Option<Instant>,
}

impl Default for Meters {
    fn default() -> Self {
        Self { input: [FLOOR_DB; 2], output: [FLOOR_DB; 2], gate: 0.0, compressor: 0.0, last: None }
    }
}

impl Meters {
    fn update(&mut self, shared: &Shared) {
        let now = Instant::now();
        let fall = self.last.map_or(0.0, |t| (now - t).as_secs_f32()) * FALL_DB_PER_SECOND;
        self.last = Some(now);
        let take = |a: &AtomicF32, reset: f32| a.swap(reset, Ordering::Relaxed);
        for c in 0..2 {
            self.input[c] = (self.input[c] - fall).max(take(&shared.input_peak[c], FLOOR_DB));
            self.output[c] = (self.output[c] - fall).max(take(&shared.output_peak[c], FLOOR_DB));
        }
        self.gate = (self.gate + fall).min(take(&shared.gate_db, 0.0)).min(0.0);
        self.compressor = (self.compressor + fall).min(take(&shared.compressor_db, 0.0)).min(0.0);
    }
}

pub struct StripEditor {
    params: Arc<StripParams>,
    shared: Arc<Shared>,
    /// Only set while the window is open.
    gui: Option<GuiContext>,
    meters: Meters,
    /// The preset menu, with the user presets (ADR 0017).
    presets: PresetMenu,
    /// The opt-in update check (ADR 0019).
    updates: Updates,
}

/// Styles egui's own widgets (the buttons) to match the palette.
fn apply_style(ctx: &egui::Context, palette: &Palette) {
    let mut style = (*ctx.global_style()).clone();
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.panel;
    visuals.extreme_bg_color = palette.well;
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.6);
    visuals.selection.stroke = Stroke::new(1.0, palette.text);
    visuals.widgets.noninteractive.fg_stroke.color = palette.text;
    visuals.widgets.inactive.fg_stroke.color = palette.text;
    style.visuals = visuals;
    ctx.set_global_style(style);
}

impl NiceEguiApp for StripEditor {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        apply_style(&ctx, &PALETTE);
        self.gui = Some(gui);
        self.presets.refresh();
        self.updates.start();
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let setter = &gui.param_setter();
        let (params, shared) = (&*self.params, &*self.shared);
        self.meters.update(shared);
        ui.ctx().request_repaint();

        let p = &PALETTE;
        let meters = &self.meters;
        let advanced = params.advanced_view.load(Ordering::Relaxed);

        ResizableWindow::new("resize")
            .min_size(Vec2::new(MIN_SIZE.width, MIN_SIZE.height))
            .show(ui, |ui| {
                egui::Frame::default().fill(p.background).inner_margin(10.0).show(ui, |ui| {
                    top_bar(ui, gui, setter, params, p, &mut self.presets, &mut self.updates);
                    ui.add_space(8.0);

                    let full = ui.available_rect_before_wrap();
                    ui.allocate_rect(full, Sense::hover());
                    let gap = 8.0;
                    let meters_rect = Rect::from_min_max(Pos2::new(full.right() - 210.0, full.top()), full.max);
                    let left = Rect::from_min_max(full.min, Pos2::new(meters_rect.left() - gap, full.bottom()));
                    let graph_height = (left.height() * 0.3).clamp(100.0, 170.0);
                    let graph_rect = Rect::from_min_max(Pos2::new(left.left(), left.bottom() - graph_height), left.max);
                    let sections = Rect::from_min_max(left.min, Pos2::new(left.right(), graph_rect.top() - gap));

                    strip_sections(ui, setter, sections, params, advanced, p);
                    response_graph(ui, setter, graph_rect, params, shared, advanced, p);
                    meter_bridge(ui, meters_rect, meters, shared, p);
                });
            });
    }
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn top_bar(ui: &mut egui::Ui, gui: &GuiContext, setter: &ParamSetter, params: &StripParams, p: &Palette, presets: &mut PresetMenu, updates: &mut Updates) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("OPEN CHANNEL STRIP").size(17.0).strong().color(p.text));
        ui.add_space(20.0);
        ui.label(RichText::new("PRESET").color(p.label));
        let factory: Vec<Factory> = PRESETS.iter().map(|p| Factory { name: p.name, description: p.description }).collect();
        let selected = current(params).and_then(|c| PRESETS.iter().position(|p| p.name == c.name));
        if let Some(preset) = presets.ui(ui, params, gui, &factory, selected).and_then(|i| PRESETS.get(i)) {
            preset.apply(params, gui);
        }
        ui.add_space(20.0);
        let advanced = params.advanced_view.load(Ordering::Relaxed);
        for (text, value, hover) in [
            ("SIMPLE", false, "The main controls only. The hidden ones keep working as set"),
            ("ADVANCED", true, "Every control: input trim and phase, the gate, the compressor's timing and makeup, the EQ's Q, balance, width and the order"),
        ] {
            if ui.add_sized([84.0, 22.0], egui::Button::selectable(advanced == value, text)).on_hover_text(hover).clicked() {
                params.advanced_view.store(value, Ordering::Relaxed);
            }
        }
        ui.add_space(12.0);
        update_menu(ui, updates, p);
    });
    // The colours get their own row: with the preset menu, one row is wider than the window.
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let hover = "The console's character: it sets the colour stage's harmonics and tilt, the EQ's curves and the compressor's knee and detector";
        ui.label(RichText::new("Colour").color(p.label)).on_hover_text(hover);
        let current = params.colour.value();
        for character in Character::ALL {
            if ui
                .add_sized([76.0, 22.0], egui::Button::selectable(current == character, character.name()))
                .on_hover_text(character.description())
                .clicked()
            {
                set(setter, &params.colour, character);
            }
        }
    });
}

/// The update menu (ADR 0019): the notice when a newer release is out, and the opt-in setting.
/// The text says exactly what is sent. Nothing is downloaded or installed.
fn update_menu(ui: &mut egui::Ui, updates: &mut Updates, p: &Palette) {
    let notice: Option<Notice> = updates.visible();
    // A new release lights the menu's text, so the notice doesn't look like the idle menu.
    let label = match &notice {
        Some(_) => RichText::new("New version").color(p.warn).strong(),
        None => RichText::new("Updates").color(p.text),
    };
    egui::ComboBox::from_id_salt("update-menu").width(92.0).selected_text(label).show_ui(ui, |ui| {
        ui.set_max_width(260.0);
        if let Some(n) = &notice {
            ui.label(format!("{} is out.", n.tag));
            if ui.button("Open release page").clicked() {
                update_check::open_release_page(&n.url);
            }
            if ui.button("Skip this version").clicked() {
                updates.skip(&n.tag);
            }
            if ui.button("Dismiss").clicked() {
                updates.dismiss();
            }
            ui.separator();
        }
        let mut on = updates.state.enabled;
        if ui.checkbox(&mut on, "Check for updates").changed() {
            updates.set_enabled(on);
        }
        ui.add(egui::Label::new(RichText::new("Off by default. When on, at most once a day, it asks GitHub for the latest release. Sent: your IP address and this plugin's version. Nothing is downloaded or installed.").small()).wrap());
    });
}

/// What a section's box holds.
struct Layout {
    section: Section,
    /// Its share of the width.
    weight: f32,
    columns: usize,
    rows: usize,
}

/// The advanced view: every section and every control.
const ADVANCED_LAYOUT: [Layout; 7] = [
    Layout { section: Section::Input, weight: 1.15, columns: 1, rows: 3 },
    Layout { section: Section::Filters, weight: 1.15, columns: 1, rows: 3 },
    Layout { section: Section::Gate, weight: 1.9, columns: 2, rows: 3 },
    Layout { section: Section::Eq, weight: 2.7, columns: 3, rows: 4 },
    Layout { section: Section::Compressor, weight: 2.4, columns: 3, rows: 3 },
    Layout { section: Section::Colour, weight: 1.15, columns: 1, rows: 3 },
    Layout { section: Section::Output, weight: 1.15, columns: 1, rows: 3 },
];

/// The simple view: no input or gate sections, the EQ without its Qs, and the compressor and
/// output with their main knobs only.
const SIMPLE_LAYOUT: [Layout; 5] = [
    Layout { section: Section::Filters, weight: 1.15, columns: 1, rows: 3 },
    Layout { section: Section::Eq, weight: 1.9, columns: 2, rows: 4 },
    Layout { section: Section::Compressor, weight: 1.15, columns: 1, rows: 3 },
    Layout { section: Section::Colour, weight: 1.15, columns: 1, rows: 3 },
    Layout { section: Section::Output, weight: 1.15, columns: 1, rows: 3 },
];

/// A cell's contents.
enum Cell<'a> {
    Knob(&'a FloatParam, &'a str, &'a str),
    Toggle(&'a BoolParam, &'a str, &'a str),
    Empty,
}

fn strip_sections(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &StripParams, advanced: bool, p: &Palette) {
    let gap = 6.0;
    let layouts: &[Layout] = if advanced { &ADVANCED_LAYOUT } else { &SIMPLE_LAYOUT };
    let total: f32 = layouts.iter().map(|l| l.weight).sum();
    let unit = (rect.width() - gap * (layouts.len() - 1) as f32) / total;
    let mut x = rect.left();
    let b = params.bands();
    let auto_makeup = params.auto_makeup.value();
    for layout in layouts {
        let width = unit * layout.weight;
        let area = Rect::from_min_size(Pos2::new(x, rect.top()), Vec2::new(width, rect.height()));
        x += width + gap;
        let (bypass, cells): (Option<&BoolParam>, Vec<Cell>) = match layout.section {
            Section::Input => (
                None,
                vec![
                    Cell::Knob(&params.trim, "TRIM", "Gain before everything else, to set the level the strip works at"),
                    Cell::Toggle(&params.invert, "Ø PHASE", "Flips the polarity, for a mic that fights another one"),
                    Cell::Empty,
                ],
            ),
            Section::Filters => (
                Some(&params.filters_on),
                vec![
                    Cell::Knob(&params.high_pass_freq, "HIGH-PASS", "Cuts the rumble below this frequency, 12 dB per octave"),
                    Cell::Knob(&params.low_pass_freq, "LOW-PASS", "Cuts the hiss above this frequency, 12 dB per octave"),
                    // The HP and LP switches, drawn side by side below.
                    Cell::Empty,
                ],
            ),
            Section::Gate => (
                Some(&params.gate_on),
                vec![
                    Cell::Knob(&params.gate_threshold, "THRESHOLD", "Under this level the gate turns the sound down"),
                    Cell::Knob(&params.gate_range, "RANGE", "How far down it turns the sound at most"),
                    Cell::Knob(&params.gate_ratio, "RATIO", "How hard it turns the sound down under the threshold: low is a gentle expander, ∞ a gate"),
                    Cell::Knob(&params.gate_attack, "ATTACK", "How fast it opens"),
                    Cell::Knob(&params.gate_hold, "HOLD", "How long it stays open after the sound drops"),
                    Cell::Knob(&params.gate_release, "RELEASE", "How fast it closes"),
                ],
            ),
            Section::Eq if !advanced => (
                Some(&params.eq_on),
                vec![
                    Cell::Knob(&b[0].freq, "LF FREQ", "The low shelf's corner"),
                    Cell::Knob(&b[0].gain, "LF GAIN", "Lifts or cuts everything below the corner"),
                    Cell::Knob(&b[1].freq, "LMF FREQ", "The low mid bell's centre"),
                    Cell::Knob(&b[1].gain, "LMF GAIN", "Lifts or cuts around the centre"),
                    Cell::Knob(&b[2].freq, "HMF FREQ", "The high mid bell's centre"),
                    Cell::Knob(&b[2].gain, "HMF GAIN", "Lifts or cuts around the centre"),
                    Cell::Knob(&b[3].freq, "HF FREQ", "The high shelf's corner"),
                    Cell::Knob(&b[3].gain, "HF GAIN", "Lifts or cuts everything above the corner"),
                ],
            ),
            Section::Eq => (
                Some(&params.eq_on),
                vec![
                    Cell::Knob(&b[0].freq, "LF FREQ", "The low shelf's corner"),
                    Cell::Knob(&b[0].gain, "LF GAIN", "Lifts or cuts everything below the corner"),
                    Cell::Empty,
                    Cell::Knob(&b[1].freq, "LMF FREQ", "The low mid bell's centre"),
                    Cell::Knob(&b[1].gain, "LMF GAIN", "Lifts or cuts around the centre"),
                    Cell::Knob(&b[1].q, "LMF Q", "How narrow the bell is"),
                    Cell::Knob(&b[2].freq, "HMF FREQ", "The high mid bell's centre"),
                    Cell::Knob(&b[2].gain, "HMF GAIN", "Lifts or cuts around the centre"),
                    Cell::Knob(&b[2].q, "HMF Q", "How narrow the bell is"),
                    Cell::Knob(&b[3].freq, "HF FREQ", "The high shelf's corner"),
                    Cell::Knob(&b[3].gain, "HF GAIN", "Lifts or cuts everything above the corner"),
                    Cell::Empty,
                ],
            ),
            Section::Compressor if !advanced => (
                Some(&params.compressor_on),
                vec![
                    Cell::Knob(&params.threshold, "THRESHOLD", "The level where compression starts. The colour sets the knee"),
                    Cell::Knob(&params.ratio, "RATIO", "How much the level over the threshold is turned down"),
                    Cell::Empty,
                ],
            ),
            Section::Compressor => (
                Some(&params.compressor_on),
                vec![
                    Cell::Knob(&params.threshold, "THRESHOLD", "The level where compression starts. The colour sets the knee"),
                    Cell::Knob(&params.ratio, "RATIO", "How much the level over the threshold is turned down"),
                    Cell::Knob(&params.blend, "BLEND", "How much of the compression you hear: below 100 % the uncompressed sound is mixed back in"),
                    Cell::Knob(&params.attack, "ATTACK", "How fast the gain reduction starts"),
                    Cell::Knob(&params.release, "RELEASE", "How fast it lets go"),
                    Cell::Toggle(&params.two_stage, "2-STAGE", "Short peaks let go fast, and longer squeezes at the release time"),
                    Cell::Knob(
                        &params.makeup,
                        "MAKEUP",
                        if auto_makeup { "Auto makeup is on: half the gain reduction at 0 dBFS" } else { "Gain after compression" },
                    ),
                    Cell::Toggle(&params.auto_makeup, "AUTO", "Sets the makeup gain from the threshold and ratio"),
                    Cell::Toggle(&params.rms, "RMS", "Follows loudness rather than peaks, whatever the colour does"),
                ],
            ),
            Section::Colour => (
                Some(&params.colour_on),
                vec![
                    Cell::Knob(
                        &params.colour_amount,
                        "AMOUNT",
                        "How hard the colour stage drives: its harmonics, low bump and top. At 0 % it is untouched",
                    ),
                    // The character's name, drawn below.
                    Cell::Empty,
                    Cell::Empty,
                ],
            ),
            Section::Output if !advanced => (
                None,
                vec![Cell::Knob(&params.output, "OUTPUT", "The level out of the strip"), Cell::Empty, Cell::Empty],
            ),
            Section::Output => (
                None,
                vec![
                    Cell::Knob(&params.output, "OUTPUT", "The level out of the strip"),
                    Cell::Knob(&params.pan, "BALANCE", "Turns the other side down"),
                    Cell::Knob(&params.width, "WIDTH", "0 % is mono, 100 % leaves the stereo image alone, 200 % widens it"),
                ],
            ),
        };
        section_box(ui, setter, area, layout, bypass, &cells, params, p);
    }
}

#[allow(clippy::too_many_arguments)]
fn section_box(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    rect: Rect,
    layout: &Layout,
    bypass: Option<&BoolParam>,
    cells: &[Cell],
    params: &StripParams,
    p: &Palette,
) {
    let section = layout.section;
    let colour = p.accent;
    let on = bypass.is_none_or(|b| b.value());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, p.panel);
    // The colour tag: a stripe along the top.
    painter.rect_filled(
        Rect::from_min_size(rect.min, Vec2::new(rect.width(), 4.0)),
        egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 },
        if on { colour } else { colour.gamma_multiply(0.35) },
    );

    let header = Rect::from_min_size(rect.min + Vec2::new(0.0, 4.0), Vec2::new(rect.width(), 28.0));
    painter.text(
        Pos2::new(header.left() + 10.0, header.center().y),
        Align2::LEFT_CENTER,
        section.title(),
        FontId::proportional(11.5),
        if on { p.text } else { p.dim },
    );
    if let Some(bypass) = bypass {
        let centre = Pos2::new(header.right() - 13.0, header.center().y);
        let response = ui
            .interact(Rect::from_center_size(centre, Vec2::splat(20.0)), ui.scope_id().with(bypass.name()), Sense::click())
            .on_hover_text(if on { "On. Click to bypass this section" } else { "Bypassed. Click to turn this section on" });
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, format!("{} section", section.title()))
        });
        if response.clicked() {
            set(setter, bypass, !on);
        }
        power_button(&painter, centre, on, response.hovered(), colour, p);
        if response.has_focus() {
            focus_ring(&painter, centre, 9.0, p);
        }
    }

    let body = Rect::from_min_max(Pos2::new(rect.left(), header.bottom() + 4.0), rect.max - Vec2::new(0.0, 6.0));
    let cell_w = body.width() / layout.columns as f32;
    let cell_h = body.height() / layout.rows as f32;
    for (i, cell) in cells.iter().enumerate() {
        let (col, row) = (i % layout.columns, i / layout.columns);
        let area = Rect::from_min_size(
            Pos2::new(body.left() + cell_w * col as f32, body.top() + cell_h * row as f32),
            Vec2::new(cell_w, cell_h),
        );
        match cell {
            Cell::Knob(param, label, hover) => {
                let active = on && knob_active(params, param);
                knob(ui, setter, param, label, hover, active, colour, area, p);
            }
            Cell::Toggle(param, label, hover) => {
                toggle(ui, setter, param, label, hover, on, colour, area, p);
            }
            Cell::Empty => {}
        }
    }
    // The filters' second switch sits beside the first.
    if section == Section::Filters {
        let area = Rect::from_min_size(Pos2::new(body.left(), body.top() + cell_h * 2.0), Vec2::new(cell_w, cell_h));
        let (left, right) = (
            Rect::from_min_max(area.min, Pos2::new(area.center().x, area.bottom())),
            Rect::from_min_max(Pos2::new(area.center().x, area.top()), area.max),
        );
        toggle(ui, setter, &params.high_pass_on, "HP", "Turns the high-pass filter on or off", on, colour, left, p);
        toggle(ui, setter, &params.low_pass_on, "LP", "Turns the low-pass filter on or off", on, colour, right, p);
    }
    // The colour section names its character, which the top bar picks.
    if section == Section::Colour {
        let character = params.colour.value();
        let centre = Pos2::new(body.center().x, body.top() + cell_h * 1.25);
        painter.text(centre, Align2::CENTER_CENTER, character.name().to_uppercase(), FontId::proportional(14.0), if on { colour } else { p.dim });
        let active = on && params.colour_amount.value() > 0.0;
        let note = if active { "active" } else if on { "turn it up" } else { "bypassed" };
        painter.text(centre + Vec2::new(0.0, 18.0), Align2::CENTER_CENTER, note, FontId::proportional(10.5), p.label);
    }
}

/// Whether a knob does anything with the switches as they are.
fn knob_active(params: &StripParams, param: &FloatParam) -> bool {
    if std::ptr::eq(param, &params.high_pass_freq) {
        params.high_pass_on.value()
    } else if std::ptr::eq(param, &params.low_pass_freq) {
        params.low_pass_on.value()
    } else if std::ptr::eq(param, &params.makeup) {
        !params.auto_makeup.value()
    } else {
        true
    }
}

fn power_button(painter: &egui::Painter, centre: Pos2, on: bool, hovered: bool, colour: Color32, p: &Palette) {
    let ring = if on { colour } else if hovered { p.label } else { p.dim };
    if on {
        painter.circle_filled(centre, 9.0, colour.gamma_multiply(0.25));
    }
    // A power symbol: an open ring with a bar through the gap.
    let points: Vec<Pos2> = (0..=24)
        .map(|i| {
            let a = -PI / 2.0 + 0.6 + (2.0 * PI - 1.2) * i as f32 / 24.0;
            centre + Vec2::angled(a) * 6.0
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(1.8, ring)));
    painter.line_segment([centre - Vec2::new(0.0, 8.0), centre - Vec2::new(0.0, 1.5)], Stroke::new(1.8, ring));
}

#[allow(clippy::too_many_arguments)]
fn toggle(ui: &mut egui::Ui, setter: &ParamSetter, param: &BoolParam, label: &str, hover: &str, enabled: bool, colour: Color32, area: Rect, p: &Palette) {
    let width = (area.width() - 6.0).min(84.0);
    let rect = Rect::from_center_size(Pos2::new(area.center().x, area.top() + 22.0), Vec2::new(width, 24.0));
    let response = ui.interact(rect, ui.scope_id().with(param.name()), Sense::click()).on_hover_text(hover);
    let lit = param.value();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, lit, param.name()));
    if response.clicked() {
        set(setter, param, !lit);
    }
    let painter = ui.painter();
    let fill = if lit && enabled {
        colour
    } else if lit {
        colour.gamma_multiply(0.4)
    } else if response.hovered() {
        p.knob_hover
    } else {
        p.well
    };
    painter.rect_filled(rect, 4.0, fill);
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, p.grid), StrokeKind::Inside);
    if response.has_focus() {
        painter.rect_stroke(rect.expand(2.0), 5.0, Stroke::new(2.0, p.text), StrokeKind::Outside);
    }
    let text = if lit && enabled { p.background } else { p.label };
    painter.text(rect.center(), Align2::CENTER_CENTER, label, FontId::proportional(12.0), text);
}


/// The outline a focused control draws, so a keyboard user can see where focus is (ADR 0022).
fn focus_ring(painter: &egui::Painter, centre: Pos2, radius: f32, p: &Palette) {
    painter.circle_stroke(centre, radius + 2.0, Stroke::new(2.0, p.text));
}

/// A knob with its name and value under it. Drag up and down to turn it (hold Shift for fine
/// steps), double-click to reset it.
/// With keyboard focus, the arrow keys step it and Page Up and Page Down step it further.
#[allow(clippy::too_many_arguments)]
fn knob(ui: &mut egui::Ui, setter: &ParamSetter, param: &FloatParam, label: &str, hover: &str, enabled: bool, colour: Color32, area: Rect, p: &Palette) {
    let size = (area.height() - 34.0).clamp(24.0, 44.0).min(area.width() - 10.0);
    let knob_rect = Rect::from_center_size(Pos2::new(area.center().x, area.top() + 2.0 + size / 2.0), Vec2::splat(size));
    let id = ui.scope_id().with(param.name());
    let response = ui.interact(knob_rect, id, Sense::click_and_drag()).on_hover_text(hover);

    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, enabled, format!("{}: {param}", param.name()))
    });
    if response.has_focus() {
        keep_arrows(ui, id);
        let from = param.unmodulated_normalized_value();
        let current = param.preview_plain(from);
        let to = stepped(from, key_step(ui), |n| param.preview_plain(n) != current);
        if to != from {
            setter.begin_set_parameter(param);
            setter.set_parameter_normalized(param, to);
            setter.end_set_parameter(param);
        }
    }

    if response.double_clicked() {
        set(setter, param, param.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(param);
        ui.data_mut(|d| d.insert_temp(id, param.unmodulated_normalized_value()));
    } else if response.dragged() {
        // Accumulate the drag separately, since the parameter rounds to its step size.
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = -response.drag_delta().y / if fine { 1000.0 } else { 200.0 };
        let normalized = ui.data_mut(|d| {
            let value = d.get_temp_mut_or(id, param.unmodulated_normalized_value());
            *value = (*value + delta).clamp(0.0, 1.0);
            *value
        });
        setter.set_parameter_normalized(param, normalized);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
    }

    let painter = ui.painter();
    let centre = knob_rect.center();
    let radius = size / 2.0 - 3.0;
    let (start, sweep) = (0.75 * PI, 1.5 * PI);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| centre + Vec2::angled(start + sweep * (from + (to - from) * i as f32 / 32.0)) * radius)
            .collect()
    };
    let value = param.unmodulated_normalized_value();
    // Knobs whose range has zero inside it, like the gains and the balance, fill from zero.
    let zero = param.preview_normalized(0.0);
    let origin = if zero > 0.0 && zero < 1.0 && param.preview_plain(zero) == 0.0 { zero } else { 0.0 };
    let accent = if enabled { colour } else { p.dim };
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(4.0, p.grid)));
    painter.add(Shape::line(arc(origin.min(value), origin.max(value)), Stroke::new(4.0, accent)));
    let hovered = response.hovered() || response.dragged();
    painter.circle_filled(centre, radius - 6.0, if hovered { p.knob_hover } else { p.knob });
    if response.has_focus() {
        focus_ring(painter, centre, radius, p);
    }
    let angle = start + sweep * value;
    painter.line_segment(
        [centre + Vec2::angled(angle) * (radius - 14.0).max(2.0), centre + Vec2::angled(angle) * (radius - 7.0)],
        Stroke::new(2.5, if enabled { p.pointer } else { p.dim }),
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 3.0),
        Align2::CENTER_TOP,
        label,
        FontId::proportional(11.0),
        if enabled { p.text } else { p.dim },
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 17.0),
        Align2::CENTER_TOP,
        param.to_string(),
        FontId::proportional(11.0),
        if enabled { p.label } else { p.dim },
    );
}

/// The filters and the EQ's combined frequency response, in the EQ's colour.
#[allow(clippy::too_many_arguments)]
fn response_graph(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &StripParams, shared: &Shared, advanced: bool, p: &Palette) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, p.well);
    let plot = Rect::from_min_max(rect.min + Vec2::new(40.0, 24.0), rect.max - Vec2::new(12.0, 20.0));
    let span = (GRAPH_MAX_HZ / GRAPH_MIN_HZ).ln();
    let x_of = |hz: f32| plot.left() + (hz / GRAPH_MIN_HZ).ln() / span * plot.width();
    let hz_of = |x: f32| GRAPH_MIN_HZ * ((x - plot.left()) / plot.width() * span).exp();
    let y_of = |db: f32| plot.center().y - db.clamp(-GRAPH_DB, GRAPH_DB) / GRAPH_DB * plot.height() / 2.0;
    let faint = Stroke::new(1.0, p.grid.gamma_multiply(0.6));
    for hz in [50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0] {
        let x = x_of(hz);
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], faint);
        let text = if hz >= 1_000.0 { format!("{}k", hz / 1_000.0) } else { format!("{hz}") };
        painter.text(Pos2::new(x, plot.bottom() + 3.0), Align2::CENTER_TOP, text, FontId::proportional(10.0), p.dim);
    }
    for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        let y = y_of(db);
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], if db == 0.0 { Stroke::new(1.0, p.grid) } else { faint });
        painter.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, format!("{db:+.0}"), FontId::proportional(10.0), p.dim);
    }

    let sample_rate = shared.sample_rate.load(Ordering::Relaxed);
    let settings = params.target_settings();
    let mut stages: Vec<Coefs> = Vec::with_capacity(6);
    if settings.filters_on {
        if settings.high_pass_on {
            stages.push(Coefs::design(&settings.high_pass(), sample_rate));
        }
        if settings.low_pass_on {
            stages.push(Coefs::design(&settings.low_pass(), sample_rate));
        }
    }
    if settings.eq_on {
        stages.extend((0..BANDS).map(|i| Coefs::design(&settings.band(i), sample_rate)));
    }
    let colour = p.accent;
    let points: Vec<Pos2> = (0..=(plot.width() as usize / 2))
        .map(|i| {
            let x = plot.left() + i as f32 * 2.0;
            let hz = hz_of(x);
            let db: f32 = stages.iter().map(|c| c.magnitude_db(hz, sample_rate)).sum();
            Pos2::new(x, y_of(db))
        })
        .collect();
    let zero = y_of(0.0);
    for pair in points.windows(2) {
        let mesh = vec![pair[0], pair[1], Pos2::new(pair[1].x, zero), Pos2::new(pair[0].x, zero)];
        painter.add(Shape::convex_polygon(mesh, colour.gamma_multiply(0.12), Stroke::NONE));
    }
    painter.add(Shape::line(points, Stroke::new(2.0, if stages.is_empty() { p.dim } else { colour })));
    if settings.eq_on {
        for i in 0..BANDS {
            let band = settings.bands[i];
            painter.circle_filled(Pos2::new(x_of(band.freq), y_of(band.gain_db)), 4.0, colour);
        }
    }

    painter.text(rect.left_top() + Vec2::new(12.0, 6.0), Align2::LEFT_TOP, "FILTERS + EQ", FontId::proportional(12.0), p.label);
    // The header's right side: the order switch in the advanced view. The simple view shows the
    // order, or a warning when a control it hides is shaping the sound.
    let header = Rect::from_min_max(rect.left_top() + Vec2::new(120.0, 3.0), Pos2::new(rect.right() - 12.0, rect.top() + 23.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(header).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let ui = &mut child;
    let hidden = if advanced { Vec::new() } else { params.hidden_changes() };
    if advanced {
        let order = params.order.value();
        let hover = "Whether the EQ shapes the sound before the compressor hears it, or after";
        for (value, text) in [(OrderParam::CompressorThenEq, "COMP > EQ"), (OrderParam::EqThenCompressor, "EQ > COMP")] {
            if ui.add_sized([84.0, 18.0], egui::Button::selectable(order == value, text)).on_hover_text(hover).clicked() {
                set(setter, &params.order, value);
            }
        }
        ui.label(RichText::new("ORDER").size(12.0).color(p.label)).on_hover_text(hover);
    } else if hidden.is_empty() {
        let order = match settings.order {
            Order::EqThenCompressor => "EQ > COMPRESSOR",
            Order::CompressorThenEq => "COMPRESSOR > EQ",
        };
        ui.label(RichText::new(order).size(12.0).color(p.dim));
    } else {
        let text = format!("Also set in Advanced: {}", hidden.join(", "));
        let label = egui::Label::new(RichText::new(text).size(12.0).color(p.reduction)).truncate().sense(Sense::click());
        if ui.add(label).on_hover_text("These controls are hidden here but still shape the sound. Click to show them").clicked() {
            params.advanced_view.store(true, Ordering::Relaxed);
        }
    }
}

/// Input and output peak meters, with the gate's and the compressor's gain reduction between.
fn meter_bridge(ui: &mut egui::Ui, rect: Rect, meters: &Meters, shared: &Shared, p: &Palette) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, p.panel);
    let channels = shared.channels.load(Ordering::Relaxed).clamp(1, 2);
    let bars = Rect::from_min_max(rect.min + Vec2::new(10.0, 34.0), rect.max - Vec2::new(10.0, 30.0));
    let column = bars.width() / 4.0;
    let y_of_level = |db: f32| bars.bottom() - ((db - METER_MIN) / (METER_MAX - METER_MIN)).clamp(0.0, 1.0) * bars.height();

    let level_meter = |index: usize, title: &str, values: &[f32; 2], colour: Color32| {
        let area = Rect::from_min_size(Pos2::new(bars.left() + column * index as f32, bars.top()), Vec2::new(column, bars.height()));
        let width = (column - 14.0) / channels as f32;
        for (c, &db) in values[..channels].iter().enumerate() {
            let left = area.left() + 6.0 + c as f32 * (width + 3.0);
            let bar = Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(left + width - 3.0, area.bottom()));
            painter.rect_filled(bar, 2.0, p.well);
            let fill = Rect::from_min_max(Pos2::new(bar.left(), y_of_level(db)), bar.max);
            let colour = if db > 0.0 { p.hot } else if db > -6.0 { p.warn } else { colour };
            painter.rect_filled(fill, 2.0, colour);
        }
        let y0 = y_of_level(0.0);
        painter.line_segment([Pos2::new(area.left() + 3.0, y0), Pos2::new(area.right() - 3.0, y0)], Stroke::new(1.0, p.label));
        painter.text(Pos2::new(area.center().x, rect.top() + 12.0), Align2::CENTER_TOP, title, FontId::proportional(12.0), p.label);
        let peak = values[..channels].iter().copied().fold(FLOOR_DB, f32::max);
        let text = if peak <= METER_MIN { "-∞".to_owned() } else { format!("{peak:.1}") };
        painter.text(Pos2::new(area.center().x, rect.bottom() - 10.0), Align2::CENTER_BOTTOM, text, FontId::proportional(12.0), p.text);
    };
    level_meter(0, "IN", &meters.input, p.accent);
    level_meter(3, "OUT", &meters.output, p.accent);

    // Gain reduction hangs from the top.
    let reduction_meter = |index: usize, title: &str, db: f32, colour: Color32| {
        let area = Rect::from_min_size(Pos2::new(bars.left() + column * index as f32, bars.top()), Vec2::new(column, bars.height()));
        let bar = Rect::from_center_size(area.center(), Vec2::new(column - 22.0, area.height()));
        painter.rect_filled(bar, 2.0, p.well);
        let depth = (-db).clamp(0.0, REDUCTION_RANGE) / REDUCTION_RANGE * bar.height();
        painter.rect_filled(Rect::from_min_max(bar.min, Pos2::new(bar.right(), bar.top() + depth)), 2.0, colour);
        for mark in [6.0, 12.0, 18.0] {
            let y = bar.top() + mark / REDUCTION_RANGE * bar.height();
            painter.line_segment([Pos2::new(bar.left() - 4.0, y), Pos2::new(bar.left(), y)], Stroke::new(1.0, p.dim));
        }
        painter.text(Pos2::new(area.center().x, rect.top() + 12.0), Align2::CENTER_TOP, title, FontId::proportional(12.0), p.label);
        let text = if db > -0.05 { "0.0".to_owned() } else { format!("{db:.1}") };
        painter.text(Pos2::new(area.center().x, rect.bottom() - 10.0), Align2::CENTER_BOTTOM, text, FontId::proportional(12.0), colour);
    };
    reduction_meter(1, "GATE", meters.gate, p.reduction);
    reduction_meter(2, "GR", meters.compressor, p.reduction);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::{contrast, delta_e, simulate};

    fn rgb(c: Color32) -> [u8; 3] {
        [c.r(), c.g(), c.b()]
    }

    /// WCAG AA for text this size, on everything text is drawn on (ADR 0022).
    #[test]
    fn the_text_colours_pass_contrast() {
        let p = &PALETTE;
        for (name, text) in [("text", p.text), ("label", p.label), ("dim", p.dim), ("reduction", p.reduction)] {
            for back in [p.background, p.panel, p.well] {
                let ratio = contrast(rgb(text), rgb(back));
                assert!(ratio >= 4.5, "{name} on {back:?}: {ratio:.2}");
            }
        }
    }

    /// The level meters' three colours must stay apart without red-green vision.
    #[test]
    fn the_meter_colours_differ_under_colour_vision_deficiency() {
        let p = &PALETTE;
        for kind in ["protan", "deutan", "tritan"] {
            for (a, b) in [(p.accent, p.warn), (p.warn, p.hot), (p.accent, p.hot)] {
                let d = delta_e(simulate(rgb(a), kind), simulate(rgb(b), kind));
                assert!(d > 10.0, "{kind}: {a:?} and {b:?} are {d:.1} apart");
            }
        }
    }
}
