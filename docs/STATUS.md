# Status
Read this first, to continue without opening the whole project again. Keep it under one page: replace old text, do not add a history.

Only facts: what was approved, done and measured. The reviewer reads it, so leave out opinions about the code.

- Updated: 2027-01-01
- Start commit: 2b869ea
- Version ID now: 9395a6e58d
- Version ID that passed the review: none for 0.3.1 yet. Last check of the fixes: 8b775108d6, "fix first" (1 Major: P09).
- Version ID that passed the tests:


## Current task
Version 0.3.1 (planned as 0.3.0, which was never tagged), approved by the owner: `DockGroup<Panel>` is the only dock. `Dock` (published in v0.1.5 and v0.2.1) and `Workspace` (never published) are removed, so apps that use `Dock` break; decision record 001 and the migration note in `DEVELOPERS.md` ("Docks") explain it.
- Each dock of a group is an `egui_dock` dock; its floating windows, "Eject" and "Close" are off. Right-click on a tab: "Move to" (other docks and open windows) and "Reset to ..." when putting the panel back would change its place. The pop-out arrow opens the panel in its own OS window, which holds its own dock.
- Docks are named by a `DockKey` (`Choice` page, `(page, number)`, text). `.docking(false)` locks a group, `.reset(ctx)` restores the start layouts. State lives in egui memory while the app runs (owner's decision).
- Also in 0.3.1: "System" follows the Linux desktop; `Decorations` placed from the window's rectangle; `Segmented::icons_only` and `ThemeSwitch::icons_only` (`ThemeSwitch` is now a struct: write `ThemeSwitch::new()`); `Theme::default()` is Classic.
- Built and checked in the gallery by the owner: docks, menu, Reset, pop-out windows, clipping, window buttons on a narrow window, thermometer icons, compact settings, Classic first and default.

Before it: version 0.2.4 (vector PDF of charts), built and checked by the owner.


## Files that matter now
Path and lines | What it does
:--|:--
`src/dock_group.rs` | New: `DockKey`, `DockGroup`, menu, pop-out button, windows, state in egui memory
`src/workspace.rs` | Removed
`src/dock.rs` (`style`, `show_clipped`) | `Dock` removed; look of the docks and clipping to the parent, reused by `DockGroup`
`src/lib.rs` | `pub mod dock_group`, `DockGroup` and `DockKey` re-exported, `workspace` removed
`src/utils/constants.rs` (DOCK) | `DOCK_POP_OUT_INSET`, `DOCK_WINDOW_MIN_SIZE`, dock texts; `WORKSPACE_*` removed
`src/navigation.rs` (`MenuItem::needed_width`, `calculate_text_left`, `calculate_width`) | Width a menu item needs, for the dock menu
`docs/decisions/001-dock-group-only-dock.md` | Why `Dock` was removed
`src/window/mod.rs` (`show`, `resize_edges`, `border`) | Decorations placed from the window's rectangle
`src/theme.rs` (`update_system_theme`, `read_portal_color_scheme`, `ThemeSwitch`) | "System" follows the Linux desktop through the portal
`examples/gallery.rs` (`GalleryPanel`, `panels`, `draw_panel`, `charts`, `simulation`, `ui`) | Demo docks and windows
`Cargo.toml:3`, `Cargo.lock` | Version 0.3.1 (owner's request, after the fix of "System" on Linux)
`DEVELOPERS.md` ("Docks", "Dock layouts" removed), `README.md` | Docs


## Next
1. Fixed, not yet checked by the owner: "System" in the light / dark switch was always light on Linux. winit 0.30 never reports the system theme on Linux, so egui used the light fallback. Now `Theme::install`, and `ThemeSwitch` when "System" is picked, read `color-scheme` from the desktop portal with `dbus-send` on a background thread (`src/theme.rs` `update_system_theme`, `read_portal_color_scheme`, `parse_color_scheme`; `THEME_PORTAL_*` in `src/utils/constants.rs`; `XDGPORTAL` in `docs/references.md`). Windows and macOS are unchanged: winit reports the system theme and its live changes there. Without `dbus-send` or a portal, "System" stays light. On Linux a system change is seen at start-up or when "System" is picked again, not live. Unit tests for the reply parser pass.
2. Fixed after the last check, not built: P11 (an icons-only segment whose label is only an icon has no tooltip), P13 (`DEVELOPERS.md` "Themes": `ThemeSwitch::new()` and Classic as the default since 0.3.1).
3. Owner: run `build`, then the reviewer checks the fixes.
4. Not chosen, still open: P09 guard (the owner saw no focus loss in a panel's text field; a guard that keeps the dock enabled while a widget has focus is still recommended), P04 (window size on Wayland and for windows inside the app), P05 (no unit tests), P07 (menu with nothing to offer in a one-dock group), P12 (`Segmented::of` does not show `Choice::icon`), S06 leftover (one dock text inline). S08 is ignored by the owner (multi-line `if` / `else` kept by the standard).


## Open questions for the owner
- `docs/PROJECT.md` does not match 0.3.1 (P10), and it is read-only for the agent: in "Parts and connections", add `dock_group` after `dock` in the module list; in "Terms", write "`Classic` (default) or `Warm`".
- macOS is in the docs but not tested.
