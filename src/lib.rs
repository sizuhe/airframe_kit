//! Airframe: a reusable component kit on top of egui / eframe, first built for the Helmholtz cage builder.
//!
//! Add it to an app with `airframe_kit = { git = "https://github.com/sizuhe/airframe_kit", tag = "v0.1.0" }` and see every component with `cargo run --example gallery`.
//!
//! # Conventions
//! * **Builders.** Every component is a struct built with `Component::new(...)` and chained options. Simple widgets implement [`egui::Widget`](eframe::egui::Widget) (`ui.add(Button::primary("Save"))`); containers have `.show(ui, |ui| ...)`.
//! * **Theme.** Colours, fonts, radii and sizes come from the [`Theme`] installed with [`Theme::install`], never from literals inside components. A theme is made from four colours per mode ([`ThemeColors`]); [`palette`] gives the derived colours of the current light / dark mode.
//! * **Tones.** Components that carry meaning take a [`Tone`]: neutral, accent, success, warning, error or info.
//! * **Icons.** [`icons`] re-exports the Phosphor icon font: any icon constant can go in any text.
//! * **egui first.** When egui already has a good widget, Airframe only styles it or adds a label; components are written from scratch only when egui has nothing equivalent or the design needs it.
//!
//! # Modules
//! | Module | Components |
//! |:--|:--|
//! | [`theme`] | [`Theme`], [`ThemeColors`], [`Palette`], [`Tone`], [`ThemeSwitch`] |
//! | [`color`] | Oklab mixing, lightness and WCAG contrast helpers used to derive palettes |
//! | [`buttons`] | [`Button`], [`IconButton`], [`Toggle`], [`Switch`] |
//! | [`inputs`] | [`TextInput`], [`NumberInput`], [`Slider`], [`Checkbox`], [`Select`], [`Combobox`] |
//! | [`feedback`] | [`Alert`], [`Marker`], [`Progress`], [`Spinner`], [`RichTooltip`] |
//! | [`navigation`] | [`Tabs`], [`Segmented`], [`Accordion`], [`DropdownMenu`], [`MenuItem`], [`Sidebar`] (with a [`Logo`]), [`SidebarItem`] |
//! | [`layout`] | [`Card`], [`SplitView`], [`GridLayout`], [`Form`], headings |
//! | [`dock`] | [`Dock`]: freeform panels (drag to split, stack as tabs or float), or a locked layout |
//! | [`data`] | [`DataTable`], [`Attachment`] |
//! | [`bars`] | [`TopBar`], [`StatusBar`], [`Toolbar`] |
//! | [`window`] | [`Decorations`] (title bar, WhiteSur-style window controls, corner button), [`WindowState`], [`native_options`] |
//! | [`charts`] | [`Chart2D`] (mean and ±1σ buttons, PDF export, help), [`Statistics`](charts::Statistics) |
//! | [`files`] | [`FileDialogs`], [`FileRequest`]: the operating system's own Open / Save / folder dialogs, without blocking the UI |
//! | [`scene`] | [`Scene3D`] (GPU or CPU renderer; hover info, PDF export, controls help), [`OrbitCamera`], [`Scene`], [`Colormap`], [`ColorBar`], [`Playback`], [`PlaybackControls`] |
//! | [`perf`] | [`FrameStats`] |
//!
//! # 3D scenes and simulations
//! [`scene`] is a core part of the kit, not an add-on. A [`Scene`] is a list of primitives in world coordinates (lines, points, arrows, triangles, labels), independent of how it is drawn. [`Scene3D`] owns the view: camera control, projection and drawing. It is drawn on the GPU (OpenGL shaders, depth buffer) when available and on the CPU with egui shapes otherwise; [`Scene3D::cache_key`] skips rebuilding and re-uploading a scene that did not change. [`Playback`] drives animated simulations and [`Colormap`] / [`ColorBar`] map values to colours.



/// Version of the kit, read from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Licence of the kit (SPDX expression), read from `Cargo.toml`.
pub const LICENSE: &str = env!("CARGO_PKG_LICENSE");

pub mod bars;
pub mod buttons;
pub mod charts;
pub mod color;
pub mod data;
pub mod dock;
pub mod feedback;
pub mod files;
pub mod icons;
pub mod inputs;
pub mod layout;
pub mod navigation;
pub mod perf;
mod overlay;
pub mod scene;
pub mod theme;
pub mod window;

pub use bars::{StatusBar, Toolbar, TopBar};
pub use buttons::{Button, IconButton, Size, Switch, Toggle};
pub use charts::Chart2D;
pub use data::{Attachment, AttachmentResponse, DataTable};
pub use dock::{Dock, DockLayout, NodeIndex};
pub use feedback::{Alert, Marker, Progress, RichTooltip, Spinner};
pub use files::{FileDialogs, FileRequest};
pub use inputs::{Checkbox, Combobox, NumberInput, Select, Slider, TextInput};
pub use layout::{Card, Form, GridLayout, SplitView};
pub use navigation::{Accordion, DropdownMenu, MenuItem, Logo, Segmented, Sidebar, SidebarItem, Tabs};
pub use perf::FrameStats;
pub use scene::{ColorBar, Colormap, OrbitCamera, Playback, PlaybackControls, Renderer, Scene, Scene3D};
pub use theme::{Palette, Theme, ThemeColors, ThemeSwitch, Tone, palette};
pub use window::{Decorations, WindowState, native_options};
