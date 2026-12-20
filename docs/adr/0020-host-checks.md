---
status: accepted (built)
---

# Host checks: the output doesn't depend on the block size, and validators run in CI

Ported from Open Bass Pedalboard (its ADRs 0069 and 0078).

- **Block size.** `src/host_tests.rs` drives the plugin's own block loop (`OpenChannelStrip::run`) with blocks of 1 to 4096 frames, stereo and mono, with controls moving part way, and requires identical output. The strip works sample by sample, so it passed without a change.
- **A section switched back on starts from silence.** A bypassed section doesn't run, so it kept its filter and envelope state from when it was switched off and played it on return.
- **Validators.** A `validate` job runs `clap-validator` on Windows and Linux and `pluginval` on Windows. It isn't in the ruleset and has `continue-on-error`, so it reports without blocking.
- **Latency.** The strip has none and never calls `set_latency_samples` (ADR 0007), so CLAP 1.2's rule that a change is only reported from `activate()` is already met. Anything that adds latency later must report it from `activate()` only, and never change it from a parameter.
