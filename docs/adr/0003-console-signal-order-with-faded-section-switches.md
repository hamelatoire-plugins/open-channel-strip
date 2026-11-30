---
status: accepted (built)
---

# Console signal order, with a faded switch on each section

The strip runs its sections in a fixed order, the one most console channels use: input trim → phase invert → high-pass and low-pass filters → gate/expander → EQ ⇄ compressor → colour stage → output gain → width and balance (`src/strip.rs`). The filters come before the gate so rumble and hiss don't hold it open, and the colour stage sits after the dynamics, where a console's output transformer would be, so it rounds off what the compressor lets through. The only order the user can change is the EQ against the compressor, with the Order switch: EQ first makes the compressor react to the EQ'd sound (a bass boost pumps it), compressor first keeps the EQ's moves out of the dynamics.

The filters, gate, EQ, compressor and colour stage each have an on switch, a parameter so it can be automated. Turning a section on or off crossfades it in or out over 10 ms (`strip::FADE_MS`). A fully off section isn't run at all, so with every section off the strip passes the audio bit for bit (`with_every_section_off_it_passes_audio_bit_for_bit`). The input and output sections have no switch: at their defaults they are already transparent.

## Considered Options

- **A freely reorderable chain:** flexible, but every order needs testing and explaining, and the swap covers the one change engineers ask a console for.
- **Switches that cut instantly:** simpler, but they click on anything sustained.

## Consequences

- Changing the Order while audio plays isn't faded, and can click on loud material. It is a setup choice rather than something to automate.
- The input meter shows the level after the trim, which is what the strip works on. The output meter shows it after everything.
