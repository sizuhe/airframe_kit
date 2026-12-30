//! Overlays shared by [`Chart2D`](crate::Chart2D) and [`Scene3D`](crate::scene::Scene3D): the hover box near the pointer, and the buttons in the bottom-right corner, shown while the pointer is over the view: ⓘ lists the view's controls, PDF saves the view as it is on screen at that moment.



use std::sync::Arc;

use eframe::egui;
use egui::mutex::Mutex;
use egui::{ColorImage, Id, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind, TextStyle, Ui, Vec2};

use crate::buttons::IconButton;
use crate::files::{FileDialogs, FileRequest, pdf_from_image};
use crate::icons::{FILE_PDF, INFO};
use crate::theme::{Theme, palette};
use crate::utils::constants::{
  BORDER_WIDTH, OVERLAY_BOLD_OFFSET, OVERLAY_BOX_PADDING, OVERLAY_CORNER_BUTTON, OVERLAY_CORNER_GAP, OVERLAY_CORNER_MARGIN, OVERLAY_EXPORT_NOTE_DURATION, OVERLAY_HELP_EXPORT,
  OVERLAY_HOVER_OFFSET, OVERLAY_PDF_POINTS_PER_POINT, VALUE_DIGITS_AFTER_FIRST, VALUE_MAX_DECIMALS,
};





// ==================== FUNCTIONS ====================
/// `value` with about four significant digits, for labels.
pub(crate) fn format_value(value: f64) -> String {
  if value == 0.0 || !value.is_finite() {
    return format!("{value}");
  }
  let decimals = (VALUE_DIGITS_AFTER_FIRST - value.abs().log10().floor()).clamp(0.0, VALUE_MAX_DECIMALS) as usize;
  format!("{value:.decimals$}")
}


/// Card-like box at `rect`, drawn with `painter`, with a title in bold (egui's font has no bold weight, so it is drawn twice, half a pixel apart) and lines under it.
pub(crate) fn paint_box(ui: &Ui, painter: &Painter, rect: Rect, title: Option<&str>, lines: &[(String, String)]) {
  let colors = palette(ui);
  let font = TextStyle::Body.resolve(ui.style());
  painter.rect(rect, Theme::get(ui.ctx()).radius_small, colors.surface, Stroke::new(BORDER_WIDTH, colors.border), StrokeKind::Inside);

  let mut top = rect.top() + OVERLAY_BOX_PADDING;
  if let Some(title) = title {
    let galley = painter.layout_no_wrap(title.to_owned(), font.clone(), colors.text_strong);
    let position = Pos2::new(rect.left() + OVERLAY_BOX_PADDING, top);
    top += galley.size().y;
    painter.galley(position, galley.clone(), colors.text_strong);
    painter.galley(position + Vec2::new(OVERLAY_BOLD_OFFSET, 0.0), galley, colors.text_strong);
  }
  let key_width = lines.iter().map(|(key, _)| painter.layout_no_wrap(key.clone(), font.clone(), colors.text).size().x).fold(0.0, f32::max);
  for (key, value) in lines {
    let key = painter.layout_no_wrap(key.clone(), font.clone(), colors.text_weak);
    let value = painter.layout_no_wrap(value.clone(), font.clone(), colors.text_strong);
    let height = key.size().y;
    painter.galley(Pos2::new(rect.left() + OVERLAY_BOX_PADDING, top), key, colors.text_weak);
    painter.galley(Pos2::new(rect.left() + OVERLAY_BOX_PADDING + key_width + OVERLAY_BOX_PADDING, top), value, colors.text_strong);
    top += height;
  }
}


