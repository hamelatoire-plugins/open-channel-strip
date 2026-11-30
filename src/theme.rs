//! The window's colours (ADR 0009).
//!
//! A [`Theme`] is what the user picks: a base (the family's navy, a neutral dark or a light
//! one), an accent (the family's blue, four console cap colours, or any colour from the picker),
//! and a colour tag for each section. It is saved with the plugin's state, not as a parameter,
//! so it comes back with the project and never shows up as automation. A [`Palette`] is every
//! colour the editor draws with, worked out from a theme.

use egui::Color32;
use serde::{Deserialize, Serialize};

/// The window's background and text colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Base {
    /// The family's dark navy, the same as the other plugins.
    #[default]
    Family,
    /// Neutral greys.
    Dark,
    /// A light console faceplate.
    Light,
}

impl Base {
    pub const ALL: [Base; 3] = [Base::Family, Base::Dark, Base::Light];

    pub fn name(self) -> &'static str {
        match self {
            Base::Family => "Family",
            Base::Dark => "Dark",
            Base::Light => "Light",
        }
    }
}

/// The colour of knob arcs, lit switches, headers and meter bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Accent {
    /// The family's blue.
    #[default]
    Family,
    Blue,
    Red,
    Green,
    Amber,
    /// The theme's custom colour.
    Custom,
}

impl Accent {
    pub const ALL: [Accent; 6] = [Accent::Family, Accent::Blue, Accent::Red, Accent::Green, Accent::Amber, Accent::Custom];

    pub fn name(self) -> &'static str {
        match self {
            Accent::Family => "Family",
            Accent::Blue => "Console blue",
            Accent::Red => "Console red",
            Accent::Green => "Console green",
            Accent::Amber => "Console amber",
            Accent::Custom => "Custom",
        }
    }
}

/// A section's colour tag, like the coloured knob caps on a console.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Tag {
    /// The theme's accent.
    #[default]
    Accent,
    Blue,
    Red,
    Green,
    Amber,
    Purple,
    Grey,
}

impl Tag {
    pub const ALL: [Tag; 7] = [Tag::Accent, Tag::Blue, Tag::Red, Tag::Green, Tag::Amber, Tag::Purple, Tag::Grey];

    pub fn name(self) -> &'static str {
        match self {
            Tag::Accent => "Accent",
            Tag::Blue => "Blue",
            Tag::Red => "Red",
            Tag::Green => "Green",
            Tag::Amber => "Amber",
            Tag::Purple => "Purple",
            Tag::Grey => "Grey",
        }
    }
}

/// The sections that carry a tag, in the order they appear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Input,
    Filters,
    Gate,
    Eq,
    Compressor,
    Drive,
    Output,
}

impl Section {
    pub const COUNT: usize = 7;
    pub const ALL: [Section; Section::COUNT] =
        [Section::Input, Section::Filters, Section::Gate, Section::Eq, Section::Compressor, Section::Drive, Section::Output];

    pub fn title(self) -> &'static str {
        match self {
            Section::Input => "INPUT",
            Section::Filters => "FILTERS",
            Section::Gate => "GATE",
            Section::Eq => "EQ",
            Section::Compressor => "COMPRESSOR",
            Section::Drive => "DRIVE",
            Section::Output => "OUTPUT",
        }
    }

    /// The tag "Colour-code" gives it: the colours a classic console uses for each group of
    /// knobs.
    pub fn classic_tag(self) -> Tag {
        match self {
            Section::Input => Tag::Grey,
            Section::Filters => Tag::Grey,
            Section::Gate => Tag::Green,
            Section::Eq => Tag::Blue,
            Section::Compressor => Tag::Amber,
            Section::Drive => Tag::Red,
            Section::Output => Tag::Accent,
        }
    }
}

/// What the user picked. Missing fields take their defaults, so a theme saved by an older
/// version still loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub base: Base,
    pub accent: Accent,
    /// The colour [`Accent::Custom`] uses, in sRGB.
    pub custom: [u8; 3],
    /// Each [`Section`]'s tag, in [`Section::ALL`]'s order.
    pub tags: [Tag; Section::COUNT],
}

impl Default for Theme {
    fn default() -> Self {
        Self { base: Base::Family, accent: Accent::Family, custom: [180, 120, 230], tags: [Tag::Accent; Section::COUNT] }
    }
}

