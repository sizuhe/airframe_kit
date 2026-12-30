//! Colour maps for data ([`Colormap`]) and their legend ([`ColorBar`]).
//!
//! The maps are piecewise-linear approximations of the matplotlib maps of the same name (5 stops each), close enough for display but not for reading exact values off colours.



use eframe::egui;
use egui::{Color32, Rect, Response, Sense, Stroke, Ui, Vec2, Widget};

use crate::choice::Choice;
use crate::theme::palette;
use crate::utils::constants::{
  BORDER_WIDTH, COLORBAR_DECIMALS, COLORBAR_NUMBER_ROOM, COLORBAR_PIECE_OVERLAP, COLORBAR_STEPS, COLORBAR_TEXT_GAP, COLORBAR_TEXT_GAP_BELOW, COLORBAR_THICKNESS,
  COLORBAR_VERTICAL_LENGTH, COLORMAP_COOLWARM, COLORMAP_GRAYSCALE, COLORMAP_INFERNO, COLORMAP_PLASMA, COLORMAP_VIRIDIS, TEXT_SIZE_CAPTION, TEXT_SIZE_SMALL,
};





// ==================== STRUCTS ====================
/// Map from a value in [0, 1] to a colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Colormap {
  /// Dark blue to yellow, perceptually uniform: the default for magnitudes.
  #[default]
  Viridis,
  /// Dark blue to yellow through magenta.
  Plasma,
  /// Black to pale yellow through red.
  Inferno,
  /// Blue to red through grey: for signed values around zero.
  Coolwarm,
  Grayscale,
}


impl Colormap {
  /// Every map, for pickers.
  pub const ALL: [Colormap; 5] = [Colormap::Viridis, Colormap::Plasma, Colormap::Inferno, Colormap::Coolwarm, Colormap::Grayscale];


  pub fn name(self) -> &'static str {
    match self {
      Colormap::Viridis => "Viridis",
      Colormap::Plasma => "Plasma",
      Colormap::Inferno => "Inferno",
      Colormap::Coolwarm => "Coolwarm",
      Colormap::Grayscale => "Grayscale",
    }
  }


  /// Colour stops at 0, 0.25, 0.5, 0.75 and 1.
  fn stops(self) -> [[u8; 3]; 5] {
    match self {
      Colormap::Viridis => COLORMAP_VIRIDIS,
      Colormap::Plasma => COLORMAP_PLASMA,
      Colormap::Inferno => COLORMAP_INFERNO,
      Colormap::Coolwarm => COLORMAP_COOLWARM,
      Colormap::Grayscale => COLORMAP_GRAYSCALE,
    }
  }


  /// Colour at `t` in [0, 1] (clamped).
  pub fn sample(self, t: f64) -> Color32 {
    let stops = self.stops();
    let position = t.clamp(0.0, 1.0) * (stops.len() - 1) as f64;
    // `as` truncates, which is floor and round (after + 0.5) for these non-negative values, without a libm call per channel.
    let index = (position as usize).min(stops.len() - 2);
    let fraction = position - index as f64;
    let mix = |a: u8, b: u8| (a as f64 + ((b as f64 - a as f64) * fraction) + 0.5) as u8;
    let low = stops[index];
    let high = stops[index + 1];

    Color32::from_rgb(mix(low[0], high[0]), mix(low[1], high[1]), mix(low[2], high[2]))
  }


  /// Colour of `value` on a scale from `min` to `max`. A zero-width range gives the middle colour.
  pub fn map(self, value: f64, min: f64, max: f64) -> Color32 {
    let span = max - min;
    if span == 0.0 {
      return self.sample(0.5);
    }

    self.sample((value - min) / span)
  }
}


impl Choice for Colormap {
  const ALL: &'static [Colormap] = &Colormap::ALL;


  fn label(self) -> &'static str {
    self.name()
  }
}


