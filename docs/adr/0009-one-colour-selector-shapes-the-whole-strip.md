---
status: accepted (built)
---

# One colour selector shapes the whole strip

"Colour" here means the sound's character, the way engineers talk about a console's colour. The strip has a **Colour** parameter with six characters (`colour::Character`) and a **Colour amount**. Each character has a `Profile` that changes four things at once:

| Colour | Harmonics (colour stage) | Tilt at full amount | EQ | Compressor |
| --- | --- | --- | --- | --- |
| **Clean** | odd only, drive up to 8 | none | the knobs as set | 6 dB knee, peak |
| **British** | even and odd (`e` 0.3), drive up to 8 | +1.5 dB at 90 Hz, −2 dB shelf at 14 kHz | bells 25 % broader, shelves with a small overshoot (Q 1.0) | 10 dB knee, RMS |
| **American** | mostly odd (`e` 0.04), drive up to 12 | +0.5 dB at 100 Hz, +0.5 dB shelf at 6 kHz | proportional Q: the bells narrow as they boost or cut | 2 dB knee, peak |
| **Modern** | clean-ish (`e` 0.08), drive up to 4 | +1.5 dB shelf at 10 kHz | bells 10 % narrower, firmer shelves | 4 dB knee, peak |
| **Tube** | mostly even (`e` 0.6), drive up to 6 | +1 dB at 150 Hz, −1.5 dB shelf at 12 kHz | bells 30 % broader, soft shelves (Q 0.6) | 12 dB knee, RMS |
| **Tape** | odd-leaning (`e` 0.1), drive up to 6 | head bump +2 dB at 70 Hz, −3 dB shelf at 9 kHz | bells 15 % broader | 9 dB knee, RMS |

The Amount (0 to 100 %, default 0) drives the colour stage (ADR 0007) and scales its tilt. The EQ and compressor behaviour follows the character whatever the amount, since it is how that console's EQ and compressor work, not an extra effect. The default is Clean at 0 %, so a new instance is the transparent strip. The names are generic descriptions of well-known console and recorder styles, not brands or models.

The tests check that Clean at zero amount is bit for bit transparent, that Clean adds only odd harmonics, that Tube's second harmonic is over 1.5 times its third on a −6 dBFS sine, that British has both, that American's third is over four times its second, that Tape leans odd, that Modern's distortion is under a third of American's, that more amount means more harmonics for every character, that the stage stays bounded with no NaNs on silence, tiny values and inputs far over full scale, and that the profiles change the EQ's Q and the compressor's knee as described.

## Considered Options

- **A colour per section (EQ colour, compressor colour, output colour):** more combinations, but a console has one character, and three selectors that interact are hard to set by ear. One selector with one Amount keeps it quick. Per-section colours can be added beside it later without changing the saved parameters.
- **Emulating specific units:** would mean modelling circuits and using brand names. The profiles aim at the familiar character of each style instead.
- **Colour as window themes:** an earlier reading of the request. The window keeps the family's single look.

## Consequences

- Changing a character's profile changes how saved sessions sound: treat the numbers above as part of the saved state, and add a new character rather than retune one that has shipped.
- The editor's EQ curve is drawn with the character's Q, so it always shows the curve that is applied.
- `Character`'s variant `#[id]`s are saved by hosts and can't be renamed.