/// Size of a [`paint_box`] for these contents \[px\].
pub(crate) fn box_size(ui: &Ui, title: Option<&str>, lines: &[(String, String)]) -> Vec2 {
  let painter = ui.painter();
  let font = TextStyle::Body.resolve(ui.style());
  let measure = |text: &str| painter.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE).size();
  let key_width = lines.iter().map(|(key, _)| measure(key).x).fold(0.0, f32::max);
  let value_width = lines.iter().map(|(_, value)| measure(value).x).fold(0.0, f32::max);
  let title_size = title.map_or(Vec2::ZERO, measure);
  let line_height = measure("H").y;

  let width = title_size.x.max(key_width + OVERLAY_BOX_PADDING + value_width) + OVERLAY_BOLD_OFFSET;
  let height = title_size.y + (lines.len() as f32 * line_height);
  Vec2::new(width, height) + Vec2::splat(2.0 * OVERLAY_BOX_PADDING)
}


/// Hover box below right of `pointer`, flipped to the other side near the edges of `area` and clipped to it.
pub(crate) fn hover_box(ui: &Ui, area: Rect, pointer: Pos2, title: Option<&str>, lines: &[(String, String)]) {
  let size = box_size(ui, title, lines);
  let mut rect = Rect::from_min_size(pointer + Vec2::splat(OVERLAY_HOVER_OFFSET), size);
  if rect.right() > area.right() {
    rect = rect.translate(Vec2::new(-(size.x + (2.0 * OVERLAY_HOVER_OFFSET)), 0.0));
  }
  if rect.bottom() > area.bottom() {
    rect = rect.translate(Vec2::new(0.0, -(size.y + (2.0 * OVERLAY_HOVER_OFFSET))));
  }
  paint_box(ui, &ui.painter_at(area), rect, title, lines);
}


/// Buttons in the bottom-right corner of a view at `area`, from the corner: ⓘ when there is `help` (the controls it lists), then PDF when there is an `export` (it saves the `capture` rectangle as it is on screen). Shown only while `visible`; the note after an export always. "Ctrl" and "Alt" in the help read "Cmd" and "Option" on macOS.
pub(crate) fn corner_buttons(ui: &mut Ui, id: Id, area: Rect, visible: bool, help: Option<&[(&str, &str)]>, export: Option<&mut PdfExport>, capture: Rect) {
  let mut slot = Rect::from_min_size(area.right_bottom() - OVERLAY_CORNER_BUTTON - Vec2::splat(OVERLAY_CORNER_MARGIN), OVERLAY_CORNER_BUTTON);
  let note_bottom = slot.top() - OVERLAY_CORNER_MARGIN;

  if let Some(help) = help
    && visible
  {
    let open_id = id.with("airframe_help");
    let mut open = ui.data(|data| data.get_temp::<bool>(open_id)).unwrap_or(false);
    if ui.put(slot, IconButton::new(INFO).selected(open).tooltip("Controls")).clicked() {
      open = !open;
      ui.data_mut(|data| data.insert_temp(open_id, open));
    }
    if open {
      let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
      let key = |key: &str| {
        if mac {
          key.replace("Ctrl", "Cmd").replace("Alt", "Option")
        } else {
          key.to_owned()
        }
      };
      let pdf = export.is_some().then_some(OVERLAY_HELP_EXPORT);
      let lines: Vec<(String, String)> = help.iter().copied().chain(pdf).map(|(name, action)| (key(name), action.to_owned())).collect();
      // Above the button, over whatever is there (the list can be taller than the view), kept on screen.
      let size = box_size(ui, Some("Controls"), &lines);
      let screen = ui.ctx().content_rect();
      let top = (slot.top() - size.y - OVERLAY_CORNER_MARGIN).max(screen.top() + OVERLAY_CORNER_MARGIN);
      let painter = ui.ctx().layer_painter(LayerId::new(Order::Foreground, open_id));
      paint_box(ui, &painter, Rect::from_min_size(Pos2::new(slot.right() - size.x, top), size), Some("Controls"), &lines);
    }
    slot = slot.translate(Vec2::new(-(OVERLAY_CORNER_BUTTON.x + OVERLAY_CORNER_GAP), 0.0));
  }

  let Some(export) = export else {
    return;
  };
  if visible {
    let busy = export.picture.is_some();
    if ui.put(slot, IconButton::new(FILE_PDF).selected(busy).tooltip("Save as it is now (PDF)")).clicked() && !busy {
      export.capturing = true;
      export.area = capture;
      let screenshot = export.screenshot.clone();
      let ctx = ui.ctx().clone();
      ui.ctx().request_screenshot(move |image| {
        *screenshot.lock() = Some(image);
        ctx.request_repaint();
      });
      ui.ctx().request_repaint();
    }
  }
  if let Some((note, since)) = &export.note {
    if (ui.input(|input| input.time) - since) < OVERLAY_EXPORT_NOTE_DURATION {
      let lines = [(String::new(), note.clone())];
      let size = box_size(ui, None, &lines);
      paint_box(ui, &ui.painter_at(area), Rect::from_min_size(Pos2::new(area.right() - OVERLAY_CORNER_MARGIN - size.x, note_bottom - size.y), size), None, &lines);
    } else {
      export.note = None;
    }
  }
}



