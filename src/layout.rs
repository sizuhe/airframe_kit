//! Layout: [`Card`] (titled panel; input and output presets), [`SplitView`] (fixed column + rest, collapsible), [`GridLayout`] (responsive columns), [`Form`] (aligned label / value rows), [`fill_width`] (a column whose components take the whole width) and headings.
//!
//! ```ignore
//! let (mut left, mut right) = SplitView::new("main").show_left(inputs_open).split(ui);
//! Card::input("Design parameters").show(&mut left, |ui| { ... });
//! Card::output("Results").stale(changed).show(&mut right, |ui| { ... });
//! ```



use eframe::egui;
use egui::{InnerResponse, Pos2, Rect, Response, RichText, Stroke, Ui, Vec2, Widget, WidgetText};

use crate::icons::{CHECK_CIRCLE, WARNING};
use crate::theme::{Theme, Tone, palette, tint};
use crate::utils::constants::{
  BORDER_WIDTH, CARD_HEADER_SPACE, CARD_ICON_GAP, CARD_ICON_SCALE, FORM_LABEL_WIDTH, FORM_SPACING, GRID_COLUMNS, GRID_GAP, GRID_MIN_COLUMN_WIDTH, LAYOUT_GROUP_SPACE_ABOVE,
  LAYOUT_GROUP_SPACE_BELOW, LAYOUT_SECTION_SPACE_ABOVE, LAYOUT_SECTION_SPACE_BELOW, OUTLINE_WIDTH_STRONG, SPLIT_GAP, SPLIT_LEFT_WIDTH,
};





// ==================== FUNCTIONS ====================
/// Section heading inside a card or page, with space above it.
pub fn section_heading(ui: &mut Ui, text: &str) {
  let theme = Theme::get(ui.ctx());
  ui.add_space(LAYOUT_SECTION_SPACE_ABOVE);
  ui.label(RichText::new(text).size(theme.heading_size).strong().color(palette(ui).text_strong));
  ui.add_space(LAYOUT_SECTION_SPACE_BELOW);
}


/// Small-capitals title of a group of controls, with some space above it.
pub fn group_heading(ui: &mut Ui, text: &str) {
  let theme = Theme::get(ui.ctx());
  ui.add_space(LAYOUT_GROUP_SPACE_ABOVE);
  ui.label(RichText::new(text.to_uppercase()).size(theme.group_size).strong().color(palette(ui).text_strong));
  ui.add_space(LAYOUT_GROUP_SPACE_BELOW);
}


/// Puts what `add_contents` adds on the right side of the current row (right to left).
pub fn right_aligned<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
  ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add_contents)
}


/// Column in which components go from one margin to the other: buttons, toggles, segmented controls, selects, comboboxes, number inputs, sliders and text menus. It includes those inside accordions, but not those in a row (`ui.horizontal`) or a [`Form`], which keep their size. For a single component use its own `.full_width()`.
///
/// ```ignore
/// fill_width(ui, |ui| {
///   ui.add(Button::primary("Calculate"));
///   ui.add(Select::of("shape", &mut shape));
/// });
/// ```
pub fn fill_width<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
  ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), add_contents)
}


/// Whether a component takes the whole available width: because of its own `full_width`, or because it is in a column like the one of [`fill_width`].
pub(crate) fn fills_width(ui: &Ui, full_width: bool) -> bool {
  full_width || ui.layout().horizontal_justify()
}


/// Adds something that keeps its own size also in a column like the one of [`fill_width`], where egui would let it be clicked along the whole width.
pub(crate) fn own_width<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
  if ui.layout().horizontal_justify() {
    ui.horizontal(add_contents).inner
  } else {
    add_contents(ui)
  }
}


/// Widths of parts next to each other that fill `available`, from the width each one needs \[px\]: all the same if the widest fits in that, otherwise what each one needs plus the same share of the rest. Never less than what they need.
pub(crate) fn share_width(needed: &[f32], available: f32) -> Vec<f32> {
  let count = needed.len() as f32;
  let widest = needed.iter().copied().fold(0.0, f32::max);
  if (widest * count) <= available {
    return vec![available / count; needed.len()];
  }
  let rest = (available - needed.iter().sum::<f32>()).max(0.0);
  needed.iter().map(|width| width + (rest / count)).collect()
}



