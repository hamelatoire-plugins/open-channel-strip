---
status: accepted (built)
---

# The compressor reuses the family's blocks, with a fixed knee

The compressor section is Open Compressor's design built from the same blocks, copied unchanged into `src/dynamics/`: a peak detector per channel, fully linked, the soft-knee gain computer, and the attack and release envelope on the gain reduction in dB. The strip keeps the controls a console compressor has: threshold, ratio (up to ∞), attack, release, makeup and Auto makeup. The knee is fixed at 6 dB, soft enough to sound smooth on a voice or a bus without another knob. Auto makeup is Open Compressor's rule: half the gain reduction the curve applies to a full-scale input.

## Considered Options

- **Every option of Open Compressor (RMS detection, auto release, parallel mix, sidechain, lookahead):** that plugin exists for those. The strip's compressor needs to be quick to set.

## Consequences

- A fix to one of the blocks in Open Compressor should be copied here too, and the other way round.
- The GR meter shows the compressor's gain reduction only. The gate has its own meter.
