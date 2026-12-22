# T745: Button colours "Clear Sight"

**Status:** done 2026-12-22 (cloud session, branch `claude/admiring-keller-x39lkp`).
**Size:** S.

## Goal

The owner chose the button colours "Clear Sight" from 15 previews on 2026-12-22. Only buttons change; graphs, worksheets,
menus, windows and every other control keep their colours.

## Origin facts

None: the colours are Argos's own and differ from Origin's on purpose.

## What was built

- `crates/app/src/buttons.rs` holds all the colours and the two kinds of button.
  - **Tool buttons** (all tool bars): white box with a dark border, near-black icon whose second colour is blue, vermilion
    or green. The buttons of a bar take turns, by their place in the bar's table, so a button keeps its colour wherever
    the bar is docked. Light yellow under the mouse, light blue when switched on or held down, grey when greyed.
  - **Push buttons** (OK, Cancel, Apply and every other button of a window that does something): blue with white text,
    darker under the mouse and when held down, grey when greyed. The arrow of the zoom box on the Standard bar is blue
    too, as in the picture the owner chose.
- egui draws buttons, drop-down lists and number boxes with one style, so a push button is named as such:
  `ui.push_button("OK")` or `push(Button::new("OK"))`. **Use these in new windows**, not `ui.button`. In a menu they draw
  an ordinary entry, so a function shared by a window and a menu can use them too.
- The accents are the Okabe-Ito colours for colour-blind readers; vermilion and green are darkened until they have a
  contrast of at least 3 to 1 against white. A test holds that, and 4.5 to 1 for icons and texts, for every state.

Not changed on purpose: drop-down lists, number boxes, tick boxes, buttons that open a menu inside a window, tabs, table heads, colour
swatches, drag handles, the minimise, maximise and close buttons of child windows.

## Done when

`buttons::tests` pass and the UI tests pass unchanged.
