---
status: accepted (built)
---

# The output has a balance and mid/side width, not a panner

A stereo channel strip's "pan" is a balance (`src/stereo.rs`): centred, it leaves both sides at unity, and turning it toward one side turns the other side down along a quarter cosine (3 dB down half way, silent at the end). It never boosts, so moving it can't clip the output. Width scales the side signal: 0 % is mono, 100 % leaves the image as it is, 200 % doubles the side, and it is written so that 100 % returns the input exactly. Both come after the output gain, and a mono instance ignores them.

## Considered Options

- **A constant-power panner:** right for placing a mono source, but on a stereo track it boosts one side by 3 dB at the extremes, and its centre isn't unity.

## Consequences

- To place a mono source in a stereo mix, use the host's panner.
