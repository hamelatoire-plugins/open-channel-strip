---
status: accepted (built)
---

# Colour themes are saved with the plugin's state, not as parameters

The window's colours can be changed (`src/theme.rs`). A theme has three parts:

- **A base:** the family's navy (the default, matching the other plugins), a neutral dark, or a light faceplate. It sets the background, panels, wells, text and egui's own widgets.
- **An accent:** the family's blue, console blue, red, green or amber, or any colour from a colour picker. It colours the knob arcs, lit switches, section stripes, the response curve and the meter bars.
- **A colour tag for each section** (input, filters, gate, EQ, compressor, drive, output), like the coloured knob caps on a console: the accent, or blue, red, green, amber, purple or grey. "Colour-code" gives every section its classic console colour in one click (grey filters, green gate, blue EQ, amber compressor, red drive), and clicking a section's dot moves it to the next tag. The gate and GR meters take their section's tag.

Seven presets in the Colours panel set the base and accent together: Family, Dark, Light, and Console blue, red, green and amber.

The theme is a `#[persist = "theme"]` field (`StripParams::theme`), serialised with serde inside the plugin's state. The host saves it with the project and restores it on load, but it isn't a parameter, so it never appears in automation lanes or generic parameter lists, and changing it doesn't mark an automation change. Only the editor reads it, so the `RwLock` around it is never touched on the audio thread. `Theme` uses `#[serde(default)]`, so a theme saved by an older version, missing newer fields, still loads.

Every colour the editor draws comes from a `Palette` worked out from the theme, so there are no hard-coded colours left in the drawing code. An accent or tag is lightened on dark bases and darkened on the light one until it reaches a 3:1 contrast with the panels (WCAG's level for graphics), so even a black or white custom colour stays visible. Tests check the contrast of every base, accent and tag, including extreme custom colours, and that the default palette is the family's.

## Considered Options

- **Theme as parameters (an enum parameter and RGB parameters):** they would be saved too, but would clutter automation and generic editors, and a host could automate the window's colour.
- **A global setting file shared by every instance:** one look everywhere, but projects moved to another machine would lose it, and different tracks couldn't be told apart by colour. Per-instance colours make the strip on the vocal look different from the one on the drums.

## Consequences

- Changing a theme in the window doesn't mark the project as changed in some hosts until a parameter also changes, since it isn't a parameter. Saving the project still saves it.
- Rename a `Base`, `Accent` or `Tag` variant and older projects lose that choice and fall back to the default: add new variants beside the old ones.
