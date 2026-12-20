//! Keyboard control and the contrast arithmetic for the editor (ADR 0022).
//!
//! The editor draws its own controls, so the keyboard handling and the checks on the colours
//! live here, away from the painting. The palette itself stays in `editor.rs`; its tests sit
//! beside it so they read the real constants.

use egui::{EventFilter, Id, Key, Ui};

/// Where a keyboard step of `delta` takes a control at `from` (both normalized). A stepped or
/// steeply skewed range can round a small step back to where it started, so the step grows until
/// `moves` says the value changed or the end of the range is reached.
pub fn stepped(from: f32, delta: f32, moves: impl Fn(f32) -> bool) -> f32 {
    let mut to = from;
    loop {
        to = (to + delta).clamp(0.0, 1.0);
        if delta == 0.0 || moves(to) || to <= 0.0 || to >= 1.0 {
            return to;
        }
    }
}

/// Keeps the arrow keys on a focused control, so egui doesn't also move focus with them.
pub fn keep_arrows(ui: &Ui, id: Id) {
    let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
}

/// The change in a control's normalized value for one arrow press.
pub const KEY_STEP: f32 = 0.01;

/// The change a focused knob or slider takes from the keyboard this frame, as a normalized
/// delta. Arrow keys step it, Page Up and Page Down step it ten times as far, and Shift steps
/// a tenth as far (the same fine steps the mouse gets from Shift). Callers check focus first.
pub fn key_step(ui: &Ui) -> f32 {
    ui.input(|i| {
        let mut steps = 0.0;
        if i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowRight) {
            steps += 1.0;
        }
        if i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowLeft) {
            steps -= 1.0;
        }
        if i.key_pressed(Key::PageUp) {
            steps += 10.0;
        }
        if i.key_pressed(Key::PageDown) {
            steps -= 10.0;
        }
        let fine = if i.modifiers.shift { 0.1 } else { 1.0 };
        steps * KEY_STEP * fine
    })
}

/// WCAG 2.x relative luminance of an sRGB colour.
#[cfg(test)]
pub fn luminance(c: [u8; 3]) -> f64 {
    let lin = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
}

/// WCAG contrast ratio between two colours, from 1 to 21.
#[cfg(test)]
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Machado, Oliveira and Fernandes (2009) colour-vision simulation at severity 1.0, in linear
/// RGB. `kind` is `"protan"`, `"deutan"` or `"tritan"`.
#[cfg(test)]
pub fn simulate(c: [u8; 3], kind: &str) -> [f64; 3] {
    let m: [[f64; 3]; 3] = match kind {
        "protan" => [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
        "deutan" => [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]],
        _ => [[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]],
    };
    let lin = linear(c);
    [0, 1, 2].map(|i| (m[i][0] * lin[0] + m[i][1] * lin[1] + m[i][2] * lin[2]).clamp(0.0, 1.0))
}

/// The linear-light values of an sRGB colour.
#[cfg(test)]
pub fn linear(c: [u8; 3]) -> [f64; 3] {
    let f = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    [f(c[0]), f(c[1]), f(c[2])]
}

/// CIE L*a*b* of a linear-light colour.
#[cfg(test)]
pub fn lab(rgb_lin: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb_lin;
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// CIE76 colour difference between two linear-light colours.
#[cfg(test)]
pub fn delta_e(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (la, lb) = (lab(a), lab(b));
    ((la[0] - lb[0]).powi(2) + (la[1] - lb[1]).powi(2) + (la[2] - lb[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_on_white_is_21_to_1() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
    }

    /// egui moves focus with the arrow keys unless the focused control keeps them.
    #[test]
    fn arrows_step_a_focused_control_and_leave_focus_on_it() {
        let ctx = egui::Context::default();
        let (first, second) = (Id::unique("first"), Id::unique("second"));
        let frame = |key: Option<Key>| {
            let mut input = egui::RawInput::default();
            input.events.extend(key.map(|key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }));
            let mut step = 0.0;
            let mut focused = false;
            let mut output = ctx.run_ui(input, |ui| {
                for (id, x) in [(first, 0.0), (second, 50.0)] {
                    let rect = egui::Rect::from_min_size(egui::pos2(x, 0.0), egui::vec2(20.0, 20.0));
                    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
                    if id == first && response.has_focus() {
                        focused = true;
                        keep_arrows(ui, id);
                        step = key_step(ui);
                    }
                }
            });
            output.textures_delta.clear();
            (focused, step)
        };
        frame(None);
        ctx.memory_mut(|m| m.request_focus(first));
        frame(None);
        for key in [Key::ArrowRight, Key::ArrowRight, Key::ArrowDown] {
            let (focused, step) = frame(Some(key));
            assert!(focused && step != 0.0, "{key:?}: {focused} {step}");
        }
        assert!(frame(None).0, "still focused");
    }

    #[test]
    fn a_keyboard_step_grows_until_the_value_changes() {
        // A value that only changes every tenth of the range.
        let snap = |n: f32| (n * 10.0).round();
        let to = stepped(0.0, 0.01, |n| snap(n) != snap(0.0));
        assert_eq!(snap(to), 1.0);
        let to = stepped(1.0, -0.01, |n| snap(n) != snap(1.0));
        assert_eq!(snap(to), 9.0);
        assert_eq!(stepped(0.5, 0.01, |_| true), 0.51);
        assert_eq!(stepped(1.0, 0.01, |_| false), 1.0, "stops at the end");
    }
}
