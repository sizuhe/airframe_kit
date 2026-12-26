//! Inputs: [`TextInput`], [`NumberInput`] (with steppers and unit scaling), [`Slider`], [`Checkbox`], [`Select`] (fixed options) and [`Combobox`] (searchable options).
//!
//! ```ignore
//! // A value stored in metres, edited in millimetres:
//! ui.add(NumberInput::new(&mut side).scale(1e3).unit("mm").range(100.0..=5000.0));
//! ui.add(Select::new("mode", &mut mode, &[(Mode::A, "First"), (Mode::B, "Second")]));
//! ```



use std::borrow::Cow;
use std::ops::RangeInclusive;

use eframe::egui;
use egui::emath::Numeric;
use egui::{Align, Color32, Response, RichText, Sense, TextStyle, Ui, Vec2, Widget};

use crate::choice::{self, Choice};
use crate::icons::{self, CARET_DOWN, MAGNIFYING_GLASS, MINUS, PLUS};
use crate::layout::{fills_width, own_width};
use crate::theme::{Theme, palette};





// ==================== CONSTANTS ====================
/// Rows of drop-down lists and menus: height, space between the row edges and its text, and gap between rows \[px\].
pub(crate) const LIST_ROW_HEIGHT: f32 = 26.0;
pub(crate) const LIST_ROW_PADDING: f32 = 10.0;
pub(crate) const LIST_ROW_GAP: f32 = 2.0;

/// Height of the button that opens a [`Select`] or [`Combobox`] \[px\].
const PICKER_HEIGHT: f32 = 24.0;

/// Change in the width of a slider's value that is worth laying it out again \[px\].
const SLIDER_VALUE_TOLERANCE: f32 = 0.5;



// ==================== FUNCTIONS ====================
/// One row of a drop-down list: as wide as the list, text padded and centred vertically by its capitals, a fill on hover and the accent when selected.
pub(crate) fn list_row(ui: &mut Ui, text: &str, selected: bool) -> Response {
  let colors = palette(ui);
  let color = if selected {
    colors.on_accent
  } else {
    colors.text_strong
  };
  let font = TextStyle::Button.resolve(ui.style());
  let (_, text_width) = icons::label_layout(ui.painter(), None, text, &font, color);
  let width = ui.available_width().max(text_width + (2.0 * LIST_ROW_PADDING));
  let (rect, response) = ui.allocate_exact_size(Vec2::new(width, LIST_ROW_HEIGHT), Sense::click());

  let fill = if selected {
    colors.accent
  } else if response.hovered() {
    colors.control_hover
  } else {
    Color32::TRANSPARENT
  };
  ui.painter().rect_filled(rect, Theme::get(ui.ctx()).radius_small, fill);
  icons::paint_label(ui.painter(), rect.shrink2(Vec2::new(LIST_ROW_PADDING, 0.0)), Align::Min, None, text, &font, color);
  response
}


/// Button that opens a [`Select`] or [`Combobox`]: the current value on the left, a caret on the right, both centred vertically. At least `width` wide; without one, the whole width where it should fill it and `default_width` elsewhere.
fn picker_button(ui: &mut Ui, text: &str, width: Option<f32>, full_width: bool, default_width: f32) -> Response {
  let colors = palette(ui);
  let theme = Theme::get(ui.ctx());
  let font = TextStyle::Button.resolve(ui.style());
  let (_, text_width) = icons::label_layout(ui.painter(), None, text, &font, colors.text_strong);
  let caret_size = theme.icon_size * 0.85;
  let width = match width {
    Some(width) => width,
    None if fills_width(ui, full_width) => ui.available_width(),
    None => default_width,
  };
  let width = width.max(text_width + caret_size + (3.0 * LIST_ROW_PADDING));
  let (rect, response) = own_width(ui, |ui| ui.allocate_exact_size(Vec2::new(width, PICKER_HEIGHT), Sense::click()));

  let fill = if response.is_pointer_button_down_on() {
    colors.control_active
  } else if response.hovered() {
    colors.control_hover
  } else {
    colors.control
  };
  let painter = ui.painter();
  painter.rect_filled(rect, theme.radius_small, fill);
  let inner = rect.shrink2(Vec2::new(LIST_ROW_PADDING, 0.0));
  icons::paint_label(painter, inner, Align::Min, None, text, &font, colors.text_strong);
  icons::paint_label(painter, inner, Align::Max, Some((CARET_DOWN, caret_size)), "", &font, colors.text);
  response
}