// ==================== STRUCTS ====================
/// PDF export of one view, kept in egui's memory between frames: the screenshot taken after the click, the view's area at that moment, the save dialog and the note shown afterwards.
#[derive(Clone)]
pub(crate) struct PdfExport {
  /// Waiting for the screenshot: the view is drawn meanwhile without the corner buttons and anything that follows the pointer.
  pub(crate) capturing: bool,
  area: Rect,
  screenshot: Arc<Mutex<Option<Arc<ColorImage>>>>,
  /// The view's part of the screenshot, until the user picks where to save it.
  picture: Option<Arc<ColorImage>>,
  dialogs: Arc<Mutex<FileDialogs<()>>>,
  note: Option<(String, f64)>,
}


impl Default for PdfExport {
  fn default() -> Self {
    PdfExport {
      capturing: false,
      area: Rect::NOTHING,
      screenshot: Arc::default(),
      picture: None,
      dialogs: Arc::default(),
      note: None,
    }
  }
}


impl PdfExport {
  /// Export state of the view `id`, moved along: the screenshot cropped when it arrives and the save dialog opened (suggesting `file_name`), then the PDF written where the user chose.
  pub(crate) fn load(ui: &Ui, id: Id, file_name: &str) -> PdfExport {
    let mut export: PdfExport = ui.data(|data| data.get_temp(id.with("airframe_pdf"))).unwrap_or_default();
    let ctx = ui.ctx();

    let screenshot = export.screenshot.lock().take();
    if let Some(screenshot) = screenshot {
      export.capturing = false;
      export.picture = Some(Arc::new(screenshot.region(&export.area, Some(ctx.pixels_per_point()))));
      export.dialogs.lock().save_file(ctx, (), FileRequest::new().title("Export as PDF").filter("PDF", &["pdf"]).file_name(file_name));
    }

    let finished = export.dialogs.lock().poll();
    for (_, paths) in finished {
      let (Some(path), Some(picture)) = (paths.first(), export.picture.take()) else {
        continue;
      };
      // Linux dialogs keep the name as typed: add the extension when it is missing.
      let path = if path.extension().is_none() {
        path.with_extension("pdf")
      } else {
        path.clone()
      };
      let page = export.area.size() * OVERLAY_PDF_POINTS_PER_POINT;
      let note = match pdf_from_image(&picture, page).and_then(|pdf| std::fs::write(&path, pdf)) {
        Ok(()) => format!("Saved {}", path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())),
        Err(error) => format!("PDF not saved: {error}"),
      };
      export.note = Some((note, ctx.input(|input| input.time)));
      ctx.request_repaint_after(std::time::Duration::from_secs_f64(OVERLAY_EXPORT_NOTE_DURATION));
    }
    export
  }


  /// Keeps the state for the next frame.
  pub(crate) fn store(self, ui: &Ui, id: Id) {
    ui.data_mut(|data| data.insert_temp(id.with("airframe_pdf"), self));
  }
}
