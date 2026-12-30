//! [`AppWindow`]: opens the window of an app that uses Airframe, with its size, icon and theme in one place.
//!
//! ```ignore
//! fn main() -> eframe::Result {
//!   AppWindow::new("My app").size([900.0, 600.0]).run(|_creation| MyApp::default())
//! }
//! ```
//!
//! The app itself is a normal [`eframe::App`]. For anything this does not cover, call [`native_options`] and `eframe::run_native` instead.



use eframe::egui;
use egui::{Id, Vec2};

use crate::theme::Theme;
use crate::utils::constants::{WINDOW_MIN_SIZE_DEFAULT, WINDOW_SIZE_DEFAULT};
use crate::window::native_options;





// ==================== FUNCTIONS ====================
/// Key of the smallest window size in egui's memory, where the window decorations read it.
pub(crate) fn min_size_id() -> Id {
  Id::unique("airframe_min_size")
}



// ==================== STRUCTS ====================
/// Window of an app: without the system frame (draw [`Decorations`](crate::Decorations)) and ready for the GPU renderer.
#[must_use = "call `.run(|creation| app)`"]
pub struct AppWindow {
  name: String,
  size: [f32; 2],
  min_size: [f32; 2],
  icon: Option<&'static [u8]>,
  theme: Theme,
}


impl AppWindow {
  /// `name` is the window title and identifies the app to the system.
  pub fn new(name: impl Into<String>) -> Self {
    AppWindow {
      name: name.into(),
      size: WINDOW_SIZE_DEFAULT,
      min_size: WINDOW_MIN_SIZE_DEFAULT,
      icon: None,
      theme: Theme::default(),
    }
  }


  /// Initial size \[px\].
  pub fn size(mut self, size: [f32; 2]) -> Self {
    self.size = size;
    self
  }


  /// Smallest size \[px\].
  pub fn min_size(mut self, min_size: [f32; 2]) -> Self {
    self.min_size = min_size;
    self
  }


  /// Window and taskbar icon: the bytes of a PNG file, e.g. from `include_bytes!`. Wayland takes it from the app's `.desktop` file instead, and macOS from the app bundle.
  pub fn icon(mut self, png: &'static [u8]) -> Self {
    self.icon = Some(png);
    self
  }


  /// Theme of the app; [`Theme::default`] otherwise. Light / dark follows the system either way.
  pub fn theme(mut self, theme: Theme) -> Self {
    self.theme = theme;
    self
  }


  /// Opens the window and runs the app that `create` makes until the window is closed.
  pub fn run<App: eframe::App + 'static>(self, create: impl FnOnce(&eframe::CreationContext<'_>) -> App + 'static) -> eframe::Result {
    let mut options = native_options(&self.name, self.size, self.min_size);
    // An unreadable icon is not worth failing for: the system then shows its own.
    if let Some(Ok(icon)) = self.icon.map(eframe::icon_data::from_png_bytes) {
      options.viewport = options.viewport.with_icon(icon);
    }

    eframe::run_native(&self.name, options, Box::new(move |creation| {
      self.theme.install(&creation.egui_ctx);
      creation.egui_ctx.data_mut(|data| data.insert_temp(min_size_id(), Vec2::from(self.min_size)));
      Ok(Box::new(create(creation)))
    }))
  }
}
