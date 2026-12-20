---
status: accepted (built)
---

# The update notice: opt-in, once a day, a link to the release page

Nothing told a user that a newer version was out. The plugin now has an **Updates** menu in the top bar, ported from Open Bass Pedalboard (its ADR 0051).

- **Opt-in, off by default.** It is the plugin's only network call, so the user chooses it. The menu says what is sent: the IP address and the User-Agent `OpenChannelStrip/<version>`.
- **At most once a day**, on a background thread started when the window opens. It never runs on the audio thread, and every failure is silent.
- **It reads `latest.json`** from the newest release (`releases/latest/download/latest.json`, written by `build.yml`), and the REST API only if that file is missing. A URL outside this repository is refused.
- **It never downloads or installs anything.** "New version" offers to open the release page, skip that version or dismiss it.
- **The setting is per user, not per session:** `update.json` in the data folder, not a parameter or a `#[persist]` field.

The top bar now has two rows, with the colour buttons on the second: the preset menu and its buttons had already pushed one row past the window's width.

The dependency is `ureq` 3 (MIT or Apache-2.0).

## Consequences

- The `releases/latest/download/latest.json` address has not been tried against a release of this repository: the first release with this change is the first check.