/// The ready-made themes the editor offers in one click.
pub const PRESETS: [(&str, Base, Accent); 7] = [
    ("Family", Base::Family, Accent::Family),
    ("Dark", Base::Dark, Accent::Family),
    ("Light", Base::Light, Accent::Blue),
    ("Console blue", Base::Dark, Accent::Blue),
    ("Console red", Base::Dark, Accent::Red),
    ("Console green", Base::Dark, Accent::Green),
    ("Console amber", Base::Dark, Accent::Amber),
];

impl Theme {
    pub fn tag(&self, section: Section) -> Tag {
        self.tags[section as usize]
    }

    /// Whether the sections are tagged the classic console way.
    pub fn colour_coded(&self) -> bool {
        Section::ALL.iter().all(|&s| self.tag(s) == s.classic_tag())
    }

    pub fn set_colour_coded(&mut self, on: bool) {
        for s in Section::ALL {
            self.tags[s as usize] = if on { s.classic_tag() } else { Tag::Accent };
        }
    }

    /// The accent colour, before it is adjusted for the base.
    pub fn accent_colour(&self) -> Color32 {
        match self.accent {
            Accent::Family => Color32::from_rgb(72, 176, 235),
            Accent::Blue => Color32::from_rgb(70, 125, 230),
            Accent::Red => Color32::from_rgb(225, 70, 60),
            Accent::Green => Color32::from_rgb(70, 180, 95),
            Accent::Amber => Color32::from_rgb(240, 170, 40),
            Accent::Custom => Color32::from_rgb(self.custom[0], self.custom[1], self.custom[2]),
        }
    }

    pub fn palette(&self) -> Palette {
        Palette::new(self)
    }
}

/// Every colour the editor draws with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub background: Color32,
    pub panel: Color32,
    /// Behind meters and graphs.
    pub well: Color32,
    pub grid: Color32,
    pub text: Color32,
    pub label: Color32,
    pub dim: Color32,
    pub knob: Color32,
    pub knob_hover: Color32,
    pub pointer: Color32,
    pub accent: Color32,
    /// Meter colours near and over full scale.
    pub warn: Color32,
    pub hot: Color32,
    tags: [Color32; Section::COUNT],
}

impl Palette {
    pub fn new(theme: &Theme) -> Self {
        let rgb = Color32::from_rgb;
        let (dark, background, panel, well, grid, text, label, dim, knob, knob_hover, pointer) = match theme.base {
            Base::Family => (
                true,
                rgb(18, 22, 28),
                rgb(27, 34, 43),
                rgb(13, 17, 23),
                rgb(44, 53, 66),
                Color32::from_gray(225),
                rgb(130, 142, 158),
                Color32::from_gray(88),
                Color32::from_gray(55),
                Color32::from_gray(70),
                Color32::WHITE,
            ),
            Base::Dark => (
                true,
                Color32::from_gray(20),
                Color32::from_gray(32),
                Color32::from_gray(12),
                Color32::from_gray(58),
                Color32::from_gray(228),
                Color32::from_gray(150),
                Color32::from_gray(92),
                Color32::from_gray(60),
                Color32::from_gray(76),
                Color32::WHITE,
            ),
            Base::Light => (
                false,
                rgb(222, 224, 228),
                rgb(240, 241, 243),
                rgb(208, 211, 217),
                rgb(180, 185, 193),
                Color32::from_gray(25),
                rgb(80, 88, 100),
                rgb(150, 155, 163),
                rgb(70, 74, 80),
                rgb(90, 95, 102),
                Color32::WHITE,
            ),
        };
        let fit = |c: Color32| if dark { lift(c) } else { darken(c) };
        let accent = fit(theme.accent_colour());
        let tag_colour = |tag: Tag| match tag {
            Tag::Accent => accent,
            Tag::Blue => fit(rgb(70, 125, 230)),
            Tag::Red => fit(rgb(225, 70, 60)),
            Tag::Green => fit(rgb(70, 180, 95)),
            Tag::Amber => fit(rgb(240, 170, 40)),
            Tag::Purple => fit(rgb(160, 110, 225)),
            Tag::Grey => if dark { rgb(160, 168, 180) } else { rgb(95, 102, 112) },
        };
        Self {
            dark,
            background,
            panel,
            well,
            grid,
            text,
            label,
            dim,
            knob,
            knob_hover,
            pointer,
            accent,
            warn: if dark { rgb(230, 200, 80) } else { rgb(190, 140, 0) },
            hot: if dark { rgb(235, 80, 70) } else { rgb(200, 40, 30) },
            tags: theme.tags.map(tag_colour),
        }
    }

