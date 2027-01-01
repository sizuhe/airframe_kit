//! Buttons: [`Button`] (primary, secondary, ghost, danger), [`IconButton`] (frameless, for bars), [`Toggle`] (stays pressed) and [`Switch`] (on / off slider).
//!
//! ```ignore
//! if ui.add(Button::primary("Calculate").icon(icons::CALCULATOR).full_width()).clicked() { ... }
//! ui.add(Switch::new(&mut enabled).label("Live update"));
//! ```



use eframe::egui;
use egui::response::Flags;
use egui::{Align, FontId, Response, Sense, Ui, Vec2, Widget};

use crate::icons;
use crate::layout::{fills_width, own_width};
use crate::theme::{Theme, palette};
use crate::utils::constants::{
  BUTTON_HEIGHT_LARGE, BUTTON_HEIGHT_MEDIUM, BUTTON_HEIGHT_SMALL, BUTTON_PADDING, BUTTON_TEXT_LARGE, BUTTON_TEXT_MEDIUM, BUTTON_TEXT_SMALL, SWITCH_KNOB_INSET, SWITCH_TRACK,
};
use crate::utils::style::{icon_button_size, item_colors};





// ==================== STRUCTS ====================
/// Height and text size of a [`Button`], [`Toggle`] or [`Segmented`](crate::Segmented), on one scale so they line up in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
  Small,
  #[default]
  Medium,
  Large,
}


impl Size {
  /// Outer height \[px\].
  pub(crate) fn height(self) -> f32 {
    match self {
      Size::Small => BUTTON_HEIGHT_SMALL,
      Size::Medium => BUTTON_HEIGHT_MEDIUM,
      Size::Large => BUTTON_HEIGHT_LARGE,
    }
  }


  /// Text size \[px\].
  pub(crate) fn text_size(self) -> f32 {
    match self {
      Size::Small => BUTTON_TEXT_SMALL,
      Size::Medium => BUTTON_TEXT_MEDIUM,
      Size::Large => BUTTON_TEXT_LARGE,
    }
  }
}


/// Look of a [`Button`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variant {
  /// Accent fill: the main action of a view.
  Primary,
  /// Normal egui button.
  Secondary,
  /// No frame until hovered.
  Ghost,
  /// Error fill: destructive actions.
  Danger,
}


/// Text button with an optional icon.
#[must_use = "add it with `ui.add(button)`"]
pub struct Button {
  text: String,
  icon: Option<&'static str>,
  variant: Variant,
  size: Size,
  full_width: bool,
  tooltip: Option<String>,
  enabled: bool,
}


impl Button {
  fn new(text: impl Into<String>, variant: Variant) -> Self {
    Button {
      text: text.into(),
      icon: None,
      variant,
      size: Size::default(),
      full_width: false,
      tooltip: None,
      enabled: true,
    }
  }


  /// Main action of a view, in the accent colour.
  pub fn primary(text: impl Into<String>) -> Self {
    Self::new(text, Variant::Primary)
  }


  /// Ordinary action.
  pub fn secondary(text: impl Into<String>) -> Self {
    Self::new(text, Variant::Secondary)
  }


  /// Low-emphasis action: no frame until hovered.
  pub fn ghost(text: impl Into<String>) -> Self {
    Self::new(text, Variant::Ghost)
  }


  /// Destructive action, in the error colour.
  pub fn danger(text: impl Into<String>) -> Self {
    Self::new(text, Variant::Danger)
  }


  /// Icon before the text, e.g. `icons::FLOPPY_DISK`.
  pub fn icon(mut self, icon: &'static str) -> Self {
    self.icon = Some(icon);
    self
  }


  pub fn size(mut self, size: Size) -> Self {
    self.size = size;
    self
  }


  /// Takes the whole available width.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }


  pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
    self.tooltip = Some(tooltip.into());
    self
  }


  /// Greyed out and not clickable when `false`.
  pub fn enabled(mut self, enabled: bool) -> Self {
    self.enabled = enabled;
    self
  }
}


