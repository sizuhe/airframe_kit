//! Overlays shared by [`Chart2D`](crate::Chart2D) and [`Scene3D`](crate::scene::Scene3D): the hover box near the pointer, and the buttons in the bottom-right corner, shown while the pointer is over the view: ⓘ lists the view's controls, PDF saves the view as it is at that moment, always in Classic light colours. A chart is saved as vector shapes with real text; a 3D view as a picture.



use std::sync::Arc;

use eframe::egui;
use egui::mutex::Mutex;
use egui::epaint::ClippedShape;
use egui::{ColorImage, FontDefinitions, Id, LayerId, Order, Painter, Pos2, Rect, Stroke, StrokeKind, TextStyle, Ui, Vec2};

use crate::buttons::IconButton;
use crate::files::{FileDialogs, FileRequest, pdf_from_image};
use crate::icons::{FILE_PDF, INFO};
use crate::theme::{Theme, palette};
use crate::vector_pdf::pdf_from_shapes;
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


/// Buttons in the bottom-right corner of a view at `area`, from the corner: ⓘ when there is `help` (the controls it lists), then PDF when there is an `export` (it saves the `capture` rectangle as it is at that moment). Shown only while `visible`; the note after an export always. "Ctrl" and "Alt" in the help read "Cmd" and "Option" on macOS.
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
    let busy = export.content.is_some();
    if ui.put(slot, IconButton::new(FILE_PDF).selected(busy).tooltip("Save as it is now (PDF)")).clicked() && !busy {
      export.capturing = true;
      export.area = capture;
      // A vector export records the view's shapes in the next frame itself (`PdfExport::record`); a picture needs the screenshot of that frame.
      if !export.vector {
        let screenshot = export.screenshot.clone();
        let ctx = ui.ctx().clone();
        ui.ctx().request_screenshot(move |image| {
          *screenshot.lock() = Some(image);
          ctx.request_repaint();
        });
      }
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
/// What a PDF export holds until the user picks where to save it.
#[derive(Clone)]
enum ExportContent {
  /// The view's part of the screenshot.
  Picture(Arc<ColorImage>),
  /// The view's shapes as egui painted them, with the fonts their text needs.
  Shapes(Arc<(Vec<ClippedShape>, FontDefinitions)>),
}


/// PDF export of one view, kept in egui's memory between frames: the view's area at the click, the picture or the shapes taken in the next frame, the save dialog and the note shown afterwards.
#[derive(Clone)]
pub(crate) struct PdfExport {
  /// The view is being drawn for the PDF: in Classic light colours, without the corner buttons and anything that follows the pointer.
  pub(crate) capturing: bool,
  /// Shapes (`true`, charts) or a screenshot (`false`, 3D views).
  vector: bool,
  file_name: String,
  area: Rect,
  screenshot: Arc<Mutex<Option<Arc<ColorImage>>>>,
  content: Option<ExportContent>,
  dialogs: Arc<Mutex<FileDialogs<()>>>,
  note: Option<(String, f64)>,
}


impl Default for PdfExport {
  fn default() -> Self {
    PdfExport {
      capturing: false,
      vector: false,
      file_name: String::new(),
      area: Rect::NOTHING,
      screenshot: Arc::default(),
      content: None,
      dialogs: Arc::default(),
      note: None,
    }
  }
}


impl PdfExport {
  /// Export state of the view `id`, moved along: the screenshot cropped when it arrives and the save dialog opened (suggesting `file_name`), then the PDF written where the user chose. `vector`: the view gives its shapes with [`record`](Self::record) instead of a screenshot.
  pub(crate) fn load(ui: &Ui, id: Id, file_name: &str, vector: bool) -> PdfExport {
    let mut export: PdfExport = ui.data(|data| data.get_temp(id.with("airframe_pdf"))).unwrap_or_default();
    export.vector = vector;
    export.file_name = file_name.to_owned();
    let ctx = ui.ctx();

    let screenshot = export.screenshot.lock().take();
    if let Some(screenshot) = screenshot {
      export.capturing = false;
      export.content = Some(ExportContent::Picture(Arc::new(screenshot.region(&export.area, Some(ctx.pixels_per_point())))));
      export.open_dialog(ctx);
    }

    let finished = export.dialogs.lock().poll();
    for (_, paths) in finished {
      let (Some(path), Some(content)) = (paths.first(), export.content.take()) else {
        continue;
      };
      // Linux dialogs keep the name as typed: add the extension when it is missing.
      let path = if path.extension().is_none() {
        path.with_extension("pdf")
      } else {
        path.clone()
      };
      let pdf = match content {
        ExportContent::Picture(picture) => pdf_from_image(&picture, export.area.size() * OVERLAY_PDF_POINTS_PER_POINT),
        ExportContent::Shapes(shapes) => pdf_from_shapes(&shapes.0, export.area, OVERLAY_PDF_POINTS_PER_POINT, &shapes.1),
      };
      let note = match pdf.and_then(|pdf| std::fs::write(&path, pdf)) {
        Ok(()) => format!("Saved {}", path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())),
        Err(error) => format!("PDF not saved: {error}"),
      };
      export.note = Some((note, ctx.input(|input| input.time)));
      ctx.request_repaint_after(std::time::Duration::from_secs_f64(OVERLAY_EXPORT_NOTE_DURATION));
    }
    export
  }


  /// Takes the view's shapes, painted this frame on `ui`'s layer from shape index `start` on, and opens the save dialog. Call it at the end of a frame that was `capturing`.
  pub(crate) fn record(&mut self, ui: &Ui, start: usize) {
    let layer = ui.layer_id();
    let shapes: Vec<ClippedShape> = ui.ctx().graphics(|graphics| graphics.get(layer).map(|list| list.all_entries().skip(start).cloned().collect())).unwrap_or_default();
    let fonts = ui.ctx().fonts(|fonts| fonts.definitions().clone());
    self.capturing = false;
    self.content = Some(ExportContent::Shapes(Arc::new((shapes, fonts))));
    self.open_dialog(ui.ctx());
  }


  /// Index of the next shape painted on `ui`'s layer: where a recording starts.
  pub(crate) fn next_shape(ui: &Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx().graphics(|graphics| graphics.get(layer).map_or(0, |list| list.next_idx().0))
  }


  fn open_dialog(&self, ctx: &egui::Context) {
    self.dialogs.lock().save_file(ctx, (), FileRequest::new().title("Export as PDF").filter("PDF", &["pdf"]).file_name(&self.file_name));
  }


  /// Keeps the state for the next frame.
  pub(crate) fn store(self, ui: &Ui, id: Id) {
    ui.data_mut(|data| data.insert_temp(id.with("airframe_pdf"), self));
  }
}