// ==================== STRUCTS ====================
/// Panel with a rounded frame and an optional header (icon, title, note under it).
///
/// [`Card::input`] and [`Card::output`] are the two presets of the design: what the user types (note "Your input") and what is calculated (note "Calculated", or a warning when [`Card::stale`]).
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct Card {
  title: Option<String>,
  icon: Option<&'static str>,
  note: Option<RichText>,
  tone: Tone,
  stale: bool,
  fill_height: bool,
  scroll: bool,
}


impl Card {
  /// Plain neutral card without header.
  pub fn new() -> Self {
    Card {
      title: None,
      icon: None,
      note: None,
      tone: Tone::Neutral,
      stale: false,
      fill_height: false,
      scroll: false,
    }
  }


  /// Card for user inputs: neutral like the others, with a "Your input" note. Fills the column height and scrolls. Add an icon with [`Card::icon`], or a tint with [`Card::tone`].
  pub fn input(title: impl Into<String>) -> Self {
    Card {
      title: Some(title.into()),
      icon: None,
      note: Some(RichText::new("Your input")),
      tone: Tone::Neutral,
      stale: false,
      fill_height: true,
      scroll: true,
    }
  }


  /// Card for calculated results: neutral, with a "Calculated" note (see [`Card::stale`]). Fills the column height. Add an icon with [`Card::icon`].
  pub fn output(title: impl Into<String>) -> Self {
    Card {
      title: Some(title.into()),
      icon: None,
      note: Some(RichText::new(format!("{CHECK_CIRCLE} Calculated from the inputs"))),
      tone: Tone::Neutral,
      stale: false,
      fill_height: true,
      scroll: false,
    }
  }


  pub fn title(mut self, title: impl Into<String>) -> Self {
    self.title = Some(title.into());
    self
  }


  pub fn icon(mut self, icon: &'static str) -> Self {
    self.icon = Some(icon);
    self
  }


  /// Small text under the title.
  pub fn note(mut self, note: impl Into<RichText>) -> Self {
    self.note = Some(note.into());
    self
  }


  /// Neutral (surface colour) or tinted and outlined in the tone's colour.
  pub fn tone(mut self, tone: Tone) -> Self {
    self.tone = tone;
    self
  }


  /// Marks the content as out of date: the note becomes a warning to recalculate.
  pub fn stale(mut self, stale: bool) -> Self {
    self.stale = stale;
    self
  }


  /// Takes the whole height of its column.
  pub fn fill_height(mut self, fill: bool) -> Self {
    self.fill_height = fill;
    self
  }


  /// Scrolls its content vertically when it does not fit.
  pub fn scroll(mut self, scroll: bool) -> Self {
    self.scroll = scroll;
    self
  }


  pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let (fill, stroke) = match self.tone {
      Tone::Neutral => (colors.surface, Stroke::new(BORDER_WIDTH, colors.border)),
      tone => (tint(colors.tone(tone), theme.accent_tint), Stroke::new(OUTLINE_WIDTH_STRONG, colors.tone(tone))),
    };

    egui::Frame::new()
      .fill(fill)
      .stroke(stroke)
      .corner_radius(theme.radius)
      .inner_margin(theme.card_margin)
      .show(ui, |ui| {
        if self.fill_height {
          ui.set_min_size(ui.available_size());
        } else {
          ui.set_min_width(ui.available_width());
        }

        if let Some(title) = &self.title {
          ui.horizontal(|ui| {
            // Reserve the icon column, lay out the text, then paint the icon centred on the text block.
            let icon_size = theme.icon_size * CARD_ICON_SCALE;
            let icon_column = self.icon.map(|_| ui.allocate_exact_size(Vec2::new(icon_size + CARD_ICON_GAP, 1.0), egui::Sense::hover()).0);
            let block = ui.vertical(|ui| {
              ui.label(RichText::new(title).size(theme.title_size).strong());
              if self.stale {
                ui.label(RichText::new(format!("{WARNING} Inputs changed: press Calculate to update")).color(colors.warning));
              } else if let Some(note) = self.note {
                ui.label(note.color(colors.text_weak));
              }
            });
            if let (Some(icon), Some(column)) = (self.icon, icon_column) {
              let center = Pos2::new(column.center().x, block.response.rect.center().y);
              crate::icons::paint(ui.painter(), center, icon, icon_size, colors.text);
            }
          });
          ui.separator();
          ui.add_space(CARD_HEADER_SPACE);
        }

        if self.scroll {
          egui::ScrollArea::vertical().show(ui, add_contents).inner
        } else {
          add_contents(ui)
        }
      })
  }
}


