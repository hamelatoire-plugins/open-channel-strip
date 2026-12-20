---
status: accepted (built)
---

# A macOS AUv3, wrapped by clap-wrapper like the AUv2

Some hosts load only AUv3 extensions, which run out of process in a sandbox. clap-wrapper v0.18.0, already pinned (ADR 0013), can wrap the same universal CLAP a second time, as Open Bass Pedalboard does (its ADR 0073).

- `au/build-auv3.sh` builds `ChannelStrip AUv3.app` with the Xcode generator: a small host app carrying the extension. It signs inside out, with `au/auv3.entitlements` (sandbox, and network client for the update check).
- `au/clap-wrapper-main-thread.patch` makes clap-wrapper's thread check answer for AppKit's main thread only. Without it the AUv3 touches the editor from another thread and aborts.
- The macOS installer has a fourth choice, which puts the app in `/Applications`. The user opens it once so macOS lists the extension.
- CI builds it, registers it from `~/Applications`, runs `auval`, and removes it.

## Identity

Saved by hosts and macOS, so never change them.

- An effect (`aufx`), manufacturer `Hmlt`, subtype **`Chs3`**, not the AUv2's `Chst`: with one set of codes the system would pick one of the two for every saved project.
- Bundle identifiers `com.hamelatoire.channel-strip-auv3` (the app) and `com.hamelatoire.channel-strip-auv3.extension` (the appex).
- Installer package `com.hamelatoire.open-channel-strip.auv3`, beside ADR 0015's.

## Consequences

- The sandbox gives the AUv3 its own user-preset folder and update setting, apart from the other formats, and its preset Folder button may not open anything.
- Builds are ad-hoc signed. Distributing them properly needs a Developer ID and notarisation.
