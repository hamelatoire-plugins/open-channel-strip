---
status: accepted (built)
---

# Simple and advanced views

The window has two views, picked with SIMPLE and ADVANCED after the title:

- **Simple** (the default) shows the filters (both frequencies and their switches), the EQ's four frequencies and gains, the compressor's Threshold and Ratio, the colour stage's Amount, and Output. The colour buttons stay in the top bar, and the filters, EQ, compressor and colour sections keep their on switches. The input and gate sections aren't drawn, so the other sections get their width.
- **Advanced** adds the input section (Trim and Phase invert), the gate section, the EQ's two Qs, the compressor's Attack, Release, Makeup and Auto makeup, Balance and Width, and the Order switch, which sits in the response graph's header.

The view only changes what's drawn. Every parameter stays the same in both views: hidden ones keep their values, keep shaping the sound, and stay automatable. Switching views never changes the audio. The window keeps its size.

When a control the simple view hides is shaping the sound, the simple view says so in orange in the response graph's header, where the order otherwise shows ("Also set in Advanced: Gate, Attack, Width"). Clicking that line opens the advanced view. `StripParams::hidden_changes` decides what counts, and only counts what actually changes the sound:

- The gate counts as a whole while it's on, since the simple view hides its switch too. Its settings don't count while it's off.
- The compressor's Attack, Release, Makeup and Auto makeup only count while the compressor is on, and Makeup only without Auto makeup.
- A Q only counts while the EQ is on and its bell has gain, since a flat bell is flat whatever its Q.
- Order only counts while both the EQ and the compressor are on.

The view is saved with the session in a `#[persist = "advanced_view"]` field, not a parameter, so hosts don't list it among the automatable parameters. This is the same pattern as Open Compressor's.

## Considered Options

- **Hide the advanced controls behind a collapsible panel that grows the window:** hosts handle a plugin resizing itself unevenly, and the window size is the user's choice.
- **Reset the hidden controls when switching to simple:** switching views would change the sound, and switching back would lose settings.
- **A parameter for the view:** it would show up in the host's automation list, and automating a view makes no sense.
- **Keep Order in the top bar:** with the view buttons there too, the top bar no longer fits at the minimum window size. The response graph's header already showed the order.
- **Open sessions saved before this change in the advanced view:** sessions don't record which view they were made in, so they can't be told apart from new instances. The hidden-settings warning covers them instead: a session that uses the gate or Width opens in the simple view with those named.

## Consequences

- `advanced_view` is a saved identity like the parameter IDs: renaming it resets every saved session to the simple view.
- A new control has to be put in one view or the other. If it goes in the advanced view only, add it to `hidden_changes`.
- `simple_view_flags_hidden_controls_that_shape_the_sound` and `the_view_is_saved_with_the_session` cover the warning and the saving. How the views look still needs checking in a host or the standalone.