/// Legend of a colour map: a gradient bar with the range at its ends and an optional label.
#[must_use = "add it with `ui.add(color_bar)`"]
pub struct ColorBar {
  colormap: Colormap,
  min: f64,
  max: f64,
  label: Option<String>,
  decimals: usize,
  length: Option<f32>,
  vertical: bool,
}


impl ColorBar {
  pub fn new(colormap: Colormap, min: f64, max: f64) -> Self {
    ColorBar {
      colormap,
      min,
      max,
      label: None,
      decimals: COLORBAR_DECIMALS,
      length: None,
      vertical: false,
    }
  }


  /// Quantity and unit, e.g. `"|B| [µT]"`.
  pub fn label(mut self, label: impl Into<String>) -> Self {
    self.label = Some(label.into());
    self
  }


  pub fn decimals(mut self, decimals: usize) -> Self {
    self.decimals = decimals;
    self
  }


  /// Length of the bar \[px\]. By default a horizontal bar fills the available width and a vertical one is 180 px.
  pub fn length(mut self, length: f32) -> Self {
    self.length = Some(length);
    self
  }


  /// Vertical bar, low values at the bottom.
  pub fn vertical(mut self) -> Self {
    self.vertical = true;
    self
  }
}


impl Widget for ColorBar {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let font = egui::FontId::proportional(TEXT_SIZE_SMALL);
    let min_text = format!("{:.*}", self.decimals, self.min);
    let max_text = format!("{:.*}", self.decimals, self.max);

    let draw = |ui: &mut Ui| {
      if let Some(label) = &self.label {
        ui.label(egui::RichText::new(label).size(TEXT_SIZE_CAPTION).color(colors.text));
      }
      let size = if self.vertical {
        Vec2::new(COLORBAR_THICKNESS, self.length.unwrap_or(COLORBAR_VERTICAL_LENGTH))
      } else {
        Vec2::new(self.length.unwrap_or(ui.available_width()), COLORBAR_THICKNESS)
      };
      let (rect, response) = ui.allocate_exact_size(size, Sense::hover());

      for step in 0..COLORBAR_STEPS {
        let start = step as f32 / COLORBAR_STEPS as f32;
        let end = (step + 1) as f32 / COLORBAR_STEPS as f32;
        let color = self.colormap.sample(((start + end) / 2.0) as f64);
        let piece = if self.vertical {
          Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - (end * rect.height())),
            egui::pos2(rect.right(), rect.bottom() - (start * rect.height())),
          )
        } else {
          Rect::from_min_max(
            egui::pos2(rect.left() + (start * rect.width()), rect.top()),
            egui::pos2(rect.left() + (end * rect.width()), rect.bottom()),
          )
        };
        ui.painter().rect_filled(piece.expand(COLORBAR_PIECE_OVERLAP), 0.0, color);
      }
      ui.painter().rect_stroke(rect, 0.0, Stroke::new(BORDER_WIDTH, colors.border), egui::StrokeKind::Outside);

      let painter = ui.painter();
      if self.vertical {
        painter.text(
          rect.right_bottom() + Vec2::new(COLORBAR_TEXT_GAP, 0.0),
          egui::Align2::LEFT_BOTTOM,
          &min_text,
          font.clone(),
          colors.text,
        );
        painter.text(
          rect.right_top() + Vec2::new(COLORBAR_TEXT_GAP, 0.0),
          egui::Align2::LEFT_TOP,
          &max_text,
          font.clone(),
          colors.text,
        );
      } else {
        painter.text(
          rect.left_bottom() + Vec2::new(0.0, COLORBAR_TEXT_GAP_BELOW),
          egui::Align2::LEFT_TOP,
          &min_text,
          font.clone(),
          colors.text,
        );
        painter.text(
          rect.right_bottom() + Vec2::new(0.0, COLORBAR_TEXT_GAP_BELOW),
          egui::Align2::RIGHT_TOP,
          &max_text,
          font.clone(),
          colors.text,
        );
        ui.add_space(COLORBAR_NUMBER_ROOM); // Room for the numbers under the bar.
      }
      response
    };

    ui.vertical(draw).inner
  }
}
