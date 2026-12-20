---
status: accepted (built)
---

# Keyboard control, control names and contrast

Ported from Open Bass Pedalboard (its ADR 0068).

- **Keyboard.** Tab moves between controls, and Space or Enter presses a switch. A focused knob steps 1 % on an arrow key, 10 % on Page Up or Down, a tenth as much with Shift, and always at least one step of a stepped value. Arrow keys stay on the knob instead of moving focus.
- **Focus ring** on knobs, toggles and section power buttons.
- **Names.** Each painted control gives egui a name, role and value.
- **Contrast.** The dim grey went from 88 to 141, which passes WCAG AA (4.5:1) on every panel. A test holds the text colours to that.
- **Colour vision.** A test keeps the meter colours apart under protanopia, deuteranopia and tritanopia. Switch states also differ by fill and text brightness, not hue alone.

## Not built

A screen reader still sees nothing: egui-baseview doesn't pass egui's accessibility tree to the system. That needs a bridge per system, as the pedalboard's ADR says. The names are ready for it.
