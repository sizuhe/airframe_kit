//! Feedback: [`Alert`] (message box), [`Marker`] (small status badge), [`Progress`] (determinate or indeterminate bar), [`Spinner`] and [`RichTooltip`].
//!
//! ```ignore
//! Alert::new(Tone::Warning, "Inputs changed: press Calculate").show(ui);
//! ui.add(Marker::new("Calculated").tone(Tone::Success));
//! ui.add(Progress::new(0.4).label("Solving"));
//! ```



use eframe::egui;
use egui::{Rect, Response, RichText, Sense, Stroke, Ui, Vec2, Widget};

use crate::icons::{self, CHECK_CIRCLE, INFO, WARNING, X, X_CIRCLE};
use crate::theme::{Theme, Tone, palette, tint};
use crate::utils::constants::{
  ALERT_EDGE, ALERT_ICON_GAP, ALERT_MARGIN, BORDER_WIDTH, FRACTION_TO_PERCENT, MARKER_DOT_RADIUS, MARKER_DOT_SPACE, MARKER_DOT_X, MARKER_FILL_ALPHA, MARKER_PADDING, MARKER_STROKE_ALPHA,
  MARKER_TEXT_SIZE, PROGRESS_BLOCK_FRACTION, PROGRESS_HEIGHT, PROGRESS_SWEEP_PERIOD, PROGRESS_TRACK_ALPHA, SPINNER_SIZE, TEXT_SIZE_SMALL,
};





// ==================== FUNCTIONS ====================
/// Icon that goes with a tone in alerts.
fn tone_icon(tone: Tone) -> &'static str {
  match tone {
    Tone::Success => CHECK_CIRCLE,
    Tone::Warning => WARNING,
    Tone::Error => X_CIRCLE,
    Tone::Neutral | Tone::Accent | Tone::Info => INFO,
  }
}



// ==================== STRUCTS ====================
/// Message box with an icon, a tinted background and a coloured edge on the left.
#[must_use = "call `.show(ui)`"]
pub struct Alert {
  tone: Tone,
  title: Option<String>,
  text: String,
  dismissible: bool,
}


impl Alert {
  pub fn new(tone: Tone, text: impl Into<String>) -> Self {
    Alert {
      tone,
      title: None,
      text: text.into(),
      dismissible: false,
    }
  }


  /// Bold first line.
  pub fn title(mut self, title: impl Into<String>) -> Self {
    self.title = Some(title.into());
    self
  }


  /// Adds a close button; [`Alert::show`] returns `true` when it is clicked.
  pub fn dismissible(mut self) -> Self {
    self.dismissible = true;
    self
  }


  /// Draws the alert. Returns whether its close button was clicked.
  pub fn show(self, ui: &mut Ui) -> bool {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let color = colors.tone(self.tone);
    let mut closed = false;

    let frame = egui::Frame::new()
      .fill(tint(color, theme.accent_tint))
      .corner_radius(theme.radius_small)
      .inner_margin(ALERT_MARGIN)
      .show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
          // Reserve the icon column, lay out the text, then centre the icon on the first line.
          let (column, _) = ui.allocate_exact_size(Vec2::new(theme.icon_size + ALERT_ICON_GAP, 1.0), Sense::hover());
          let first_line = ui.vertical(|ui| {
            let first = match &self.title {
              Some(title) => ui.label(RichText::new(title).strong().color(colors.text_strong)),
              None => ui.label(&self.text),
            };
            if self.title.is_some() {
              ui.label(&self.text);
            }
            first.rect
          });
          let center = egui::pos2(column.center().x, first_line.inner.center().y);
          crate::icons::paint(ui.painter(), center, tone_icon(self.tone), theme.icon_size, color);

          if self.dismissible {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
              if ui.add(egui::Button::new(X).frame(false)).on_hover_text("Dismiss").clicked() {
                closed = true;
              }
            });
          }
        });
      });

    let rect = frame.response.rect;
    let edge = Rect::from_min_max(rect.min, egui::pos2(rect.left() + ALERT_EDGE, rect.bottom()));
    ui.painter().rect_filled(edge, egui::CornerRadius { nw: theme.radius_small, sw: theme.radius_small, ne: 0, se: 0 }, color);

    closed
  }
}


/// Small tag with a coloured dot and a short label, e.g. a status. Its corners are rounded like the buttons'.
#[must_use = "add it with `ui.add(marker)`"]
pub struct Marker {
  text: String,
  tone: Tone,
  dot: bool,
}


impl Marker {
  pub fn new(text: impl Into<String>) -> Self {
    Marker {
      text: text.into(),
      tone: Tone::Neutral,
      dot: true,
    }
  }


  pub fn tone(mut self, tone: Tone) -> Self {
    self.tone = tone;
    self
  }


  /// Hides the dot (label only).
  pub fn without_dot(mut self) -> Self {
    self.dot = false;
    self
  }
}


impl Widget for Marker {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let color = colors.tone(self.tone);
    let font = egui::FontId::proportional(MARKER_TEXT_SIZE);
    let galley = ui.painter().layout_no_wrap(self.text, font.clone(), colors.text_strong);

    let dot_space = if self.dot {
      MARKER_DOT_SPACE
    } else {
      0.0
    };
    let size = galley.size() + Vec2::new(dot_space, 0.0) + (2.0 * MARKER_PADDING);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());

    let painter = ui.painter();
    let stroke = Stroke::new(BORDER_WIDTH, tint(color, MARKER_STROKE_ALPHA));
    painter.rect(rect, Theme::get(ui.ctx()).radius_small, tint(color, MARKER_FILL_ALPHA), stroke, egui::StrokeKind::Inside);
    if self.dot {
      painter.circle_filled(egui::pos2(rect.left() + MARKER_DOT_X, rect.center().y), MARKER_DOT_RADIUS, color);
    }
    // Centred by the capitals, like the buttons' text (see `icons::cap_middle`).
    let text_pos = egui::pos2(rect.left() + MARKER_PADDING.x + dot_space, rect.center().y - icons::cap_middle(painter, &font));
    painter.galley(text_pos, galley, colors.text_strong);

    response
  }
}