// ==================== STRUCTS ====================
/// Single-line text field with an optional icon and placeholder.
#[must_use = "add it with `ui.add(input)`"]
pub struct TextInput<'a> {
  text: &'a mut String,
  placeholder: String,
  icon: Option<&'static str>,
  width: Option<f32>,
  password: bool,
}


impl<'a> TextInput<'a> {
  /// Height of the field \[px\].
  const HEIGHT: f32 = 28.0;
  /// Space between the edges and the icon or text \[px\].
  const PADDING: f32 = 8.0;


  pub fn new(text: &'a mut String) -> Self {
    TextInput {
      text,
      placeholder: String::new(),
      icon: None,
      width: None,
      password: false,
    }
  }


  /// Grey text shown while the field is empty.
  pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
    self.placeholder = placeholder.into();
    self
  }


  /// Icon inside the field, on the left (e.g. `icons::MAGNIFYING_GLASS`).
  pub fn icon(mut self, icon: &'static str) -> Self {
    self.icon = Some(icon);
    self
  }


  /// Field width \[px\]; the available width by default.
  pub fn width(mut self, width: f32) -> Self {
    self.width = Some(width);
    self
  }


  /// Hides the characters.
  pub fn password(mut self) -> Self {
    self.password = true;
    self
  }
}


impl Widget for TextInput<'_> {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let width = self.width.unwrap_or(ui.available_width());

    // Fixed-height box painted by hand; the icon and the text are centred vertically in it.
    let (rect, background) = ui.allocate_exact_size(Vec2::new(width, TextInput::HEIGHT), egui::Sense::click());
    ui.painter().rect_filled(rect, theme.radius_small, colors.background);
    let text_left = match self.icon {
      Some(icon) => {
        let center = egui::pos2(rect.left() + TextInput::PADDING + (theme.icon_size / 2.0), rect.center().y);
        crate::icons::paint(ui.painter(), center, icon, theme.icon_size * 0.9, colors.text_weak);
        rect.left() + (2.0 * TextInput::PADDING) + theme.icon_size
      }
      None => rect.left() + TextInput::PADDING,
    };
    // egui centres the text's line box; moved down so its capitals sit on the middle line, level with the icon.
    let shift = icons::cap_offset(ui.painter(), &TextStyle::Body.resolve(ui.style()));
    let text_rect = egui::Rect::from_min_max(egui::pos2(text_left, rect.top() + shift), egui::pos2(rect.right() - TextInput::PADDING, rect.bottom() + shift));

    let edit = egui::TextEdit::singleline(self.text)
      .hint_text(self.placeholder)
      .password(self.password)
      .frame(egui::Frame::NONE)
      .margin(egui::Margin::ZERO)
      .align(egui::Align2::LEFT_CENTER)
      .min_size(text_rect.size())
      .desired_width(text_rect.width());
    let response = ui.put(text_rect, edit);

    // The whole box behaves like the text field: text cursor on hover, focus on click.
    if background.hovered() {
      ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    if background.clicked() {
      response.request_focus();
    }

    let border = if response.has_focus() {
      egui::Stroke::new(1.5, colors.accent)
    } else {
      egui::Stroke::new(1.0, colors.border)
    };
    ui.painter().rect_stroke(rect, theme.radius_small, border, egui::StrokeKind::Inside);

    response
  }
}


/// Number field with − / + steppers, for any number type. The value can be stored in one unit and shown in another with [`NumberInput::scale`].
#[must_use = "add it with `ui.add(number_input)`"]
pub struct NumberInput<'a, Number = f64> {
  value: &'a mut Number,
  scale: f64,
  range: RangeInclusive<f64>,
  step: f64,
  decimals: Option<usize>,
  unit: String,
  steppers: bool,
  full_width: bool,
}


