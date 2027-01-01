# T844: Letters in open menus: the underlined letter runs the entry or opens the submenu

**Status:** done 2026-12-27, not measured (tests in `crates/app/src/app/ui_tests/menu_letters.rs`); arrow keys and Enter in the menus of the bar are done too (`crates/app/src/app/ui_tests/menu_arrows.rs`), not measured. Escape closes the whole menu, submenus included (egui's rule); Left closes one level.

Size: S

## Goal

A menu that is open can be used with the keyboard: a letter runs the entry with that underlined letter or opens its submenu. `Alt+F`, `S` saves the project; `Alt+F`, `I` opens Import, the next letter chooses in it.
Today the letters are drawn underlined and do nothing (parity row "Menu bar per window type", P0).

## Origin facts

Origin is an ordinary Windows program with underlined letters in its menus (`docs/spec/gui-look.md`; the letters are in our menu table). Microsoft's menu guidelines (learn.microsoft.com/en-us/windows/win32/uxguide/cmd-menus, "Access keys") [documented]: every entry has a letter, unique in its menu level, and lists such as recent files have digits.
That the letter alone chooses in an open menu is general knowledge of Windows programs; that page does not say it, OriginLab's help was not searched for it, and it was not measured in Origin.

**Argos's choices**
- The letter goes to the deepest open submenu only. A letter that no entry there has does nothing and the menu stays open. A greyed entry does nothing and the menu stays open.
- Letters with Shift count as well. With Alt held the key keeps its meaning of now (another top menu); with Ctrl it is a shortcut.
- Two entries with the same letter or digit (`&1` and `&10` in a list of ten): the first one in the menu wins. Names of saved templates and exports without an underlined letter are not reached by keys.
- The digits of the numbered lists (recent files, windows, folders) work the same way.
- Only menus of the menu bar, not right-click menus.

## What the code has

All in `crates/app/src/menus.rs`:
- `show_bar`: `ui.menu_button(...)` for each top menu, `show_entries(...)` in it; `Alt` + letter opens a top menu (`consume_key(Modifiers::ALT, ..)`, `Popup::open_id`).
- `show_entries`: draws items, submenus (it calls itself inside `ui.menu_button`), and the lists `Entry::{Recent, UserTemplates, NewFromTemplates, Mru, Exports, Folders, Windows}` with `show_recent`, `show_mru`, `show_exports`, `show_user_templates`. Each entry acts on `response.clicked()` and calls `ui.close()`. The other caller, about line 3868, draws the right-click menus.
- `mnemonic(label) -> Option<char>`, `split`, `label_job`; `assign_mnemonics` gives every entry a letter that is unique in its menu (a test holds that).
- How a submenu is opened by code: the lines for `c.open` in `Entry::Submenu` (`SubMenu::id_from_widget_id`, `MenuState::open_item`, `mark_shown`). egui 0.33: `MenuState::from_ui(ui, |s, _| s.open_item)` tells whether a submenu of this menu is open.
- `app.rs`: `shortcuts()` runs before the menu bar, the bar before the grids. A cell or text box may still have the keyboard while a menu is open.

## Steps

1. A small helper: `fn pressed_letter(ui) -> Option<char>`, called once at the start of `show_entries` when letters are wanted (a new argument, false for the right-click menus). `None` while a submenu of this menu is open (read **before** the entries are drawn). It looks for a pressed key A to Z or 0 to 9 without Alt, Ctrl or Command, consumes it,
   **and removes the `Event::Text` of the same key press** from the frame's events, so that nothing is typed into a cell. A letter without an entry is consumed too.
2. A function `chosen(response, label, letter: &mut Option<char>) -> bool`: true after a click, or when the entry is enabled and its `mnemonic(label)` is the letter (compare in lower case); it then **takes** the letter, so that no second entry gets it; use it at every place that asks `clicked()` in `show_entries` and the list functions (hand the letter on to them). The entry's own code then runs once and closes the menu as a click does, the Most Recently Used record included.
   "Enable Masking" and "Show Masked Points" replace the label of the table and have no letter: give them the letter of the original label, underlined too.
3. Submenu: when its letter is pressed, open it as the `c.open` lines do. From the next frame it takes the letters.
4. The key press that opened the menu must not also choose in it: `Alt+F` is consumed by the bar; test that `F` alone in the same frame does not happen twice.
5. Look with `shortcuts()` whether a plain letter or digit is a shortcut or a tool key somewhere (a search for `Key::` with one letter and no modifier found none in the app; look at the grids, which read `Event::Text`) and make sure that an open menu wins. If `shortcuts()` reads one first, skip it there while a menu of the bar is open.
6. **docs:** gui-look.md (menus: one paragraph), parity rows "Menu bar per window type" and "Keyboard shortcuts" (take the last half-sentence out), HANDOFF.md if it names the gap, task row and brief.

## Tests (each fails without the change, all in the app's `ui_tests`, with real key events: `key_press_modifiers` then `key_press`)

New file `ui_tests/menu_letters.rs`:
- Alt and Edit's letter, then the letter of Undo: the last change is undone **once** and the menu is closed.
- Alt and Column's letter, the letter of "Set &As", the letter of "&Z": the selected column is Z; nothing else ran. Take the letters from `mnemonic` of the menu table, not from a fixed text.
- A letter that no entry has, and the letter of a greyed entry: no action, the menu is still open.
- With a selected cell, and with a cell being edited: the letter is not typed into it.
- A digit in the Window menu brings that window to the front.
- With no menu open, a letter typed on a selected cell starts editing as before.
- A right-click menu does not react to letters.

## Must stay unchanged

The letters and their underlines, all shortcuts, clicking, the order of the entries, `--show menu:...` pictures.

## Left out

F10 and a tap of Alt alone; right-click menus; letters of buttons in dialogs. Arrow keys and Enter in open menus of the bar were added after the letters (second part of T844, tests in `ui_tests/menu_arrows.rs`; `gui-look.md` 2, the paragraph on arrow keys).

## Files, and what it must not run beside

Only `crates/app/src/menus.rs` and the new test file with its `mod` line (perhaps a line in `app.rs`). Safe beside T841, T842 and all work in core, io, ops. Not beside a task that rebuilds the menus' drawing; the other new tasks and T813/T814 only add entries to the menu tables, a small merge.

## Done when

The tests pass and the two parity rows no longer name the gap.
