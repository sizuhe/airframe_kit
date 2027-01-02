<p align="center"><img src="assets/logo/airframe-dark.svg" alt="Airframe logo" width="220"></p>



# Airframe kit
Airframe is a kit of ready-made interface components for desktop apps written in [Rust](https://www.rust-lang.org/) with [egui](https://github.com/emilk/egui). It gives software tools a clean, consistent look out of the box: themed buttons and inputs, cards and grids, menus and sidebars, 2D charts with statistics, and interactive 3D views for simulations.

![Airframe gallery in a light theme: line and scatter chart with a marked span and a cursor line, a bar chart, and a live signal in a dockable panel](docs/images/airframe00.png)



# What it is
egui is a fast, simple library for drawing app interfaces from Rust code. It gives you the basic pieces (labels, buttons, sliders) and leaves the look and the bigger building blocks to you. Airframe adds those: one theme for the whole app and components a level above egui's, so a window is put together from cards, forms, charts and 3D views instead of drawing every widget by hand.


## Features
- **Components:** buttons, toggles, switches, text and number inputs, sliders, selects, searchable comboboxes, tabs, segmented controls, accordions, dropdown menus, a collapsible sidebar, alerts, status markers, progress bars, spinners, data tables and file attachments.
- **Layout:** cards, split views, responsive grids (cells in aligned rows, or a free grid where each cell starts right under the one above), forms, freely dockable panels (drag to split or stack as tabs, or lock the layout) that can also be moved to docks on other pages, or popped out to their own window where they can be docked again.
- **2D charts:** lines, scatter points and bars, with a legend, values on hover, mean and standard-deviation overlays, a cursor line and marked spans, vector PDF export of the current view (sharp at any zoom, with selectable text), and smooth drawing of series with millions of points.
- **3D views:** interactive scenes drawn on the GPU: surfaces, vector fields, points, arrows and labels, colour maps with their legend, playback controls for animations, information on hover and PDF export (as a picture).

![The 3D simulation page in a dark theme: a surface, a vector field and orbiting particles with a colour map legend, playback controls and a field profile chart](docs/images/airframe01.png)

![Cards, a data table, file attachments, a full-width form and a free grid in a dark theme](docs/images/airframe02.png)



# Try it
## Requirements
- **Rust 1.95 or newer**, installed with [rustup](https://rustup.rs/).
- **Linux, Windows or macOS.** Besides what the Rust toolchain itself needs (the MSVC Build Tools on Windows, the Xcode Command Line Tools on macOS), only Linux needs extra packages. macOS has not been tested yet.
- **On Linux only**, the packages egui needs to open windows (Debian / Ubuntu):
  ```sh
  sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
  ```
  The Open and Save dialogs use the desktop's own dialog (GNOME and KDE include it) or, if there is none (WSL, minimal window managers), `zenity`: `sudo apt-get install zenity`. The "System" light / dark choice asks the desktop through `dbus-send` (package `dbus`, already on nearly every desktop); without it, "System" is light.


## Run the gallery
The gallery shows every component, one page per group, and is the quickest way to see what Airframe does:

```sh
git clone https://github.com/sizuhe/airframe_kit.git
cd airframe_kit
cargo run --example gallery
```


## Use it in your app
Airframe is not published on crates.io; add it from GitHub, pinned to a release:

```toml
[dependencies]
airframe_kit = { git = "https://github.com/sizuhe/airframe_kit", tag = "v0.x.x" }
eframe = { version = "0.38", default-features = false, features = ["default_fonts", "glow", "wayland", "x11"] }
```

> Replace `v0.x.x` with the latest tag on the repository's Releases page. The example below needs `v0.2.0` or later.

A minimal app with Airframe's window and a card:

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

The [developer guide](DEVELOPERS.md) covers every component, theming, performance and how to work on Airframe itself. The source code of the gallery (`examples/gallery.rs`) is a working example of each component.


## Third-party software
Airframe builds on other open-source libraries, which come with their own licences. The main ones:

| Library | Used for | Licence |
|:--|:--|:--|
| [egui / eframe](https://github.com/emilk/egui) | interface and windows | MIT OR Apache-2.0 |
| [egui_plot](https://github.com/emilk/egui_plot) | 2D charts | MIT OR Apache-2.0 |
| [egui_dock](https://github.com/anhosh/egui_dock) | dockable panels | MIT |
| [egui-phosphor](https://github.com/amPerl/egui-phosphor) and [Phosphor Icons](https://phosphoricons.com/) | icons | MIT OR Apache-2.0 (icons: MIT) |
| [rfd](https://github.com/PolyMeilex/rfd) | file dialogs | MIT |
| egui's default fonts | text | Ubuntu Font Licence, SIL Open Font License, MIT |