impl<'a, Number: Numeric> NumberInput<'a, Number> {
  pub fn new(value: &'a mut Number) -> Self {
    NumberInput {
      value,
      scale: 1.0,
      range: f64::NEG_INFINITY..=f64::INFINITY,
      step: 1.0,
      decimals: None,
      unit: String::new(),
      steppers: true,
      full_width: false,
    }
  }


  /// Shown value = stored value × `scale` (e.g. 1000 to show metres as millimetres).
  pub fn scale(mut self, scale: f64) -> Self {
    self.scale = scale;
    self
  }


  /// Allowed range, in the shown unit.
  pub fn range(mut self, range: RangeInclusive<f64>) -> Self {
    self.range = range;
    self
  }


  /// Change of one stepper click, in the shown unit. Dragging changes it by a tenth of this per pixel.
  pub fn step(mut self, step: f64) -> Self {
    self.step = step;
    self
  }


  pub fn decimals(mut self, decimals: usize) -> Self {
    self.decimals = Some(decimals);
    self
  }


  /// Unit shown after the number, e.g. `"mm"`.
  pub fn unit(mut self, unit: impl Into<String>) -> Self {
    self.unit = unit.into();
    self
  }


  /// Hides the − / + buttons.
  pub fn without_steppers(mut self) -> Self {
    self.steppers = false;
    self
  }


  /// Takes the whole available width; the steppers stay at its ends.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }
}


impl<Number: Numeric> Widget for NumberInput<'_, Number> {
  fn ui(self, ui: &mut Ui) -> Response {
    let NumberInput { value, scale, range, step, decimals, unit, steppers, full_width } = self;
    let (min, max) = (*range.start(), *range.end());
    let suffix = if unit.is_empty() {
      String::new()
    } else {
      format!(" {unit}")
    };

    let fill = fills_width(ui, full_width);

    ui.horizontal(|ui| {
      ui.spacing_mut().item_spacing.x = 2.0;
      let stepper = |ui: &mut Ui, icon: &str| ui.add(egui::Button::new(RichText::new(icon).size(11.0)).min_size(Vec2::splat(20.0)));

      let mut change = 0.0;
      let mut response = None;
      if steppers {
        let minus = stepper(ui, MINUS);
        if minus.clicked() {
          change = -step;
        }
        response = Some(minus);
      }

      let mut drag = egui::DragValue::from_get_set(|new| {
          if let Some(new) = new {
            *value = Number::from_f64(new / scale);
          }
          value.to_f64() * scale
        })
        .range(range.clone())
        .speed(step / 10.0)
        .suffix(suffix);
      if let Some(decimals) = decimals {
        drag = drag.fixed_decimals(decimals);
      } else if Number::INTEGRAL && scale == 1.0 {
        drag = drag.max_decimals(0);
      }
      if fill {
        // The rest of the row, without the other stepper, which is as wide as the first one.
        let gap = ui.spacing().item_spacing.x;
        let stepper_width = response.as_ref().map_or(0.0, |stepper| stepper.rect.width() + gap);
        drag = drag.min_size(Vec2::new((ui.available_width() - stepper_width).max(0.0), ui.spacing().interact_size.y));
      }
      let drag_response = ui.add(drag);
      response = Some(match response {
        Some(previous) => previous | drag_response,
        None => drag_response,
      });

      if steppers {
        let plus = stepper(ui, PLUS);
        if plus.clicked() {
          change = step;
        }
        response = response.map(|previous| previous | plus);
      }

      let mut response = response.expect("the drag value is always added");
      if change != 0.0 {
        *value = Number::from_f64(((value.to_f64() * scale) + change).clamp(min, max) / scale);
        response.mark_changed();
      }

      response
    })
    .inner
  }
}


/// Slider with an optional label above it and a unit after the value, for any number type.
#[must_use = "add it with `ui.add(slider)`"]
pub struct Slider<'a, Number = f64> {
  value: &'a mut Number,
  range: RangeInclusive<Number>,
  label: Option<String>,
  unit: String,
  decimals: Option<usize>,
  full_width: bool,
}


