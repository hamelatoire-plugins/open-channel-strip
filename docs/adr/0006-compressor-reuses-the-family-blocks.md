---
status: accepted (built)
---

# The compressor reuses the family's blocks

The compressor section is Open Compressor's design built from the same blocks, copied unchanged into `src/dynamics/`: a level detector per channel, fully linked, the soft-knee gain computer, and the attack and release envelope on the gain reduction in dB. The strip keeps the controls a console compressor has: threshold, ratio (up to ∞), attack, release, makeup and Auto makeup. There is no knee or detection knob: the colour (ADR 0009) sets them, from a 2 dB knee with peak detection for the American colour to a 12 dB knee with RMS detection for Tube. Clean is a 6 dB knee with peak detection. Auto makeup is Open Compressor's rule: half the gain reduction the curve applies to a full-scale input.

## Considered Options

- **Every option of Open Compressor (RMS detection, auto release, parallel mix, sidechain, lookahead):** that plugin exists for those. The strip's compressor needs to be quick to set.

## Consequences

- A fix to one of the blocks in Open Compressor should be copied here too, and the other way round.
- The GR meter shows the compressor's gain reduction only. The gate has its own meter.
