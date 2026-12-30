//! Data display: [`DataTable`] (label column + value columns, striped, monospace values) and [`Attachment`] (file chip with icon, size, open and remove).
//!
//! ```ignore
//! DataTable::new("specs")
//!   .header(["", "Interior (Z)", "Middle (X)"])
//!   .row("Resistance [Ω]", ["7.43", "7.96"])
//!   .show(ui);
//! ```



use eframe::egui;
use egui::{Response, RichText, Sense, Stroke, Ui, Vec2};

use crate::icons::{FILE, FILE_CODE, FILE_CSV, FILE_IMAGE, FILE_PDF, FILE_TEXT, FILE_ZIP, X};
use crate::theme::{Theme, palette};
use crate::utils::constants::{
  ATTACHMENT_ICON_GAP, ATTACHMENT_ICON_SCALE, ATTACHMENT_PADDING, ATTACHMENT_REMOVE_OFFSET, ATTACHMENT_REMOVE_SIZE, ATTACHMENT_REMOVE_WIDTH, ATTACHMENT_TEXT_SIZE, BORDER_WIDTH,
  BYTES_PER_BINARY_UNIT, DATA_TABLE_SPACING, FILE_SIZE_UNITS, TEXT_SIZE_SMALL,
};





// ==================== FUNCTIONS ====================
/// Icon for a file name, from its extension.
fn file_icon(name: &str) -> &'static str {
  let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_lowercase()).unwrap_or_default();

  match extension.as_str() {
    "pdf" => FILE_PDF,
    "csv" | "xlsx" | "xls" => FILE_CSV,
    "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => FILE_IMAGE,
    "rs" | "py" | "c" | "cpp" | "h" | "js" | "ts" | "json" | "toml" | "yaml" | "yml" => FILE_CODE,
    "zip" | "tar" | "gz" | "7z" => FILE_ZIP,
    "txt" | "md" | "log" => FILE_TEXT,
    _ => FILE,
  }
}


/// Size in bytes as text with a binary unit (B, KiB, MiB, GiB).
fn format_size(bytes: u64) -> String {
  let mut size = bytes as f64;
  let mut unit = 0;

  while size >= BYTES_PER_BINARY_UNIT && unit < FILE_SIZE_UNITS.len() - 1 {
    size /= BYTES_PER_BINARY_UNIT;
    unit += 1;
  }

  if unit == 0 {
    format!("{bytes} {}", FILE_SIZE_UNITS[0])
  } else {
    format!("{size:.1} {}", FILE_SIZE_UNITS[unit])
  }
}



// ==================== STRUCTS ====================
/// Table of rows with a label and one value per column. Values are monospace so digits line up.
#[must_use = "call `.show(ui)`"]
pub struct DataTable {
  id: egui::IdSalt,
  header: Vec<String>,
  rows: Vec<(String, Vec<String>)>,
  striped: bool,
}


impl DataTable {
  /// `id_salt` must be unique among the tables of the same parent.
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    DataTable {
      id: egui::IdSalt::new(id_salt),
      header: Vec::new(),
      rows: Vec::new(),
      striped: true,
    }
  }


  /// Header row: the first entry is above the labels (often empty).
  pub fn header<S: Into<String>>(mut self, header: impl IntoIterator<Item = S>) -> Self {
    self.header = header.into_iter().map(Into::into).collect();
    self
  }


  pub fn row<S: Into<String>>(mut self, label: impl Into<String>, values: impl IntoIterator<Item = S>) -> Self {
    self.rows.push((label.into(), values.into_iter().map(Into::into).collect()));
    self
  }


  pub fn striped(mut self, striped: bool) -> Self {
    self.striped = striped;
    self
  }


  pub fn show(self, ui: &mut Ui) -> Response {
    egui::Grid::new(self.id)
      .striped(self.striped)
      .spacing(DATA_TABLE_SPACING)
      .show(ui, |ui| {
        if !self.header.is_empty() {
          for title in &self.header {
            ui.strong(title);
          }
          ui.end_row();
        }

        for (label, values) in &self.rows {
          ui.label(label);
          for value in values {
            ui.label(RichText::new(value).monospace());
          }
          ui.end_row();
        }
      })
      .response
  }
}