impl Default for Card {
  fn default() -> Self {
    Self::new()
  }
}


/// Two columns: a fixed-width one on the left and the rest of the space on the right. The left column can be hidden.
#[must_use = "call `.split(ui)`"]
pub struct SplitView {
  id: egui::IdSalt,
  left_width: f32,
  gap: f32,
  show_left: bool,
}


impl SplitView {
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    SplitView {
      id: egui::IdSalt::new(id_salt),
      left_width: SPLIT_LEFT_WIDTH,
      gap: SPLIT_GAP,
      show_left: true,
    }
  }


  /// Width of the left column \[px\].
  pub fn left_width(mut self, width: f32) -> Self {
    self.left_width = width;
    self
  }


  /// Space between the columns \[px\].
  pub fn gap(mut self, gap: f32) -> Self {
    self.gap = gap;
    self
  }


  /// With `false` the left column is empty and the right one takes the whole width.
  pub fn show_left(mut self, show: bool) -> Self {
    self.show_left = show;
    self
  }


  /// Returns the left and right column. Draw into each one after the other.
  pub fn split(self, ui: &mut Ui) -> (Ui, Ui) {
    let rect = ui.available_rect_before_wrap();
    let (width, gap) = if self.show_left {
      (self.left_width, self.gap)
    } else {
      (0.0, 0.0)
    };
    let left_rect = Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
    let right_rect = Rect::from_min_max(Pos2::new(left_rect.right() + gap, rect.top()), rect.max);

    // Each column needs its own id salt, or the widgets inside them clash.
    let left = ui.new_child(egui::UiBuilder::new().id_salt((self.id, "left")).max_rect(left_rect));
    let right = ui.new_child(egui::UiBuilder::new().id_salt((self.id, "right")).max_rect(right_rect));

    (left, right)
  }
}


/// Responsive grid of cells: as many columns as fit (at least `min_column_width` each, at most `columns`), filled row by row.
///
/// By default every row is as tall as its tallest cell, so cells line up in rows. With [`GridLayout::masonry`] each cell starts right under the one above it in its column instead (a free grid), leaving no gaps under short cells.
#[must_use = "call `.show(ui, |grid| ...)`"]
pub struct GridLayout {
  id: egui::IdSalt,
  columns: usize,
  min_column_width: f32,
  gap: f32,
  masonry: bool,
}


impl GridLayout {
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    GridLayout {
      id: egui::IdSalt::new(id_salt),
      columns: GRID_COLUMNS,
      min_column_width: GRID_MIN_COLUMN_WIDTH,
      gap: GRID_GAP,
      masonry: false,
    }
  }


  /// Most columns on a wide screen.
  pub fn columns(mut self, columns: usize) -> Self {
    self.columns = columns.max(1);
    self
  }


  /// Narrowest a column may get before the grid uses fewer columns \[px\].
  pub fn min_column_width(mut self, width: f32) -> Self {
    self.min_column_width = width;
    self
  }


  pub fn gap(mut self, gap: f32) -> Self {
    self.gap = gap;
    self
  }


  /// Free grid: each cell starts `gap` under the cell above it in its column, not under the tallest cell of the row above. Cells still go into the columns in order (left to right, then the next row). Off by default.
  pub fn masonry(mut self, masonry: bool) -> Self {
    self.masonry = masonry;
    self
  }


  /// Lays out the cells added with [`GridCells::cell`].
  pub fn show(self, ui: &mut Ui, add_cells: impl FnOnce(&mut GridCells)) {
    let width = ui.available_width();
    let fitting = ((width + self.gap) / (self.min_column_width + self.gap)).floor() as usize;
    let columns = fitting.clamp(1, self.columns);
    let column_width = (width - (self.gap * (columns - 1) as f32)) / columns as f32;

    let mut cells = GridCells {
      ui,
      id: self.id,
      origin: Pos2::ZERO,
      columns,
      column_width,
      gap: self.gap,
      index: 0,
      row_top: 0.0,
      row_height: 0.0,
      masonry: self.masonry,
      column_tops: Vec::new(),
    };
    cells.origin = cells.ui.cursor().min;
    cells.row_top = cells.origin.y;
    cells.column_tops = vec![cells.origin.y; columns];
    add_cells(&mut cells);

    // Reserve the space the cells took in the parent.
    let bottom = if cells.masonry {
      // Each column's top is one gap below its last cell.
      let lowest = cells.column_tops.iter().copied().fold(cells.origin.y, f32::max);
      if cells.index > 0 {
        lowest - cells.gap
      } else {
        lowest
      }
    } else {
      cells.row_top + cells.row_height
    };
    let used = Rect::from_min_max(cells.origin, Pos2::new(cells.origin.x + width, bottom));
    cells.ui.allocate_rect(used, egui::Sense::hover());
  }
}