impl Widget for Button {
  /// egui draws the frame and handles the clicks; the icon and text are painted on top, centred by their shapes (see [`icons::paint_label`]).
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let font = FontId::proportional(self.size.text_size());
    let icon_size = self.size.text_size();
    let (fill, mut color) = match self.variant {
      Variant::Primary => (Some(colors.accent), colors.on_accent),
      Variant::Danger => (Some(colors.error), colors.background),
      Variant::Secondary | Variant::Ghost => (None, colors.text_strong),
    };

    let (_, content_width) = icons::label_layout(ui.painter(), self.icon.map(|icon| (icon, icon_size)), &self.text, &font, color);
    let width = if self.full_width {
      ui.available_width()
    } else {
      content_width + (2.0 * BUTTON_PADDING)
    };
    let mut button = egui::Button::new("").min_size(Vec2::new(width, self.size.height()));
    if let Some(fill) = fill {
      button = button.fill(fill);
    }
    if self.variant == Variant::Ghost {
      button = button.frame_when_inactive(false);
    }

    let response = ui.add_enabled(self.enabled, button);
    if !self.enabled {
      color = color.gamma_multiply(ui.visuals().disabled_alpha());
    }
    icons::paint_label(ui.painter(), response.rect, Align::Center, self.icon.map(|icon| (icon, icon_size)), &self.text, &font, color);
    match self.tooltip {
      Some(tooltip) => response.on_hover_text(tooltip),
      None => response,
    }
  }
}


/// Frameless icon button, highlighted while selected. The building block of bars and toolbars.
#[must_use = "add it with `ui.add(icon_button)`"]
pub struct IconButton {
  icon: &'static str,
  selected: bool,
  tooltip: Option<String>,
  size: Option<f32>,
  full_width: bool,
  enabled: bool,
}


impl IconButton {
  pub fn new(icon: &'static str) -> Self {
    IconButton {
      icon,
      selected: false,
      tooltip: None,
      size: None,
      full_width: false,
      enabled: true,
    }
  }


  /// Shows the button as active (e.g. the current mode).
  pub fn selected(mut self, selected: bool) -> Self {
    self.selected = selected;
    self
  }


  pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
    self.tooltip = Some(tooltip.into());
    self
  }


  /// Icon size \[px\]; the theme's icon size by default.
  pub fn size(mut self, size: f32) -> Self {
    self.size = Some(size);
    self
  }


  /// Takes the whole available width; a column of [`fill_width`](crate::layout::fill_width) does not, because an icon has nothing to fill it with.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }


  /// Greyed out and not clickable when `false`, like [`Button::enabled`]. The tooltip still shows, because the icon alone may not say what the button does. A click on it is not passed to what is under it, such as an [`Accordion`](crate::Accordion) header.
  pub fn enabled(mut self, enabled: bool) -> Self {
    self.enabled = enabled;
    self
  }
}


impl Widget for IconButton {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let size = self.size.unwrap_or(theme.icon_size);

    // Square-ish button around the icon, painted by hand so the icon's ink is exactly centred.
    let mut button_size = icon_button_size(size);
    if self.full_width {
      button_size.x = ui.available_width();
    }
    // Disabled: it still takes the click, so the click never reaches what is under it (egui skips disabled widgets
    // when it looks for the one clicked). It is not focusable, its response reports no click, and it gets no hover fill.
    let sense = if self.enabled {
      Sense::click()
    } else {
      Sense::CLICK
    };
    let (rect, mut response) = own_width(ui, |ui| ui.allocate_exact_size(button_size, sense));
    if !self.enabled {
      response.flags -= Flags::CLICKED | Flags::FAKE_PRIMARY_CLICKED | Flags::LONG_TOUCHED;
    }
    let (mut fill, mut color) = item_colors(ui, &colors, self.selected, self.enabled && response.hovered());
    if !self.enabled {
      // The fill too, so a selected and disabled button is also greyed out.
      fill = fill.gamma_multiply(ui.visuals().disabled_alpha());
      color = color.gamma_multiply(ui.visuals().disabled_alpha());
    }
    ui.painter().rect_filled(rect, theme.radius_small, fill);
    icons::paint(ui.painter(), rect.center(), self.icon, size, color);

