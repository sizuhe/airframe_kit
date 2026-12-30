//! Bars: [`TopBar`] (panel along the top), [`StatusBar`] (Zed-like panel along the bottom) and [`Toolbar`] (framed row of tool buttons).
//!
//! ```ignore
//! StatusBar::new("status").show(ui, |ui| {
//!   ui.add(IconButton::new(icons::RULER).selected(true));
//!   airframe_kit::layout::right_aligned(ui, |ui| ui.weak("Saved"));
//! });
//! ```



use eframe::egui;
use egui::{InnerResponse, Ui};

use crate::theme::{Theme, palette};
use crate::utils::constants::{BAR_MARGIN, BORDER_WIDTH, STATUS_BAR_HEIGHT, TOOLBAR_ITEM_GAP, TOOLBAR_MARGIN, TOOLBAR_SEPARATOR_SPACING, TOP_BAR_HEIGHT};





// ==================== STRUCTS ====================
/// Panel along the top of the window in the chrome colour, with its content in one centred row. Add it before the central panel.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct TopBar {
  id: egui::IdSalt,
  height: f32,
}


impl TopBar {
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    TopBar {
      id: egui::IdSalt::new(id_salt),
      height: TOP_BAR_HEIGHT,
    }
  }


  /// Height \[px\].
  pub fn height(mut self, height: f32) -> Self {
    self.height = height;
    self
  }


  pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    egui::Panel::top(self.id)
      .exact_size(self.height)
      .frame(egui::Frame::new().fill(palette(ui).chrome).inner_margin(egui::Margin::symmetric(BAR_MARGIN, 0)))
      .show(ui, |ui| ui.horizontal_centered(add_contents).inner)
  }
}


/// Panel along the bottom of the window in the chrome colour, like Zed's: mode buttons on the left and status or menus on the right (use [`right_aligned`](crate::layout::right_aligned)). Add it before the central panel.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct StatusBar {
  id: egui::IdSalt,
  height: f32,
}


impl StatusBar {
  /// Space between the bar's left and right ends and its content \[px\].
  pub const MARGIN: i8 = BAR_MARGIN;


  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    StatusBar {
      id: egui::IdSalt::new(id_salt),
      height: STATUS_BAR_HEIGHT,
    }
  }


  /// Height \[px\].
  pub fn height(mut self, height: f32) -> Self {
    self.height = height;
    self
  }


  pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    egui::Panel::bottom(self.id)
      .exact_size(self.height)
      .frame(egui::Frame::new().fill(palette(ui).chrome).inner_margin(egui::Margin::symmetric(Self::MARGIN, 0)))
      .show(ui, |ui| ui.horizontal_centered(add_contents).inner)
  }
}


/// Framed horizontal group of tool buttons. Use [`Toolbar::separator`] between groups.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct Toolbar;


impl Toolbar {
  pub fn new() -> Self {
    Toolbar
  }


  /// Thin vertical line between groups of tools.
  pub fn separator(ui: &mut Ui) {
    ui.add(egui::Separator::default().vertical().spacing(TOOLBAR_SEPARATOR_SPACING));
  }


  pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());

    egui::Frame::new()
      .fill(colors.surface)
      .stroke(egui::Stroke::new(BORDER_WIDTH, colors.border))
      .corner_radius(theme.radius_small)
      .inner_margin(TOOLBAR_MARGIN)
      .show(ui, |ui| {
        ui.horizontal(|ui| {
          ui.spacing_mut().item_spacing.x = TOOLBAR_ITEM_GAP;
          add_contents(ui)
        })
        .inner
      })
  }
}


impl Default for Toolbar {
  fn default() -> Self {
    Self::new()
  }
}
