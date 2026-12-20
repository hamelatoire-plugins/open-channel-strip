# Open Channel Strip

A console-style channel strip in VST3 and CLAP formats (plus Audio Unit and AUv3 on macOS), written in
Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui: filters, a gate, a
four-band EQ, a compressor and an output section in one plugin, with a choice of analog
**colours**: Clean, British, American, Modern, Tube and Tape.

<img src="docs/screenshots/plugin.png" alt="Open Channel Strip's simple view on a drum loop with the British colour: the view and colour buttons in the top bar, the filters, EQ frequencies and gains, compressor threshold and ratio, colour amount and output side by side, the filters and EQ response curve under them, and input, gate, gain reduction and output meters on the right" width="760">

- **Simple and advanced views.** The simple view shows the controls most mixes need: the
  filters, the EQ's frequencies and gains, the compressor's threshold and ratio, the colour and
  the output. The advanced view adds the input and gate sections, the EQ's Qs, the compressor's
  attack, release and makeup, balance, width and the order. Hidden controls keep working, and
  the simple view names any that are shaping the sound, so nothing changes it out of sight.
  The view is saved with the session ([ADR 0014](docs/adr/0014-simple-and-advanced-views.md)).
- **Factory presets.** The PRESET menu in the top bar sets the strip to one of five sounds: Warm
  Bus, Bright Air, Smooth Vocal, Tape Glue and Telephone. Moving a knob afterwards shows
  **Custom**. Presets leave the input and output levels and the balance and width where they
  are, and apply through the host, so they can be undone ([ADR 0016](docs/adr/0016-factory-presets-in-the-editor.md)).
- **User presets.** The same PRESET menu holds your own presets: **Save** the current settings
  under a name, load one later, or **Delete** it. Each is a JSON file in
  `Documents\Hamelatoire\Open Channel Strip\Presets` on Windows, `~/Documents/Hamelatoire/Open Channel Strip/Presets`
  on Linux, and `~/Library/Audio/Presets/Hamelatoire/Open Channel Strip/Presets` on macOS. The
  Folder button opens it ([ADR 0017](docs/adr/0017-user-presets.md)).

<img src="docs/screenshots/advanced.png" alt="Open Channel Strip's advanced view: the input, filters, gate, EQ with its Qs, compressor with blend, attack, release, two-stage, makeup, auto and RMS, colour and output with balance and width, and the order switch in the response graph's header" width="760">

The signal runs through the sections in console order:

- **Input:** **Trim** (±24 dB) and **Phase invert**.
- **Filters:** a **high-pass** (20 Hz to 1 kHz) and a **low-pass** (1 to 20 kHz), each
  12 dB/oct with its own switch.
- **Gate:** a downward expander with **Threshold**, **Ratio** (up to ∞, a gate), **Range**,
  **Attack**, **Hold** and **Release**.
- **EQ:** a **low shelf**, two **peaking mids** with Q, and a **high shelf**, ±15 dB each.
- **Compressor:** **Threshold**, **Ratio** (up to ∞:1), **Attack**, **Release** and
  **Makeup**, or **Auto makeup**, plus **Blend** for parallel compression, a **two-stage
  release** and an **RMS** switch ([ADR 0023](docs/adr/0023-compressor-blend-release-and-detector.md)).
- **Colour:** the console's saturation and tone, with an **Amount** from subtle to heavy.
- **Output:** **Gain**, **Balance** and stereo **Width** (0 to 200 %).

Every section from the filters to the colour stage has its own on switch, which fades in and out
instead of clicking. The **Order** switch (in the advanced view, above the response curve) puts the EQ before or after the compressor. The window
shows **input** and **output meters**, the gate's and the compressor's **gain reduction**, and
the **response curve** of the filters and EQ. Drag the corner to resize it. Drag a knob up or
down to turn it, hold Shift for fine steps, and double-click to reset it. From the keyboard,
Tab moves between controls, the arrow keys and Page Up and Down turn a knob, and Space presses
a switch ([ADR 0022](docs/adr/0022-accessibility.md)).

The **Updates** menu can check GitHub once a day for a newer version. It's off by default,
sends your IP address and the plugin's version, and only links to the release page
([ADR 0019](docs/adr/0019-update-notice.md)).

## Colours

The **Colour** buttons in the top bar pick the console's character. Each one changes four things
together: the colour stage's harmonics, its tilt (a low bump and the top end), how the EQ's
curves behave and how the compressor reacts.

