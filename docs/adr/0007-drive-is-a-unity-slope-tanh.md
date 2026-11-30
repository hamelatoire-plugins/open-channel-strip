---
status: accepted (built)
---

# The drive is a tanh soft clipper with a slope of one at zero

The drive section is `tanh(g·x) / g` with a dry/wet mix (`src/saturation.rs`). Dividing by the drive gain `g` keeps the slope at one around zero, so quiet parts keep their level, and turning the drive up only rounds the peaks off harder: more drive means more harmonics, not a louder signal to compensate for. The curve is symmetric, so it adds odd harmonics and no DC offset.

## Considered Options

- **A tube-style asymmetric curve:** adds even harmonics, but needs a DC blocker, and is closer to Open Saturator's job.
- **Oversampling:** removes the aliasing of hard drive, at the cost of CPU and latency. The drive is meant to be gentle, up to 24 dB, where the aliasing stays well under the harmonics it adds.

## Consequences

- At full drive on loud, bright material some aliasing can be heard. If that becomes a problem, oversample this section and report its latency.