impl<'a, Number: Numeric> Slider<'a, Number> {
  pub fn new(value: &'a mut Number, range: RangeInclusive<Number>) -> Self {
    Slider {
      value,
      range,
      label: None,
      unit: String::new(),
      decimals: None,
      full_width: false,
    }
  }


  pub fn label(mut self, label: impl Into<String>) -> Self {
    self.label = Some(label.into());
    self
  }


  pub fn unit(mut self, unit: impl Into<String>) -> Self {
    self.unit = unit.into();
    self
  }


  pub fn decimals(mut self, decimals: usize) -> Self {
    self.decimals = Some(decimals);
    self
  }


  /// Takes the whole available width, the value included.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }
}


impl<Number: Numeric> Widget for Slider<'_, Number> {
  fn ui(self, ui: &mut Ui) -> Response {
    let fill = fills_width(ui, self.full_width);

    ui.vertical(|ui| {
      if let Some(label) = self.label {
        ui.label(label);
      }
      let mut slider = egui::Slider::new(self.value, self.range);
      if !self.unit.is_empty() {
        slider = slider.suffix(format!(" {}", self.unit));
      }
      if let Some(decimals) = self.decimals {
        slider = slider.fixed_decimals(decimals);
      }
      if !fill {
        return ui.add(slider);
      }

      // egui sets the width of the track, not of the whole slider. The value next to it takes what it needs, which is known once it was drawn: from the last frame, or by laying out this one again.
      let id = ui.next_auto_id().with("value_width");
      let last_width = ui.data(|data| data.get_temp(id)).unwrap_or(ui.spacing().interact_size.x);
      let track_width = (ui.available_width() - last_width).max(ui.spacing().slider_width);
      ui.spacing_mut().slider_width = track_width;
      let response = ui.add(slider);
      let value_width = response.rect.width() - track_width;
      if (value_width - last_width).abs() > SLIDER_VALUE_TOLERANCE {
        ui.data_mut(|data| data.insert_temp(id, value_width));
        ui.ctx().request_discard("width of a slider's value");
      }
      response
    })
    .inner
  }
}


/// Checkbox with an optional description in weak text under the label.
#[must_use = "add it with `ui.add(checkbox)`"]
pub struct Checkbox<'a> {
  value: &'a mut bool,
  label: String,
  description: Option<String>,
}


impl<'a> Checkbox<'a> {
  pub fn new(value: &'a mut bool, label: impl Into<String>) -> Self {
    Checkbox {
      value,
      label: label.into(),
      description: None,
    }
  }


  pub fn description(mut self, description: impl Into<String>) -> Self {
    self.description = Some(description.into());
    self
  }
}


impl Widget for Checkbox<'_> {
  fn ui(self, ui: &mut Ui) -> Response {
    ui.vertical(|ui| {
      let response = ui.checkbox(self.value, self.label);
      if let Some(description) = self.description {
        // Indented to line up with the label text, past the box.
        ui.horizontal(|ui| {
          ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
          ui.weak(description);
        });
      }
      response
    })
    .inner
  }
}


/// Drop-down choice among fixed options. `T` is usually an enum.
#[must_use = "add it with `ui.add(select)`"]
pub struct Select<'a, T: PartialEq + Clone> {
  id_salt: egui::IdSalt,
  value: &'a mut T,
  options: Cow<'a, [(T, &'a str)]>,
  width: Option<f32>,
  full_width: bool,
}


impl<'a, T: PartialEq + Clone> Select<'a, T> {
  /// `id_salt` must be unique among the selects of the same parent.
  pub fn new(id_salt: impl egui::AsIdSalt, value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
    Select {
      id_salt: egui::IdSalt::new(id_salt),
      value,
      options: options.into(),
      width: None,
      full_width: false,
    }
  }


