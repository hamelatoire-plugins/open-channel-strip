---
status: accepted (built)
---

# Compressor: blend, a two-stage release and an RMS switch

From Open Bass Pedalboard's compressor research (its ADR 0026), without the bass voicing. All three are new parameters whose defaults are the behaviour before them, so saved sessions and presets sound the same. This revisits ADR 0006, which left these options to Open Compressor.

- **Blend** (`comp_blend`, default 100 %): parallel compression. Below 100 % the uncompressed level is mixed back in. Makeup applies to the mix, and the GR meter reads the mix's reduction.
- **Two-stage release** (`comp_two_stage`, off): a 50 ms stage, and a slow stage at the Release time that builds over 400 ms, taking the deeper of the two. Short peaks let go fast and long squeezes slowly. Unlike the family's auto release, the Release knob still counts.
- **RMS** (`comp_rms`, off): the family's RMS detector (10 ms) whatever the colour's detector is. The pedalboard's 20 ms window and +2.5 dB calibration are tuned for bass and are not used, so it matches how the British, Tube and Tape colours already detect.

All three are in the advanced view only, and the simple view names them when they shape the sound (ADR 0014).

The blocks in `src/dynamics/` are unchanged: the two stages are two more `Ballistics`.

## Not ported

- **Gate hold and range** (its ADR 0039): the gate already has both (ADR 0005). Its mains-hum detector filtering is bass-specific.
- **Pre-warped EQ bands** (its ADR 0043): that solves a graphic EQ's band gains so the sum meets each slider. These four bands are parametric, with free frequencies and Q, and are meant to add. The filters already pre-warp their frequencies (ADR 0004).

The new controls need a listen on a voice, drums and a mix: the tests check levels and times only.
