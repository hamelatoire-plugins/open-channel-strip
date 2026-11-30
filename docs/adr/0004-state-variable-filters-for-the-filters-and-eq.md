---
status: accepted (built)
---

# The filters and EQ bands are trapezoidal state-variable filters

The high-pass, the low-pass and the four EQ bands are each one trapezoidal (TPT) state-variable filter whose outputs are mixed into the shape (`src/filter.rs`), the same structure as Open Parametric EQ's. The mix coefficients make the response exactly the RBJ Audio EQ Cookbook filter, while the structure stays stable and quiet when the knobs move the coefficients every sample. The knobs' frequencies and gains are smoothed over 30 ms, and a filter only redesigns itself when its settings change.

The shapes are fixed, as on a console: the filters are 12 dB/oct Butterworth, the outer bands are shelves, and the two mids are bells with a Q knob. The colour (ADR 0009) sets the shelves' Q and how the bells' Q follows the knob, for example proportional Q for the American colour. The editor draws the response from the same coefficients (`Coefs::magnitude_db`), and `the_drawn_response_is_the_measured_one` checks it against a sine through the filter.

## Considered Options

- **Direct-form biquads:** the cookbook's own form, but they click and can blow up when coefficients change quickly.
- **Selectable shapes and slopes per band:** that is Open Parametric EQ's job. A channel strip keeps its panel small.

## Consequences

- The bilinear transform bends the response near Nyquist: at 44.1 kHz a high shelf at 16 kHz is steeper than its analog counterpart.