/// What the user did with an [`Attachment`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AttachmentResponse {
  /// The chip was clicked (open the file).
  pub opened: bool,
  /// The remove button was clicked.
  pub removed: bool,
}


/// File chip: icon from the extension, name, optional size and remove button. Several chips wrap in `ui.with_layout(Layout::left_to_right(Align::Min).with_main_wrap(true), ...)`.
#[must_use = "call `.show(ui)`"]
pub struct Attachment {
  name: String,
  size: Option<u64>,
  removable: bool,
}


impl Attachment {
  pub fn new(name: impl Into<String>) -> Self {
    Attachment {
      name: name.into(),
      size: None,
      removable: false,
    }
  }


  /// File size \[bytes\], shown in KiB / MiB.
  pub fn size(mut self, bytes: u64) -> Self {
    self.size = Some(bytes);
    self
  }


  /// Adds a remove (×) button.
  pub fn removable(mut self) -> Self {
    self.removable = true;
    self
  }


  pub fn show(self, ui: &mut Ui) -> AttachmentResponse {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let painter = ui.painter();

    // Measure first and allocate the exact size, so attachments wrap in `horizontal_wrapped` like any widget.
    let icon = painter.layout_no_wrap(file_icon(&self.name).to_string(), egui::FontId::proportional(theme.icon_size * ATTACHMENT_ICON_SCALE), colors.accent);
    let name = painter.layout_no_wrap(self.name.clone(), egui::FontId::proportional(ATTACHMENT_TEXT_SIZE), colors.text_strong);
    let size = self.size.map(|bytes| painter.layout_no_wrap(format_size(bytes), egui::FontId::proportional(TEXT_SIZE_SMALL), colors.text_weak));
    let text_width = name.size().x.max(size.as_ref().map_or(0.0, |size| size.size().x));
    let text_height = name.size().y + size.as_ref().map_or(0.0, |size| size.size().y);
    let remove_width = if self.removable {
      ATTACHMENT_REMOVE_WIDTH
    } else {
      0.0
    };
    let padding = ATTACHMENT_PADDING;
    let chip_size = Vec2::new(padding.x + icon.size().x + ATTACHMENT_ICON_GAP + text_width + remove_width + padding.x, (2.0 * padding.y) + text_height.max(icon.size().y));

    let (rect, open) = ui.allocate_exact_size(chip_size, Sense::click());
    let painter = ui.painter();
    let fill = if open.hovered() {
      colors.background
    } else {
      colors.surface
    };
    painter.rect(rect, theme.radius_small, fill, Stroke::new(BORDER_WIDTH, colors.border), egui::StrokeKind::Inside);

    let icon_pos = egui::pos2(rect.left() + padding.x, rect.center().y - (icon.size().y / 2.0));
    let text_left = icon_pos.x + icon.size().x + ATTACHMENT_ICON_GAP;
    let name_top = rect.center().y - (text_height / 2.0);
    let name_height = name.size().y;
    painter.galley(icon_pos, icon, colors.accent);
    painter.galley(egui::pos2(text_left, name_top), name, colors.text_strong);
    if let Some(size) = size {
      painter.galley(egui::pos2(text_left, name_top + name_height), size, colors.text_weak);
    }

    let mut result = AttachmentResponse::default();
    if self.removable {
      let remove_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - padding.x - ATTACHMENT_REMOVE_OFFSET, rect.center().y), Vec2::splat(ATTACHMENT_REMOVE_SIZE));
      // Interact and paint instead of adding a button: adding would move the layout cursor and misalign the next chip.
      let remove = ui.interact(remove_rect, open.id.with("remove"), Sense::click()).on_hover_text("Remove");
      let color = if remove.hovered() {
        colors.error
      } else {
        colors.text_weak
      };
      ui.painter().text(remove_rect.center(), egui::Align2::CENTER_CENTER, X, egui::FontId::proportional(ATTACHMENT_TEXT_SIZE), color);
      result.removed = remove.clicked();
    }
    result.opened = open.clicked() && !result.removed;
    if open.hovered() {
      ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    result
  }
}
