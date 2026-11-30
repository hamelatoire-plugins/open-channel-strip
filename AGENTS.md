# Open Channel Strip

A console-style channel strip plugin (VST3 and CLAP, plus an Audio Unit on macOS) in Rust, built with nice-plug and egui, with colour themes. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                              # filter, gate, compressor, drive, stereo, strip and theme tests
cargo xtask bundle channel_strip --release    # target/bundled/ChannelStrip.vst3 and .clap
cargo run --release --bin channel-strip-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, in more than one theme (at least Family and Light), since the tests only cover the processing and the palette. Listen to changes to the DSP on real material too (a voice, drums, a mix): the tests check levels, curves and time constants, not how it sounds.

## Where things are

- `src/strip.rs`: the sections wired together in console order, the EQ/compressor swap and the faded section switches (ADR 0003). `Settings` is everything the strip is set to.
- The sections, each with its own tests: `src/filter.rs` (state-variable filters, ADR 0004), `src/gate.rs` (ADR 0005), `src/dynamics/` (the family's compressor blocks, ADR 0006: keep them the same as Open Compressor's), `src/saturation.rs` (ADR 0007) and `src/stereo.rs` (ADR 0008).
- `src/theme.rs`: the colour settings and the `Palette` the editor draws with (ADR 0009).
- `src/lib.rs`: parameters, the persisted theme and what the editor reads. `src/editor.rs`: the window.

## Rules the code depends on

- **Real-time safe `process`:** allocate everything in `Strip::new`, and never lock on the audio thread. The theme's `RwLock` is only for the editor and the host's state saving; the audio thread never reads it. `assert_process_allocs` fails debug builds that allocate in `process`, and `processing_never_allocates` makes the same check in the tests; keep it passing.
- **No latency:** nothing in the strip delays the audio. Anything that would (lookahead, oversampling) must be reported to the host with `set_latency_samples`.
- **The curve the editor draws is the one applied:** both use `filter::Coefs`, and `the_drawn_response_is_the_measured_one` checks it.
- **Every colour comes from the `Palette`:** no hard-coded colours in `editor.rs` (apart from `text_on`, which picks black or white text for a lit switch), so every theme applies everywhere. A new colour goes in `Palette` with a value for each base, and in the contrast tests.
- **Saved identities are permanent:** hosts save the parameter `#[id]`s (including the EQ bands' `lf`/`lmf`/`hmf`/`hf` prefixes), the `OrderParam` variant `#[id]`s, the `theme` persist key and the `Base`, `Accent` and `Tag` variant names inside it, `CLAP_ID`, `VST3_CLASS_ID`, the AU's manufacturer and subtype codes in `au/CMakeLists.txt` (ADR 0013) and the installer's `AppId` (ADR 0012). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is on, so a pull request can be set to merge once those checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0011). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