/// Cells of a [`GridLayout`] being filled.
pub struct GridCells<'a> {
  ui: &'a mut Ui,
  id: egui::IdSalt,
  origin: Pos2,
  columns: usize,
  column_width: f32,
  gap: f32,
  index: usize,
  row_top: f32,
  row_height: f32,
  masonry: bool,
  /// Where the next cell of each column starts (used by masonry grids).
  column_tops: Vec<f32>,
}


impl GridCells<'_> {
  /// Adds the next cell. A row is as tall as its tallest cell; in a masonry grid the cell starts under the one above it instead.
  pub fn cell<R>(&mut self, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let column = self.index % self.columns;
    if column == 0 && self.index > 0 {
      self.row_top += self.row_height + self.gap;
      self.row_height = 0.0;
    }
    let top = if self.masonry {
      self.column_tops[column]
    } else {
      self.row_top
    };

    let left = self.origin.x + (column as f32 * (self.column_width + self.gap));
    let rect = Rect::from_min_size(Pos2::new(left, top), Vec2::new(self.column_width, f32::INFINITY));
    let mut child = self.ui.new_child(egui::UiBuilder::new().id_salt((self.id, self.index)).max_rect(rect));
    let result = add_contents(&mut child);

    let height = child.min_rect().height();
    self.row_height = self.row_height.max(height);
    self.column_tops[column] = top + height + self.gap;
    self.index += 1;
    result
  }
}


/// Group of label / value rows whose value column lines up, under an optional title.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct Form {
  title: Option<String>,
  id: egui::IdSalt,
  label_width: f32,
}


impl Form {
  /// `id_salt` must be unique among the forms of the same parent.
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    Form {
      title: None,
      id: egui::IdSalt::new(id_salt),
      label_width: FORM_LABEL_WIDTH,
    }
  }


  /// Small-capitals title above the rows.
  pub fn title(mut self, title: impl Into<String>) -> Self {
    self.title = Some(title.into());
    self
  }


  /// Smallest width of the label and value columns \[px\]. Both columns plus spacing must fit the parent width.
  pub fn label_width(mut self, width: f32) -> Self {
    self.label_width = width;
    self
  }


  /// Adds the rows: each is a label, a value widget and `ui.end_row()`.
  pub fn show<R>(self, ui: &mut Ui, add_rows: impl FnOnce(&mut Ui) -> R) -> R {
    if let Some(title) = &self.title {
      group_heading(ui, title);
    }

    egui::Grid::new(self.id).num_columns(2).min_col_width(self.label_width).spacing(FORM_SPACING).show(ui, add_rows).inner
  }


  /// Like [`Form::show`], but each [`FormRows::row`] is a whole row, so there is no `ui.end_row()` to forget.
  pub fn rows<R>(self, ui: &mut Ui, add_rows: impl FnOnce(&mut FormRows) -> R) -> R {
    self.show(ui, |ui| add_rows(&mut FormRows { ui }))
  }
}


/// Rows of a [`Form`] being filled.
pub struct FormRows<'a> {
  ui: &'a mut Ui,
}


impl FormRows<'_> {
  /// Adds a row: `label`, then `widget`, whose response it returns.
  pub fn row(&mut self, label: impl Into<WidgetText>, widget: impl Widget) -> Response {
    self.ui.label(label);
    let response = self.ui.add(widget);
    self.ui.end_row();
    response
  }


  /// Adds a row whose value is whatever `add_value` adds, e.g. several widgets side by side.
  pub fn row_with<R>(&mut self, label: impl Into<WidgetText>, add_value: impl FnOnce(&mut Ui) -> R) -> R {
    self.ui.label(label);
    let result = self.ui.horizontal(add_value).inner;
    self.ui.end_row();
    result
  }
}