| Colour | Sound |
| --- | --- |
| **Clean** | Transparent: the strip as it is. The colour stage only rounds off peaks. |
| **British** | Transformer warmth with even and odd harmonics, a low-end bump and a soft top. Broad, overlapping EQ bells and shelves with a little overshoot. A soft-knee, RMS-sensing compressor. |
| **American** | Punchy, mostly odd harmonics. Proportional-Q EQ that narrows as it boosts. A hard-knee, peak-sensing compressor. |
| **Modern** | Tight and clean, with a brighter top, firmer EQ and a fast VCA-style compressor. |
| **Tube** | Warm, mostly even harmonics, gentle wide EQ and a very soft compressor that smooths transients. |
| **Tape** | Soft saturation, a head bump in the lows, a gentle high roll-off and soft, slow-feeling compression. |

**Amount** (in the Colour section) dials the colour stage from untouched at 0 % to heavy at
100 %: it drives the saturation and scales the bump and top. Quiet parts keep their level, so
more amount means more harmonics, not more volume. The EQ and compressor follow the colour at
any amount. A new instance is Clean at 0 %, which is fully transparent. The saturation is
antialiased (ADAA), so the strip adds no latency. See
[ADR 0009](docs/adr/0009-one-colour-selector-shapes-the-whole-strip.md) for every colour's
numbers and [ADR 0007](docs/adr/0007-colour-stage-is-an-antialiased-waveshaper.md) for the
colour stage.

## How it works

[`src/strip.rs`](src/strip.rs) wires the sections together in order: trim and phase, the
filters, the gate, the EQ and compressor in the chosen order, the colour stage, then output
gain, width and balance. Each section is its own module with its own tests:
[`src/filter.rs`](src/filter.rs) (trapezoidal state-variable filters with RBJ cookbook
responses), [`src/gate.rs`](src/gate.rs), [`src/dynamics/`](src/dynamics) (the family's
compressor blocks, shared with Open Compressor), [`src/colour.rs`](src/colour.rs) (the colours'
profiles and the antialiased colour stage) and [`src/stereo.rs`](src/stereo.rs). Everything is
allocated before playback starts, so the audio thread never allocates, and the strip has no
latency.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle channel_strip --release
```

This writes `target/bundled/ChannelStrip.vst3` and `ChannelStrip.clap`. On Windows, copy them
to `C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `ChannelStrip.component`, an Audio Unit for Logic, GarageBand and
other hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal channel_strip --release`. CI checks it with Apple's `auval`.

There is also `ChannelStrip AUv3.app`, for hosts that load only AUv3. Put it in `/Applications`
and open it once so macOS lists its extension. `./au/build-auv3.sh` builds it, with Xcode
([ADR 0021](docs/adr/0021-auv3-through-clap-wrapper.md)).

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin channel-strip-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to run it through
the strip. If WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size`
to match the interface, such as `--sample-rate 44100 --period-size 1024`.

### Installing on Windows with the wizard

Download `open-channel-strip-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-channel-strip/releases/latest) and
run it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle channel_strip --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-channel-strip-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-channel-strip/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit), and the
AUv3 app goes to `/Applications` (open it once),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-channel-strip
sudo pkgutil --forget com.hamelatoire.open-channel-strip.vst3   # and .clap, .au, .auv3
```

To build the package yourself on a Mac, bundle the plugin and both Audio Units as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0015](docs/adr/0015-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-channel-strip/releases/latest):

- Debian and Ubuntu: `open-channel-strip-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-channel-strip-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-channel-strip-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/ChannelStrip.vst3` and `/usr/lib/clap/ChannelStrip.clap`, where
hosts look by default. Installing needs root. Remove the plugin with the same package manager:
`sudo apt remove open-channel-strip`, `sudo dnf remove open-channel-strip` or
`sudo pacman -R open-channel-strip`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0018](docs/adr/0018-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests check each section on its own and in the strip: the filters' -3 dB cutoffs and
12 dB/oct slopes, the bells' and shelves' gains, and that the drawn response matches the
measured one; the expander's curve, range, hold, and that low notes don't make it chatter; the
compressor's curve (against the published soft-knee formula), its time constants and auto
makeup; width and balance; that with every section off the strip passes audio bit for bit,
that switching a section fades instead of clicking, that swapping the EQ and compressor changes
what the compressor hears, and that processing never allocates. The colour tests check that
Clean at 0 % is bit for bit transparent, each colour's harmonic profile on a sine (Clean odd
only, Tube mostly even, British both, American and Tape mostly odd, Modern the cleanest), that
more amount means more harmonics, that the colour stage stays bounded with no NaNs, that the
antialiasing at least halves the aliases, the shaper's antiderivative, and that each colour
shapes the EQ's Q and the compressor's knee.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-channel-strip/releases), add
a label to the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, the Windows and macOS
installers, and the Linux packages (.deb, .rpm and Arch). To publish a specific version, push a tag such as `v0.2.0`. See
[ADR 0011](docs/adr/0011-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