    match self.tooltip {
      Some(tooltip) => response.on_hover_text(tooltip),
      None => response,
    }
  }
}


/// Button that stays pressed: clicking flips `value`.
#[must_use = "add it with `ui.add(toggle)`"]
pub struct Toggle<'a> {
  value: &'a mut bool,
  text: String,
  icon: Option<&'static str>,
  size: Size,
  full_width: bool,
}


impl<'a> Toggle<'a> {
  pub fn new(value: &'a mut bool, text: impl Into<String>) -> Self {
    Toggle {
      value,
      text: text.into(),
      icon: None,
      size: Size::default(),
      full_width: false,
    }
  }


  pub fn icon(mut self, icon: &'static str) -> Self {
    self.icon = Some(icon);
    self
  }


  /// Height and text size, on the same scale as [`Button`]; [`Size::Medium`] by default.
  pub fn size(mut self, size: Size) -> Self {
    self.size = size;
    self
  }


  /// Takes the whole available width.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }
}


impl Widget for Toggle<'_> {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let font = FontId::proportional(self.size.text_size());
    let color = if *self.value {
      colors.on_accent
    } else {
      colors.text_strong
    };
    let (_, content_width) = icons::label_layout(ui.painter(), self.icon.map(|icon| (icon, font.size)), &self.text, &font, color);
    let width = if fills_width(ui, self.full_width) {
      ui.available_width()
    } else {
      content_width + (2.0 * BUTTON_PADDING)
    };
    let size = Vec2::new(width, self.size.height());
    let mut response = ui.add(egui::Button::selectable(*self.value, "").min_size(size));
    icons::paint_label(ui.painter(), response.rect, Align::Center, self.icon.map(|icon| (icon, font.size)), &self.text, &font, color);

    if response.clicked() {
      *self.value = !*self.value;
      response.mark_changed();
    }

    response
  }
}


/// On / off switch with a sliding knob and an optional label on its right.
#[must_use = "add it with `ui.add(switch)`"]
pub struct Switch<'a> {
  value: &'a mut bool,
  label: Option<egui::WidgetText>,
}


impl<'a> Switch<'a> {
  pub fn new(value: &'a mut bool) -> Self {
    Switch {
      value,
      label: None,
    }
  }


  /// Text on the right; plain text or `RichText` (e.g. coloured, to double as a legend).
  pub fn label(mut self, label: impl Into<egui::WidgetText>) -> Self {
    self.label = Some(label.into());
    self
  }
}


impl Widget for Switch<'_> {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);

    ui.horizontal(|ui| {
      let (rect, mut response) = ui.allocate_exact_size(SWITCH_TRACK, Sense::click());
      if response.clicked() {
        *self.value = !*self.value;
        response.mark_changed();
      }

      // 0 = off, 1 = on, animated between the two.
      let position = ui.ctx().animate_bool_responsive(response.id, *self.value);
      let track = if *self.value {
        colors.accent
      } else {
        colors.border
      };
      let radius = rect.height() / 2.0;
      let knob_x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), position);
      let knob_color = if *self.value {
        colors.on_accent
      } else {
        colors.background
      };

      let painter = ui.painter();
      painter.rect_filled(rect, radius, track);
      painter.circle_filled(egui::pos2(knob_x, rect.center().y), radius - SWITCH_KNOB_INSET, knob_color);

      if let Some(label) = self.label {
        let label_response = ui.add(egui::Label::new(label).sense(Sense::click()));
        if label_response.clicked() {
          *self.value = !*self.value;
          response.mark_changed();
        }
      }

      response
    })
    .inner
  }
}