  /// Every value of a [`Choice`].
  pub fn of(id_salt: impl egui::AsIdSalt, value: &'a mut T) -> Self
  where
    T: Choice,
  {
    Select {
      id_salt: egui::IdSalt::new(id_salt),
      value,
      options: choice::options(),
      width: None,
      full_width: false,
    }
  }


  /// Width \[px\], also in a column of [`fill_width`](crate::layout::fill_width).
  pub fn width(mut self, width: f32) -> Self {
    self.width = Some(width);
    self.full_width = false;
    self
  }


  /// Takes the whole available width.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self.width = None;
    self
  }
}


impl<T: PartialEq + Clone> Widget for Select<'_, T> {
  fn ui(self, ui: &mut Ui) -> Response {
    let selected = self.options.iter().find(|(option, _)| option == self.value).map_or("", |(_, label)| *label);
    let default_width = ui.spacing().combo_width;
    let mut response = ui.push_id(self.id_salt, |ui| picker_button(ui, selected, self.width, self.full_width, default_width)).inner;

    let mut changed = false;
    egui::Popup::menu(&response).width(response.rect.width()).show(|ui| {
      ui.spacing_mut().item_spacing.y = LIST_ROW_GAP;
      for (option, label) in self.options.iter() {
        if list_row(ui, label, option == self.value).clicked() {
          *self.value = option.clone();
          changed = true;
        }
      }
    });

    if changed {
      response.mark_changed();
    }
    response
  }
}


/// Searchable drop-down: typing in the popup filters the options. `selected` is an index into `options`.
#[must_use = "add it with `ui.add(combobox)`"]
pub struct Combobox<'a> {
  id_salt: egui::IdSalt,
  selected: &'a mut usize,
  options: &'a [String],
  width: Option<f32>,
  full_width: bool,
  placeholder: String,
}


impl<'a> Combobox<'a> {
  /// Most options listed at once; the rest scroll.
  const LIST_HEIGHT: f32 = 220.0;
  /// Width unless given \[px\].
  const WIDTH: f32 = 200.0;


  pub fn new(id_salt: impl egui::AsIdSalt, selected: &'a mut usize, options: &'a [String]) -> Self {
    Combobox {
      id_salt: egui::IdSalt::new(id_salt),
      selected,
      options,
      width: None,
      full_width: false,
      placeholder: "Search…".into(),
    }
  }


  /// Width \[px\], also in a column of [`fill_width`](crate::layout::fill_width).
  pub fn width(mut self, width: f32) -> Self {
    self.width = Some(width);
    self.full_width = false;
    self
  }


  /// Takes the whole available width.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self.width = None;
    self
  }


  pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
    self.placeholder = placeholder.into();
    self
  }
}


impl Widget for Combobox<'_> {
  fn ui(self, ui: &mut Ui) -> Response {
    let current = self.options.get(*self.selected).map_or("", String::as_str);
    let mut response = ui.push_id(self.id_salt, |ui| picker_button(ui, current, self.width, self.full_width, Self::WIDTH)).inner;

    // The filter text lives in egui's memory while the popup is open.
    let filter_id = response.id.with("filter");
    let mut changed = false;

    egui::Popup::menu(&response)
      .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
      .width(response.rect.width())
      .show(|ui| {
        let mut filter: String = ui.data(|data| data.get_temp(filter_id)).unwrap_or_default();
        let edit = ui.add(TextInput::new(&mut filter).icon(MAGNIFYING_GLASS).placeholder(self.placeholder.as_str()));
        edit.request_focus();
        ui.separator();

        let needle = filter.to_lowercase();
        egui::ScrollArea::vertical().max_height(Self::LIST_HEIGHT).show(ui, |ui| {
          ui.spacing_mut().item_spacing.y = LIST_ROW_GAP;
          for (index, option) in self.options.iter().enumerate() {
            if !option.to_lowercase().contains(&needle) {
              continue;
            }
            if list_row(ui, option, index == *self.selected).clicked() {
              *self.selected = index;
              changed = true;
              ui.close();
            }
          }
        });

        ui.data_mut(|data| data.insert_temp(filter_id, filter));
      });

    if changed {
      ui.data_mut(|data| data.remove::<String>(filter_id));
      response.mark_changed();
    }
    response
  }
}
