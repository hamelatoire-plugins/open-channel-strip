# Open Channel Strip

A console-style channel strip plugin (VST3 and CLAP, plus an Audio Unit and AUv3 on macOS) in Rust, built with nice-plug and egui, with a choice of analog colours (sound characters). `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                              # filter, gate, compressor, colour, stereo and strip tests
cargo xtask bundle channel_strip --release    # target/bundled/ChannelStrip.vst3 and .clap
cargo run --release --bin channel-strip-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the processing. Listen to changes to the DSP on real material too (a voice, drums, a mix): the tests check levels, curves and time constants, not how it sounds.

## Where things are

- `src/strip.rs`: the sections wired together in console order, the EQ/compressor swap and the faded section switches (ADR 0003). `Settings` is everything the strip is set to.
- `src/colour.rs`: the colours (sound characters) and their profiles (ADR 0009), and the antialiased colour stage (ADR 0007).
- The sections, each with its own tests: `src/filter.rs` (state-variable filters, ADR 0004), `src/gate.rs` (ADR 0005), `src/dynamics/` (the family's compressor blocks, ADR 0006: keep them the same as Open Compressor's), and `src/stereo.rs` (ADR 0008).
- `src/presets.rs`: the factory presets, applied by the editor through the host (ADR 0016). A new preset is an entry in `PRESETS`.
- `src/user_presets.rs`: save, load and delete user presets as JSON files (ADR 0017). It's copied unchanged from Open Lo-fi, so a fix goes to every plugin; don't edit it here.
- `src/update_check.rs`: the opt-in update notice (ADR 0019). `src/accessibility.rs`: keyboard steps and contrast (ADR 0022). `src/host_tests.rs`: block-size and sample-rate checks (ADR 0020).
- `src/lib.rs`: parameters and what the editor reads. `src/editor.rs`: the window, with its simple and advanced views (ADR 0014). A new control goes in one view or the other; an advanced-only one also goes in `StripParams::hidden_changes`.
- `installer/`: the Windows wizard (`windows/`, ADR 0012), the macOS package (`macos/`, ADR 0015) and the Linux packages (`linux/build.sh`: .deb, .rpm and Arch, system-wide, ADR 0018).

## Rules the code depends on

- **Real-time safe `process`:** allocate everything in `Strip::new`, and never lock on the audio thread. `assert_process_allocs` fails debug builds that allocate in `process`, and `processing_never_allocates` makes the same check in the tests; keep it passing.
- **No latency:** nothing in the strip delays the audio (the colour stage is antialiased with ADAA rather than oversampled, ADR 0007). Anything that would (lookahead, oversampling) must be reported to the host with `set_latency_samples`.
- **Clean at 0 % is transparent:** `clean_colour_at_zero_amount_is_bit_for_bit_transparent` and `with_every_section_off_it_passes_audio_bit_for_bit` check it. The character profiles are part of how saved sessions sound: add a new character rather than retune a shipped one.
- **The curve the editor draws is the one applied:** both use `filter::Coefs` and `Settings::band` (which applies the colour's Q), and `the_drawn_response_is_the_measured_one` checks it.
- **Saved identities are permanent:** hosts save the parameter `#[id]`s (including the EQ bands' `lf`/`lmf`/`hmf`/`hf` prefixes), the `OrderParam` and `Character` variant `#[id]`s, the `advanced_view` persist key (ADR 0014), the `user-preset` persist key (ADR 0017), `CLAP_ID`, `VST3_CLASS_ID`, the AU's and AUv3's manufacturer and subtype codes and the AUv3's bundle identifiers in `au/CMakeLists.txt` (ADR 0013 and 0021), the installer's `AppId` (ADR 0012) and the macOS package identifiers (ADR 0015) and the Linux package names (ADR 0018). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is on, so a pull request can be set to merge once those checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0011). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