    /// A section's tag colour.
    pub fn section(&self, section: Section) -> Color32 {
        self.tags[section as usize]
    }
}

/// The relative luminance of a colour (WCAG 2), 0 to 1.
pub fn luminance(c: Color32) -> f32 {
    let channel = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// The WCAG contrast ratio between two colours, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Lightens a colour until it is readable on a dark panel (a contrast of at least
/// [`MIN_CONTRAST`]), so even a very dark custom accent shows up.
fn lift(c: Color32) -> Color32 {
    let mut out = c;
    let mut t = 0.0;
    while contrast(out, Color32::from_gray(32)) < MIN_CONTRAST && t < 1.0 {
        t += 0.05;
        out = mix(c, Color32::WHITE, t);
    }
    out
}

/// Darkens a colour until it is readable on a light background.
fn darken(c: Color32) -> Color32 {
    let mut out = c;
    let mut t = 0.0;
    while contrast(out, Color32::from_gray(240)) < MIN_CONTRAST && t < 1.0 {
        t += 0.05;
        out = mix(c, Color32::BLACK, t);
    }
    out
}

/// The least contrast an accent or tag colour gets against its panel: WCAG's 3:1 for graphics
/// and large text.
pub const MIN_CONTRAST: f32 = 3.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn every_theme() -> Vec<Theme> {
        let mut themes = vec![];
        for base in Base::ALL {
            for accent in Accent::ALL {
                for custom in [[0, 0, 0], [255, 255, 255], [20, 0, 60], [255, 240, 0]] {
                    for coded in [false, true] {
                        let mut theme = Theme { base, accent, custom, ..Theme::default() };
                        theme.set_colour_coded(coded);
                        themes.push(theme);
                    }
                }
            }
        }
        themes
    }

    #[test]
    fn the_default_is_the_family_look() {
        let p = Theme::default().palette();
        assert!(p.dark);
        assert_eq!(p.background, Color32::from_rgb(18, 22, 28));
        assert_eq!(p.accent, Color32::from_rgb(72, 176, 235));
        assert!(Section::ALL.iter().all(|&s| p.section(s) == p.accent));
    }

    #[test]
    fn text_is_readable_on_every_base() {
        for base in Base::ALL {
            let p = Theme { base, ..Theme::default() }.palette();
            for bg in [p.background, p.panel] {
                assert!(contrast(p.text, bg) >= 7.0, "{base:?} text");
                assert!(contrast(p.label, bg) >= 4.5, "{base:?} labels");
            }
        }
    }

    #[test]
    fn accents_and_tags_stand_out_whatever_the_custom_colour() {
        for theme in every_theme() {
            let p = theme.palette();
            for c in Section::ALL.map(|s| p.section(s)).into_iter().chain([p.accent]) {
                assert!(contrast(c, p.panel) >= MIN_CONTRAST - 0.2, "{theme:?}: {c:?} on {:?}", p.panel);
            }
        }
    }

    #[test]
    fn colour_coding_round_trips() {
        let mut theme = Theme::default();
        assert!(!theme.colour_coded());
        theme.set_colour_coded(true);
        assert!(theme.colour_coded());
        assert_eq!(theme.tag(Section::Compressor), Tag::Amber);
        theme.set_colour_coded(false);
        assert_eq!(theme, Theme::default());
    }

    #[test]
    fn a_theme_survives_saving_and_older_saves_still_load() {
        let mut theme = Theme { base: Base::Light, accent: Accent::Custom, custom: [12, 200, 99], ..Theme::default() };
        theme.tags[Section::Gate as usize] = Tag::Purple;
        let json = serde_json::to_string(&theme).unwrap();
        assert_eq!(serde_json::from_str::<Theme>(&json).unwrap(), theme);
        let partial: Theme = serde_json::from_str(r#"{"base":"Dark"}"#).unwrap();
        assert_eq!(partial, Theme { base: Base::Dark, ..Theme::default() });
    }
}