/// Progress bar. With a fraction it fills from the left; [`Progress::indeterminate`] shows a moving block for work of unknown length.
#[must_use = "add it with `ui.add(progress)`"]
pub struct Progress {
  fraction: Option<f32>,
  label: Option<String>,
  tone: Tone,
  height: f32,
}


impl Progress {
  /// `fraction` from 0 (empty) to 1 (full); values outside are clamped.
  pub fn new(fraction: impl egui::emath::Numeric) -> Self {
    Progress {
      fraction: Some((fraction.to_f64() as f32).clamp(0.0, 1.0)),
      label: None,
      tone: Tone::Accent,
      height: PROGRESS_HEIGHT,
    }
  }


  /// Moving block instead of a fill, for work whose length is unknown.
  pub fn indeterminate() -> Self {
    Progress {
      fraction: None,
      ..Self::new(0.0)
    }
  }


  /// Text above the bar. A determinate bar also shows its percentage.
  pub fn label(mut self, label: impl Into<String>) -> Self {
    self.label = Some(label.into());
    self
  }


  pub fn tone(mut self, tone: Tone) -> Self {
    self.tone = tone;
    self
  }


  /// Bar height \[px\].
  pub fn height(mut self, height: f32) -> Self {
    self.height = height;
    self
  }
}


impl Widget for Progress {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let color = colors.tone(self.tone);

    ui.vertical(|ui| {
      if let Some(label) = &self.label {
        ui.horizontal(|ui| {
          ui.label(label);
          if let Some(fraction) = self.fraction {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
              ui.weak(format!("{:.0} %", fraction * FRACTION_TO_PERCENT));
            });
          }
        });
      }

      let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), self.height), Sense::hover());
      let radius = self.height / 2.0;
      let painter = ui.painter();
      painter.rect_filled(rect, radius, tint(colors.border, PROGRESS_TRACK_ALPHA));

      let filled = match self.fraction {
        Some(fraction) => Rect::from_min_size(rect.min, Vec2::new(rect.width() * fraction, rect.height())),
        None => {
          // A block a fraction of the bar wide, sweeping across once per period.
          let phase = ((ui.input(|input| input.time) % PROGRESS_SWEEP_PERIOD) / PROGRESS_SWEEP_PERIOD) as f32;
          let block = rect.width() * PROGRESS_BLOCK_FRACTION;
          let left = rect.left() - block + ((rect.width() + block) * phase);
          ui.ctx().request_repaint();
          Rect::from_min_max(egui::pos2(left.max(rect.left()), rect.top()), egui::pos2((left + block).min(rect.right()), rect.bottom()))
        }
      };
      if filled.width() > 0.0 {
        painter.rect_filled(filled, radius, color);
      }

      response
    })
    .inner
  }
}


/// Spinning indicator with an optional label on its right.
#[must_use = "add it with `ui.add(spinner)`"]
pub struct Spinner {
  size: f32,
  label: Option<String>,
}


impl Spinner {
  pub fn new() -> Self {
    Spinner {
      size: SPINNER_SIZE,
      label: None,
    }
  }


  /// Diameter \[px\].
  pub fn size(mut self, size: f32) -> Self {
    self.size = size;
    self
  }


  pub fn label(mut self, label: impl Into<String>) -> Self {
    self.label = Some(label.into());
    self
  }
}


impl Default for Spinner {
  fn default() -> Self {
    Self::new()
  }
}


impl Widget for Spinner {
  fn ui(self, ui: &mut Ui) -> Response {
    ui.horizontal(|ui| {
      let response = ui.add(egui::Spinner::new().size(self.size).color(palette(ui).accent));
      if let Some(label) = self.label {
        ui.label(label);
      }
      response
    })
    .inner
  }
}


/// Tooltip with a bold title, a body and an optional keyboard shortcut. Attach it to any response.
///
/// ```ignore
/// let response = ui.add(IconButton::new(icons::FLOPPY_DISK));
/// RichTooltip::new("Save").body("Writes the design to a file").shortcut("Ctrl+S").attach(response);
/// ```
#[must_use = "call `.attach(response)`"]
pub struct RichTooltip {
  title: String,
  body: Option<String>,
  shortcut: Option<String>,
}


impl RichTooltip {
  pub fn new(title: impl Into<String>) -> Self {
    RichTooltip {
      title: title.into(),
      body: None,
      shortcut: None,
    }
  }


  pub fn body(mut self, body: impl Into<String>) -> Self {
    self.body = Some(body.into());
    self
  }


  pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
    self.shortcut = Some(shortcut.into());
    self
  }


  /// Shows the tooltip while `response` is hovered and returns the response.
  pub fn attach(self, response: Response) -> Response {
    response.on_hover_ui(|ui| {
      let colors = palette(ui);
      ui.horizontal(|ui| {
        ui.label(RichText::new(&self.title).strong().color(colors.text_strong));
        if let Some(shortcut) = &self.shortcut {
          ui.label(RichText::new(shortcut).monospace().size(TEXT_SIZE_SMALL).color(colors.text_weak));
        }
      });
      if let Some(body) = &self.body {
        ui.label(body);
      }
    })
  }
}
