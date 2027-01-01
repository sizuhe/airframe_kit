# 001 Every dock belongs to a dock group
- Status: accepted by the owner
- Date: 2027-01-01


## Problem
The kit had two ways to dock panels: `Dock`, one dock whose layout the app kept, with `egui_dock`'s "Eject" and floating windows inside the app window, and `DockGroup`, docks whose panels move to other docks (also on other pages) and pop out to their own operating-system windows. Panels behaved differently depending on which one an app used, and an ejected panel could not leave its page or the app window.


## Decision and reason
`Dock` is removed and `DockGroup` is the only dock: a single dock is a group with one dock. Every dockable panel works the same way: drag to stack or split inside its dock, "Move to" and "Reset" in the right-click menu of its tab, and the pop-out arrow for its own window. `egui_dock`'s "Eject", "Close" and floating windows are off. `DockGroup::docking(false)` replaces `Dock::docking(false)`, and `DockGroup::reset` replaces building the layout again. The version goes to 0.3.0, because apps that use `Dock` no longer compile.


## Alternatives and why not
- Keep `Dock` with the same behaviour as `DockGroup`: no break for apps, but two code paths for the same thing, and `Dock`'s layout belongs to the app while `DockGroup` keeps its own, so popped-out windows would need both.
- Keep `Dock` as it was next to `DockGroup`: the smallest change, but the kit keeps two behaviours for dockable panels.


## What gets worse
- Apps that used `Dock` must change to `DockGroup` (see "Docks" in `DEVELOPERS.md`).
- The layout is no longer the app's state: it lives in egui's memory while the app runs, and is not kept between runs.
- Panels can no longer be closed from their tab.
