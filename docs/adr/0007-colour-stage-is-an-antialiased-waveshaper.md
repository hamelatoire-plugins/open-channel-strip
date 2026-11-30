---
status: accepted (built)
---

# The colour stage is a waveshaper with antiderivative antialiasing

The colour stage (`colour::ColourStage`) sits after the dynamics, where a console's output transformer and line amp would be. It runs the signal through

```text
f(x) = (tanh(g·x) + e·tanh²(g·x)) / g
```

then a DC blocker (8 Hz), then the character's tilt: a low bell (the bump) and a high shelf, both scaled by the amount (ADR 0009). The slope of `f` is one around zero, so quiet parts keep their level and the Amount only decides how hard the peaks round off: `g` is the character's maximum drive times the amount. The `tanh` term adds odd harmonics, and the `tanh²` term, weighted by the character's `e`, adds even ones (its offset is what the DC blocker removes). `f` is bounded for any input.

A waveshaper creates harmonics above Nyquist, which fold back as inharmonic aliases. The stage uses first-order antiderivative antialiasing (ADAA): each output is the mean of `f` over the step from the previous input to this one, `(F(x₁) − F(x₀)) / (x₁ − x₀)`, with `F` in closed form (`ln cosh(g·x)/g² + e·(x − tanh(g·x)/g)/g`) and computed in `f64`. `antialiasing_lowers_the_aliases` checks that a hard-driven 7 kHz sine has less than half the alias energy of the plain shaper.

At an amount of zero, or with the section off, the stage isn't run at all, so a Clean strip at zero amount passes the audio bit for bit. Turning it on fades in over 10 ms like the other sections (ADR 0003).

## Considered Options

- **Oversampling (2× or 4×) with linear-phase filters:** removes more aliasing, but adds latency the host must compensate, and a few times the CPU. The colour stage is meant to be heard as warmth, not distortion, where ADAA's reduction is enough.
- **Oversampling with minimum-phase IIR filters:** no reported latency, but phase shift at the top, and still more CPU than ADAA.
- **No antialiasing:** cheapest, but the aliases of a hard-driven bright source are clearly audible.

## Consequences

- The stage adds no latency, so the plugin still reports none. If oversampling is ever added, report its latency with `set_latency_samples`.
- ADAA delays the stage's output by half a sample and softens the very top a little (about 0.7 dB at 10 kHz at 48 kHz). That is part of the colour, so there is no dry/wet mix, which would comb filter against the half-sample delay.
