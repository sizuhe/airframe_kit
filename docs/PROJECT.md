# Project description
Everything that an agent has to know about the project. Every agent reads this file, also the tester, so describe the product and not its code: the reasons behind the design go in `decisions/`. Delete the sections that do not apply, because each line is read in every task.

- Name: Airframe kit (`airframe_kit`)
- Goal: a software development kit of ready-made, themed interface components for desktop apps written in Rust with egui / eframe.
- Platform: desktop, Linux (X11 and Wayland), Windows and macOS.
- Languages: rust


## Overview
Airframe is a Rust library that an app adds as a dependency. It gives the app one theme and components a level above egui's: buttons, inputs, menus, a sidebar, cards, grids, forms, dockable panels, data tables, window decorations, 2D charts (legend, mean and ±1σ, PDF export, series with millions of points) and interactive 3D views for simulations (surfaces, vector fields, points, arrows, colour maps, playback, PDF export). Most components are builders: the app configures one, then shows it in a `ui`.

The `gallery` example shows every component, one page per group, and is the reference for how to use each one. The `bench` example times the charts and 3D views.


## Intended use
Only as a software development kit: developers add it to their own Rust desktop apps to build their interfaces. It is not an app by itself.


## Parts and connections
- **Library** (`airframe_kit`): the public modules app_window, theme, color, buttons, inputs, choice, feedback, navigation, layout, dock, dock_group, data, bars, window, charts, samples, files, scene, perf.
- **Gallery** example: one page per component group, used for the manual checks.
- **Bench** example: times charts and 3D views of several sizes.
- Built on eframe / egui, egui_plot (2D charts), egui_dock (dockable panels), egui-phosphor (icons) and rfd (the operating system's file dialogs).


## Environment
- Rust 1.95 or newer, edition 2024.
- eframe 0.38 with the glow (OpenGL) renderer, Wayland and X11 backends.
- 3D views on the GPU need OpenGL 3.3 (or ES 3.0) and a depth buffer.
- Linux needs the packages listed in the README, and a desktop portal or `zenity` for the file dialogs.
- Releases are git tags on GitHub (`vX.Y.Z`), not crates.io. Semantic versioning: while the version is 0.x, a minor bump may break the API.


## Requirements
ID | Requirement | Pass limit
:--|:--|:--
R01 | Apps stay idle when nothing changes | no repaint is requested while there is no animation, playback or indeterminate progress bar (about 0 % CPU when idle)
R02 | Animations run at real-time speed | the same duration at 60, 144 and 240 Hz refresh rates
R03 | 3D views work without the GPU path | when OpenGL 3.3 / ES 3.0 or a depth buffer is missing, the view is drawn by the CPU renderer instead


## Out of scope
- Publishing on crates.io.
- Being an app by itself.


## Results
What only the owner can check: hardware, ROS2, simulators and windows. Keep only the last result of each check, and put long data in a file of the project.

Version ID | Test ID or requirement | Setup and conditions | Instrument and test point | Result with units and uncertainty | Evidence (photo, log, file)
:--|:--|:--|:--|:--|:--


## Terms
- **Gallery**: the `gallery` example, with one page per component group.
- **Preset**: a ready-made theme, `Classic` (default) or `Warm`, each with a light and a dark mode.
