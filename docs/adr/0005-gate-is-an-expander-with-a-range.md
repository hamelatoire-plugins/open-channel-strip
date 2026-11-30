---
status: accepted (built)
---

# The gate is a downward expander with a range and hold

The gate section is a downward expander (`src/gate.rs`): under the threshold every dB the level falls takes `ratio` dB off the output, down to the range. A low ratio is a gentle expander for taming spill, and the top of the ratio knob (∞) makes it a gate. The level comes from a peak envelope with an instant attack and a 20 ms fall, linked across the channels, so a low note doesn't close it between cycles (`low_notes_do_not_chatter`). The gain opens with the attack time, holds for the hold time once the level drops under the threshold, then closes with the release time.

It runs after the filters, so the high-pass doubles as the gate's sidechain filter: kick spill that the high-pass removes doesn't open the gate.

## Considered Options

- **Open Gate's full design, with hysteresis, lookahead and an external sidechain:** a channel strip's gate is a utility. Open Gate stays the tool for difficult material, and leaving lookahead out keeps the strip at zero latency.

## Consequences

- The gate has no latency and no sidechain input, so with a slow attack a sharp transient loses a little of its start.
