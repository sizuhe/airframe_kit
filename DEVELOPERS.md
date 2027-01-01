# Airframe developer guide
For people building apps with Airframe and for working on Airframe itself. What Airframe is, its features and its licence are in the [README](README.md).



# Setup
## Requirements
- Rust 1.95 or newer ([rustup](https://rustup.rs/)); the crate uses edition 2024.
- Airframe is meant for Linux, Windows and macOS. Besides what the Rust toolchain itself needs (the MSVC Build Tools on Windows, the Xcode Command Line Tools on macOS), only Linux needs extra packages. macOS has not been tested yet.
- Linux: `sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev` (what eframe needs), a desktop portal (`xdg-desktop-portal-gtk` or `-kde`) or `zenity` for the file dialogs, and `dbus-send` (package `dbus`) so "System" follows the light / dark mode of the desktop. In WSL: `sudo apt-get install zenity`.


## Gallery
```sh
cargo run --example gallery
```

Every component has a page, and `examples/gallery.rs` is the reference for how to use it: copy from there. Debug builds of egui apps are several times slower; judge smoothness in release builds.


## Windows build from Linux or WSL
```sh
rustup target add x86_64-pc-windows-gnu
sudo apt-get install mingw-w64
cargo build --release --example gallery --target x86_64-pc-windows-gnu
```

The program is `target/x86_64-pc-windows-gnu/release/examples/gallery.exe`. The Windows 11 snap layouts (`window/snap_layout.rs`) only exist in Windows builds.



# Using Airframe in an app
## From GitHub
```toml
[dependencies]
airframe_kit = { git = "https://github.com/sizuhe/airframe_kit", tag = "v0.x.x" }
eframe = { version = "0.38", default-features = false, features = ["default_fonts", "glow", "wayland", "x11"] }
```

> Replace `v0.x.x` with the latest tag on the repository's Releases page. The examples here need `v0.3.1` or later.

Pin a `tag` (or `rev`) so builds do not change when the repository moves on. Update with a new tag and `cargo update -p airframe_kit`.


## While developing Airframe and an app together
Keep the git dependency in `Cargo.toml` and point it at a local clone in the app's `.cargo/config.toml` (not committed):

```toml
[patch."https://github.com/sizuhe/airframe_kit"]
airframe_kit = { path = "../airframe_kit" }
```


## Build settings
Cargo only reads profiles from the app, not from Airframe. Add to the app's `Cargo.toml`:

```toml
[profile.release]
lto = "thin"
codegen-units = 1

[profile.dev.package."*"]
opt-level = 2    # smooth debug runs: dependencies optimised, own code still quick to compile
```


## Minimal app
```rust
use airframe_kit::{AppWindow, Card, Decorations};
use eframe::egui;

struct App;

impl eframe::App for App {
  fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
    Decorations::new("My app").show_around(ui, frame, |ui| {
      Card::new().title("Hello").show(ui, |ui| ui.label("Airframe"));
    });
  }
}

fn main() -> eframe::Result {
  AppWindow::new("My app").size([900.0, 600.0]).run(|_creation| App)
}
```



# Components
| Module | Components |
|:--|:--|
| `app_window` | `AppWindow`: size, icon and theme of the app's window, and running the app |
| `theme` | `Theme`, `ThemeColors`, `Palette`, `Tone`, `ThemeSwitch` |
| `color` | Oklab mixing, lightness and WCAG contrast helpers |
| `buttons` | `Button`, `IconButton`, `Toggle`, `Switch` (`Button` and `IconButton` take `.enabled(false)`; a disabled `IconButton` does not pass its click to what is under it, such as an accordion header); `Size` (Small 22, Medium 28, Large 34 px), shared by `Button`, `Toggle` and `Segmented` so they line up in a row |
| `inputs` | `TextInput`, `NumberInput`, `Slider`, `Checkbox`, `Select`, `Combobox` |
| `choice` | `Choice`: an enum to pick from, for `Tabs::of`, `Segmented::of` (or `Segmented::of_icons`, with the `Choice::icon`s only), `Select::of` and `Sidebar::pages` |
| `feedback` | `Alert`, `Marker`, `Progress`, `Spinner`, `RichTooltip` |
| `navigation` | `Tabs`, `Segmented` (`.icons_only(true)`: icons with their names as tooltips), `Accordion` (with `title_button`s on the right of its header), `DropdownMenu`, `MenuItem`, `Sidebar` (with a `Logo`, and `Sidebar::toggle` for the status bar), `SidebarItem` |
| `layout` | `Card`, `SplitView`, `GridLayout` (aligned rows, or a free masonry grid with `.masonry(true)`), `Form`, `fill_width`, headings |
| `dock` | `DockLayout`, `NodeIndex`: the layout a dock starts with; `style` and `show_clipped` for using `egui_dock` directly |
| `dock_group` | `DockGroup`: docks whose panels move to each other, also on other pages, or pop out to their own window with a dock of its own; `DockKey` names the docks |
| `data` | `DataTable`, `Attachment` |
| `bars` | `TopBar`, `StatusBar`, `Toolbar` |
| `window` | `Decorations` (title menu, WhiteSur-style window controls, corner button), `WindowState`, `native_options`, Windows 11 snap layouts |
| `charts` | `Chart2D` (on `egui_plot`; legend, mean and ±1σ, cursor line, marked spans, PDF export, controls help), `Statistics` |
| `samples` | `Samples`: long recordings that charts draw at the same cost whatever their length |
| `files` | `FileDialogs`, `FileRequest`: native Open / Save / folder dialogs (on `rfd`); `pdf_from_image` |
| `scene` | `Scene3D` (GPU or CPU renderer; hover info, PDF export, controls help), `OrbitCamera`, `Scene`, `Colormap`, `ColorBar`, `Playback`, `PlaybackControls` |
| `perf` | `FrameStats` |

Most components are builders: configure, then `.show(ui, ...)` or `ui.add(...)`. `cargo doc --open` documents every public item.


## Themes
A theme is four colours per mode: background, secondary background (bars, sidebar), accent and text. Everything else (cards, borders, normal and weak text, button fills, status, chart and 3D colours) is derived from them, and derived text colours are pushed until they reach the WCAG AA contrast ratios (4.5:1 for text, 3:1 for outlines and icons).

```rust
use airframe_kit::theme::{Theme, ThemeColors, hex};

let dark = ThemeColors { background: hex(0x222831), secondary: hex(0x393E46), accent: hex(0x948979), text: hex(0xDFD0B8) };
let light = ThemeColors { background: hex(0xF5EDE3), secondary: hex(0xDED6C9), accent: hex(0x3A6EA5), text: hex(0x222831) };
Theme::from_colors(light, dark).install(&ctx);
```

Presets: `Theme::classic()` (the default) and `Theme::warm()`. Since 0.3.1, `ThemeSwitch` is a builder: write `ThemeSwitch::new()` where code wrote `ThemeSwitch`. Before 0.3.1, `Theme::default()` was Warm; it is now Classic, so an app that installed no theme and wants Warm as before installs `Theme::warm()`. Light / dark starts at the system setting (on Linux read from the desktop portal with `dbus-send`, at start-up and when "System" is picked; light if there is no answer); `ThemeSwitch` changes it (`.icons_only(true)` shows only the desktop, sun and moon icons, with their names as tooltips). Text on accent fills is a shade of the accent: towards the background's side when that side can reach the 4.5:1 text contrast (white on Classic light's blue), towards the other side otherwise (dark text on Warm dark's tan), aiming for 5:1. Corners are rounded 6 px (3 px for small controls and markers). The window buttons always use the WhiteSur GTK theme's colours (grey while the window is not focused). `airframe_kit::color::contrast_ratio` checks any pair of colours.

### Fonts
Any TTF / OTF file works; egui's font stays as a fallback for missing characters, and the icon font is always added.

```rust
Theme::default()
  .font("Inter", include_bytes!("../assets/Inter-Regular.ttf"))
  .monospace_font("JetBrains Mono", include_bytes!("../assets/JetBrainsMono-Regular.ttf"))
  .install(&ctx);
```


## Grids
`GridLayout` puts cells in as many columns as fit (at least `min_column_width` each, at most `columns`). By default each row is as tall as its tallest cell, so cells line up in rows. `.masonry(true)` makes a free grid: each cell starts one gap under the cell above it in its column, so short cells leave no empty space.

```rust
GridLayout::new("cards").columns(3).min_column_width(240.0).masonry(true).show(ui, |grid| {
  for item in &items {
    grid.cell(|ui| Card::new().title(&item.name).show(ui, |ui| ui.label(&item.notes)));
  }
});
```


## Full width
Components are as wide as they need. To take a column from one margin to the other, put it in `fill_width`; to do it with a single component, call its `.full_width()`:

```rust
fill_width(ui, |ui| {
  ui.add(Button::primary("Calculate"));
  ui.add(Select::of("shape", &mut shape));
});

ui.add(Toggle::new(&mut live, "Live"));    // As wide as its text
ui.add(Button::secondary("Export").full_width());
```

`fill_width` also reaches what is inside accordions in the column. It leaves alone rows (`ui.horizontal`), fields of a `Form` (use `.full_width()` on them), components with a `.width(...)`, and icon buttons, tabs, switches, checkboxes and markers. Icon buttons and tabs have a `.full_width()` of their own. `ui.columns(2, ...)` and menus fill their components like `fill_width` does. Accordions, text inputs and progress bars always take the whole width.


## Logo and window icon
The sidebar shows the app's logo in its top-left corner, in line with the window title (`Sidebar::logo`): `Logo::placeholder("A")` until the app has one, then `Logo::png(...)`, drawn with the same rounded corners and smooth at any size. The same PNG can be the window and taskbar icon:

```rust
const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

AppWindow::new("My app").icon(LOGO_PNG).run(|_creation| App::default())

// Every frame:
Sidebar::new("pages").logo(Logo::png(LOGO_PNG)).show(ui, |ui| Sidebar::pages(ui, &mut self.page, Page::ALL));
```

On Wayland the window icon comes from the app's `.desktop` file, and on macOS from the app bundle, not from the program.


## Enums to pick from
Implement `Choice` once for an enum (its values, their labels and, for pages, their icons) and it works in every widget that picks one:

```rust
impl Choice for Page {
  const ALL: &'static [Page] = &[Page::Design, Page::Field];
  fn label(self) -> &'static str { /* match self */ }
  fn icon(self) -> Option<&'static str> { /* match self */ }
}

Sidebar::pages(ui, &mut self.page, Page::ALL);
ui.add(Tabs::of(&mut self.page));
ui.add(Select::of("page", &mut self.page));
```

Options made while the app runs still go in as a list: `Select::new("port", &mut port, &options)`.


## Docks
Every dock belongs to a `DockGroup` (a single dock is a group with one dock). Its panels can be dragged within the dock, moved to the other docks of the group, also on another page, or popped out to their own window. Each dock starts with a `DockLayout`, built with its splits:
```rust
use airframe_kit::{DockGroup, DockLayout, NodeIndex};

fn panels() -> DockGroup<Panel> {
  let mut charts = DockLayout::new(vec![Panel::Signal]);
  charts.main_surface_mut().split_right(NodeIndex::root(), 0.7, vec![Panel::Notes]);
  DockGroup::new("main")
    .dock(Page::Charts, charts)
    .dock(Page::Simulation, DockLayout::new(vec![Panel::Profile]))
}

// In a page, where the dock goes (it fills the space it is given):
panels().show(ui, Page::Charts, |panel| panel.title().into(), |ui, panel| self.draw_panel(ui, panel));
// Once per frame, after the pages, so popped-out windows stay open on every page:
panels().show_windows(ui.ctx(), |panel| panel.title().into(), |ui, panel| self.draw_panel(ui, panel));
```

`.docking(false)` on the group locks every dock and window of it (panels only resize), and `.reset(ctx)` puts every panel back in the layout its dock started with and closes the windows. `Panel` is the app's own type naming each panel, usually an enum deriving `Clone`, `PartialEq`, `Eq` and `Hash`; each panel starts in one dock only. A dock is named by a `DockKey`: a page of the app (any `Choice`, named by its label in the menus), a page and a number for several docks on one page (`(Page::Charts, 2)` is "Charts 2"), or a text (`&str` or `String`). `.label("...")` after `.dock(...)` replaces the automatic name.

Each dock works as an `egui_dock` dock: drag a tab onto another panel to stack them, onto one of its edges to split it, and drag the gaps to resize. Right-clicking a tab lists "Move to" (every other dock of the group, also those on pages not shown yet, and every open window) and, when the panel is away from its first place (in another dock, in a window, or dragged elsewhere in its own dock), "Reset to ..." which puts it back where it started: among the tabs it started with if one of them is still there, otherwise split again on its first side and with its first size next to the panels that shared that split. The menu is as wide as its longest item. There is no "Close" and no "Eject": a panel is never lost, and `egui_dock`'s floating windows inside the app are replaced by the group's own windows.

The arrow at the right end of each tab bar pops the shown panel out to its own native window (inside the app window where the platform has no native windows). That window holds a dock of its own: other panels can be moved into it with "Move to" and rearranged there; with two or more panels it also has the pop-out arrow. Closing the window puts each of its panels back in the last dock it was in, and a panel's next window opens at the size and place of its last one. A window left without panels closes by itself, and an empty dock says how to move a panel into it.

Airframe keeps the docks and windows while the app runs, not between runs, so the app keeps no state for them and the drawing closures can use `self`. A panel keeps its own state (a chart's zoom, a text field) wherever it moves, also to another dock or window. Docks are clipped to what their parent shows, so a dock inside a scroll area never paints over a bar, and the hidden part takes no clicks. Dragging a tab from one dock or window to another is not possible (egui cannot drag between docks or native windows): "Move to" does it. While a window is open, every frame draws both windows.

From `Dock` (before 0.3.1), which is removed: the layout the app kept becomes the start layout of a dock, `Dock::new(id, &mut layout).docking(on).show(ui, title, contents)` becomes `DockGroup::new(id).docking(on).dock("page", layout).show(ui, "page", title, contents)` plus `show_windows` once per frame, building the layout again becomes `.reset(ctx)`, and `Panel` now needs `Clone`, `Eq`, `Hash`, `Send` and `Sync`. Panels can no longer be closed from their tab.


## Charts
```rust
Chart2D::new("field").x_label("z [mm]").y_label("B [µT]")
  .line("Model", &model).scatter("Measured", &samples)
  .show(ui);
```

`Chart2D` shows four small buttons while the pointer is over the chart:

| Button | Where | Does |
|:--|:--|:--|
| μ | bottom left | each series' mean (dashed line), listed in the legend under its series as `μ = …` |
| σ | bottom left | each series' ±1 std band (sample standard deviation), listed as `σ = …` |
| PDF | bottom right | saves the chart's current view as a one-page vector PDF, through the system's save dialog: lines and shapes stay sharp at any zoom and the text can be selected and searched, in the app's fonts (embedded with only the characters used); always in the Classic light colours, whatever the app's theme and mode; the buttons and the hover box are left out |
| ⓘ | bottom right | lists the mouse and keyboard controls |

`.statistics(false)`, `.export(false)` and `.help(false)` remove them. Hovering shows the nearest point's values with the series name in bold; the axis labels name the values.

The legend is Airframe's own (egui_plot's draws a dot for every entry): each symbol looks like what it names, a line, a point, a bar, the dashed mean line or the translucent band, in its series' colour. Click an entry to hide or show it, Alt + click to show only it (Alt + click again: all). Hovering an entry highlights its item.

`.cursor(x)` draws a vertical line across the whole height at `x`, such as the current time of a playback, and `.span("Burn", start, end)` shades the range of x from `start` to `end` with its label at the top (once per span). Both use the accent colour, are drawn under the data, have no legend entry and no hover, and stay in the PDF export. While the chart follows the data, its x range grows to keep the cursor in view; a span does not change the range.

Controls (Cmd and Option instead of Ctrl and Alt on macOS):

| Input | Does |
|:--|:--|
| Left drag | move the view |
| Scroll / Shift + scroll | move up and down / sideways |
| Ctrl + scroll | zoom |
| Ctrl + Shift + scroll / Ctrl + Alt + scroll | zoom the x / the y axis only |
| Left drag on an axis | zoom that axis |
| Right drag | zoom into a box |
| Double click | fit the data again |

`.static_view()` turns all of them off. `charts::Statistics::of(values.iter().copied())` gives the same mean and σ for any data. For anything the wrapper does not cover, use `egui_plot` directly: it is re-exported as `airframe_kit::charts::plot`.


## 3D views
```rust
playback.advance(ui.ctx());
Scene3D::remembered("field", OrbitCamera::default()).extent(1.0).axis_labels(["x [m]", "y [m]", "z [m]"]).show(ui, |scene| {
  scene.layer("floor", (), |scene| {
    scene.grid(-1.0, 1.0, 0.1, scene.palette.scene_grid);
    scene.axes(1.1);
  });
  scene.vector_field(&field_at(playback.time), 0.2, Colormap::Viridis, (0.0, 1.0));
});
ui.add(ColorBar::new(Colormap::Viridis, 0.0, 1.0).label("|B| [µT]"));
ui.add(PlaybackControls::new(&mut playback));
```

`PlaybackControls` offers the speeds 0.1, 0.25, 0.5, 1, 2 and 4 (simulation seconds per real second). For a simulation much slower or faster than real time, give others with `.speeds(&[10.0, 100.0, 1_000.0])`. Speeds are never negative: a negative, NaN or infinite speed is used as 0, and at speed 0 playback pauses (Play does not start it). `.unit("ms")` changes the unit of the shown time, and `.id_salt(...)` is needed when several controls share a parent.

A `Scene` holds lines, points, arrows, triangles and labels in world coordinates, with helpers for grids, axes, boxes, meshes, surfaces and vector fields. `Scene3D` owns the view: camera control, projection and drawing. `Scene3D::remembered` keeps the camera itself; use `Scene3D::new(&mut camera)` when the app reads or moves it, with an `.id_salt(...)` for each view when several share a parent.

Like the charts, it shows ⓘ and PDF buttons in the bottom-right corner while the pointer is over it (`.help(false)` and `.export(false)` remove them). Its PDF is a picture of the view, always in the Classic light colours: for that frame the scene is rebuilt with that palette, so the colours the app takes from `scene.palette` change too, while colours it gives itself stay. Hovering shows what is under the pointer, marked with a ring: a point, an arrow (with its length) or a surface, with its coordinates, named by `.axis_labels(...)`. To show something else there, such as a field value at that spot, give `.hover_lines(|position| ...)`: it gets the position under the pointer in world coordinates and returns the lines (name, value) of the box.

| Input | Does |
|:--|:--|
| Left drag | turn the view |
| Right or middle drag, Shift + left drag | move the view |
| Scroll | zoom |
| Double click | reset the view |

`ColorBar` fills the available width unless given a `.length(...)`.


## File dialogs
`FileDialogs` opens the operating system's own dialogs (Windows Explorer, GTK / KDE through the desktop portal on Linux, Finder on macOS) without freezing the app, and returns the chosen paths a few frames later, tagged with what they were for:

```rust
use airframe_kit::{FileDialogs, FileRequest};

// App state: `Action` is any type that says what each dialog was for.
dialogs: FileDialogs<Action>,

// On a click:
self.dialogs.save_file(ctx, Action::Save, FileRequest::new().title("Save the design").filter("Designs", &["toml"]).file_name("design.toml"));

// Every frame:
for (action, paths) in self.dialogs.poll() {
  // `paths` is empty when the user cancelled.
}
```

`files::pdf_from_image` turns a picture (e.g. a screenshot) into a one-page PDF; the 3D views use it for their PDF export. The charts write vector PDF instead.

While a view is exported, it is drawn for one frame in the Classic light colours, so it shows them on screen for that frame. A chart is drawn on the CPU for that frame: a scatter series of many points becomes one vector circle per point, so a PDF of a million points is tens of MB. Text in colour emoji, images and GPU-drawn content are not in a chart's PDF.



# Performance
## High refresh rates
Frames follow the monitor's refresh rate (eframe's vsync), 60, 144 or 240 Hz, and every animation (playback, progress bars, window animations, the title menu) advances by real time, so it runs at the same speed and only gets smoother. At 144 Hz a frame has 6.9 ms; a page of widgets costs about 0.2 ms of CPU. When nothing changes, no frame is drawn.


## 3D rendering
`Scene3D` draws on the GPU (OpenGL shaders, depth buffer) when it can, and falls back to egui shapes on the CPU otherwise (`scene::gpu::active_renderer(ctx)` says which one and why). The GPU path needs OpenGL 3.3 (or ES 3.0) and a depth buffer: `AppWindow` and `native_options` ask for eframe's glow renderer and the buffer. With eframe's wgpu renderer the views use the CPU. Force a renderer with `.renderer(Renderer::Cpu)`.


## Building scenes every frame
Animated scenes are rebuilt every frame, so keep the closure cheap: compute values once and reuse them (`Scene::surface` evaluates each grid height once). The scene is stored as the GPU reads it, so a point, line or arrow costs 20 to 32 bytes and a triangle of a mesh or surface about 20. Use `Scene::mesh` rather than many `Scene::triangle` calls: corners shared by several triangles are then stored once.


## Still parts of a scene
Put what does not change in a layer: `scene.layer("mesh", key, |scene| ...)`. It is only rebuilt and uploaded when `key` changes, while the rest of the scene is animated around it. When nothing in the scene changes, `.cache_key(...)` does the same for all of it. Turning the camera then only changes a few GPU uniforms. A change of theme or mode also rebuilds both, because the colours are part of them.

The hover box looks at the scene in blocks of 256 elements and only at the blocks under the pointer, so hovering a big scene is cheap too.


## Charts
Keep long recordings in a `Samples` in the app's state, add points with `push` and pass it by reference (`.line("Signal", &self.samples)`). It keeps the lowest and highest value of every block of points, so a line sorted by x, drawn from the lowest and highest point of each pixel column, costs about the same for ten thousand points as for millions; mean and σ are always ready. A slice also works, but all its points are read in every frame. Scatter series and lines that are not sorted by x are drawn on the GPU from 2 000 points; from a `Samples` they are uploaded only when points are added. Bar series are drawn as given.


## Tables and long lists
`DataTable` lays out every row each frame, which is right for spec tables of tens of rows. For hundreds or thousands of rows use `egui_extras::TableBuilder` or `ScrollArea::show_rows`, which lay out only the visible rows.


## Measuring
`FrameStats` gives a smoothed CPU time per frame and frame rate (`stats.label()`), and prints them once a second when `AIRFRAME_FRAME_LOG` is set. `cargo run --release --example bench` times charts and 3D views of several sizes; add a word to run only the scenarios that contain it. On Linux with Mesa, `GALLIUM_NOOP=1` leaves out the GPU's share. Apps stay idle (0 % CPU) when nothing changes: Airframe only requests repaints for animations, playback and indeterminate progress bars.



# Working on Airframe
## Repository layout
| Path | Contents |
|:--|:--|
| `src/lib.rs` | Module list, re-exports, `VERSION` and `LICENSE` (read from `Cargo.toml`) |
| `src/app_window.rs`, `src/choice.rs` | Window and start of an app; enums to pick from |
| `src/theme.rs`, `src/color.rs` | Themes and palettes; Oklab colour maths and contrast checks |
| `src/icons.rs` | Phosphor icons, and centring of icons and text by their visible shape |
| `src/buttons.rs`, `src/inputs.rs`, `src/feedback.rs`, `src/navigation.rs` | Widgets |
| `src/layout.rs`, `src/dock.rs`, `src/data.rs`, `src/bars.rs` | Cards, grids, forms, dock layouts, tables, attachments, bars |
| `src/dock_group.rs` | Groups of docks, the "Move to" and "Reset" menu, the pop-out windows and their docks |
| `src/charts.rs`, `src/samples.rs` | `Chart2D`, its legend and statistics; `Samples` |
| `src/gpu_series.rs` | Internal: series of a chart drawn by the OpenGL renderer |
| `src/overlay.rs` | Internal: hover box, corner buttons (ⓘ, PDF) and PDF export, shared by charts and 3D views |
| `src/files.rs` | Native file dialogs, PDF of a picture |
| `src/vector_pdf.rs` | Internal: vector PDF of recorded egui shapes, with embedded font subsets |
| `src/perf.rs` | `FrameStats` |
| `src/utils/` | Internal: `constants.rs` (every constant, with its unit), `ids.rs` (unique version numbers of data), `style.rs` (look shared by several components) |
| `src/window/` | Window decorations; `snap_layout.rs`: Windows 11 snap layouts |
| `src/scene/` | 3D: camera, primitives, view and CPU renderer (`view.rs`), OpenGL renderer (`gpu.rs`), colour maps, playback, vector maths |
| `examples/gallery.rs` | The gallery: one page per component group |
| `examples/bench.rs` | Times of the charts and 3D views |
| `assets/logo/` | The Airframe logo: SVG sources (dark and light variations) and the dark one rendered at 256 px, the gallery's window icon and sidebar logo |
| `docs/images/` | Screenshots for the README |
| `.github/workflows/tag.yml` | Creates the release tag when the version in `Cargo.toml` changes on `master` |


## Code conventions
- 2-space indentation, LF line endings, no trailing whitespace.
- Each file: module doc comment, 3 blank lines, imports, 5 blank lines, then sections headed `// ==================== NAME ====================` (`CONSTANTS`, `FUNCTIONS`, `STRUCTS`), free functions before structs. 2 blank lines between items, 3 between sections.
- Numbers with a meaning are named constants, documented with their unit; units in doc comments are escaped (`\[px\]`, `\[s\]`).
- Explicit parentheses around sub-expressions; `powf(2.0)` for squares.
- Comments say why, not what. Doc comments are one line per paragraph, not wrapped.
- Every `if` / `for` / `match` body on its own lines, apart from short guards and short iterator chains.
- Components are builders, marked `#[must_use]`, with defaults that look right without configuration.
- Animations use real time (`ui.input(|input| input.time)`), never frame counts, and only request repaints while something moves.


## Checks
There are no unit tests in the repository: components are checked by building and by using them in the gallery.

```sh
cargo clippy --all-targets    # no warnings
cargo doc --no-deps           # no warnings
cargo run --example gallery
```

In the gallery, go through every page in light and dark mode, with both presets. Pages with interaction to try by hand: charts (hover, μ / σ, legend clicks, zoom, span and cursor, PDF export: open it, zoom in, select the text), the disabled icon button, 3D (hover, turn, PDF export), file menu and attachments (native dialogs), docks (on the dock layout page: drag panels, lock them with "Docking", "Reset layout"; everywhere: right-click the tab of "Live signal" and move it to "3D & simulation", then "Reset" it; pop a panel out with the arrow of its tab bar, move another panel into that window and split them there, move the window to another monitor, close it: each panel returns to its last dock).


## Releases
Airframe is released only as git tags on GitHub; it is not published on crates.io.

1. Set the version in `Cargo.toml`.
2. Run the checks.
3. Commit and push to `master`. The workflow `.github/workflows/tag.yml` then creates the tag `vX.Y.Z` on that commit; do not create it by hand. It does not run the checks, so step 2 is what keeps a broken version from being tagged.

The `[dependencies]` examples in `README.md` and here use the placeholder `v0.x.x`, so they do not change with a release.

Versions follow semantic versioning: while the version is 0.x, a minor bump (0.1 → 0.2) may break the API.
