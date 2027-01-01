//! 2D charts: [`Chart2D`], a themed wrapper of [`egui_plot`] for lines, scatter points and bars, with zoom, pan, legend and axis labels.
//!
//! Series take their colours from the theme ([`Palette::series`](crate::Palette::series)) unless one is given. For anything this wrapper does not cover, use `egui_plot` directly: it is re-exported as [`plot`].
//!
//! Every chart has four small buttons, shown while the pointer is over it. At the bottom left, μ and σ draw each series' mean (dashed line) and ±1σ band; the legend lists them under their series, in its colour, as "μ = …" and "σ = …". At the bottom right, the PDF button saves the chart as it is on screen at that moment (a picture, through the system's save dialog, without the buttons), and ⓘ lists the mouse and keyboard controls. `.statistics(false)`, `.export(false)` and `.help(false)` remove them. Hovering shows the nearest point with the series name in bold.
//!
//! The legend is Airframe's own: each entry's symbol looks like what it names (a line, a point, a bar, a dashed mean line, a translucent band). Clicking an entry hides or shows it, Alt + click shows only it.
//!
//! `.cursor(x)` draws a vertical line at `x` (e.g. the current time of a playback) and `.span(label, start, end)` shades a range of x with its label at the top. Both use the accent colour, are drawn under the data and have no legend entry.
//!
//! For real-time data, keep the points in a [`Samples`] and pass it by reference (`.line("Signal", &samples)`). Line series sorted by x with many more points than the plot has pixel columns are drawn from the lowest and highest point of each column: the line looks the same, peaks included. With a [`Samples`] those are looked up instead of searched, so the cost does not grow with the series; a slice is read once per frame. Scatter series and lines that are not sorted by x are drawn on the GPU when they have many points.
//!
//! ```ignore
//! Chart2D::new("field")
//!   .title("Field along the axis").x_label("z [mm]").y_label("B [µT]")
//!   .line("Interior", points)
//!   .show(ui);
//! ```



use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;

use eframe::egui;
use egui::{Color32, Painter, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2};
use egui_plot::LineStyle;

pub use egui_plot as plot;

use crate::buttons::IconButton;
use crate::gpu_series::{GpuSeries, Mark};
use crate::overlay::{PdfExport, corner_buttons, format_value, hover_box};
use crate::samples::{Extremes, Samples, scan_extremes, scan_limits};
use crate::theme::{ExportTheme, Theme, palette, tint};
use crate::utils::constants::{
  BORDER_WIDTH, CHART_BAR_FILL_ALPHA, CHART_CURSOR_WIDTH, CHART_DASH_GAP, CHART_DASH_LENGTH, CHART_DECIMATION_FACTOR, CHART_HELP_LEGEND, CHART_HELP_MOVING, CHART_HELP_STATISTICS,
  CHART_HIDDEN_ALPHA, CHART_LEGEND_ALPHA, CHART_LEGEND_GAP, CHART_LEGEND_MARGIN, CHART_LEGEND_PADDING, CHART_LEGEND_SYMBOL, CHART_LEGEND_SYMBOL_HEIGHT, CHART_LINE_WIDTH,
  CHART_MEAN_SYMBOL, CHART_MEAN_WIDTH, CHART_POINT_RADIUS, CHART_SPAN_ALPHA, CHART_STD_BAND_ALPHA, CHART_STD_SYMBOL, OVERLAY_CORNER_BUTTON, OVERLAY_CORNER_GAP,
  OVERLAY_CORNER_MARGIN,
};





// ==================== FUNCTIONS ====================
/// First index from `start` whose x is `limit` or more. Searches in growing steps, because the answer is usually near `start`.
fn first_from(points: &[[f64; 2]], start: usize, limit: f64) -> usize {
  let mut step = 1;
  let mut low = start;
  while (low + step) < points.len() && points[low + step][0] < limit {
    low += step;
    step *= 2;
  }
  let high = (low + step + 1).min(points.len());
  low + points[low..high].partition_point(|point| point[0] < limit)
}


/// Points of a line sorted by x, reduced to the lowest and highest point of each of `columns` columns of `x_range`, in x order, plus the points just outside the range (so the line reaches the edges). Unchanged when there are few points in view. `extremes` finds the lowest and highest point of a range of indices. A column without finite values keeps its first point, so gaps stay gaps.
fn decimate(points: &[[f64; 2]], x_range: (f64, f64), columns: usize, extremes: impl Fn(Range<usize>) -> Extremes) -> Vec<[f64; 2]> {
  let start = points.partition_point(|point| point[0] < x_range.0).saturating_sub(1);
  let end = (points.partition_point(|point| point[0] <= x_range.1) + 1).min(points.len());
  if (end - start) <= (CHART_DECIMATION_FACTOR * columns) {
    return points[start..end].to_vec();
  }

  let column_width = (x_range.1 - x_range.0) / columns as f64;
  let column_end = |x: f64| x_range.0 + ((((x - x_range.0) / column_width).floor() + 1.0) * column_width);
  let mut reduced = Vec::with_capacity((2 * columns) + 4);

  let mut index = start;
  while index < end {
    // At least one point per column: rounding can put a column's end on its first point.
    let next = first_from(&points[..end], index, column_end(points[index][0])).max(index + 1);
    let column = extremes(index..next);
    if column.is_empty() {
      reduced.push(points[index]);
    } else {
      // In x order, so the line does not double back.
      let first = column.low_index.min(column.high_index);
      let last = column.low_index.max(column.high_index);
      reduced.push(points[first]);
      if first != last {
        reduced.push(points[last]);
      }
    }
    index = next;
  }
  reduced
}


/// Draws a legend symbol in `rect`, looking like its item on the chart.
fn paint_symbol(painter: &Painter, rect: Rect, symbol: Symbol, color: Color32) {
  let left = Pos2::new(rect.left(), rect.center().y);
  let right = Pos2::new(rect.right(), rect.center().y);
  match symbol {
    Symbol::Line => {
      painter.line_segment([left, right], Stroke::new(CHART_LINE_WIDTH, color));
    }
    Symbol::Points => {
      painter.circle_filled(rect.center(), CHART_POINT_RADIUS, color);
    }
    Symbol::Bars => {
      let bar = Rect::from_center_size(rect.center(), Vec2::splat(CHART_LEGEND_SYMBOL_HEIGHT));
      painter.rect(bar, 0.0, color.linear_multiply(CHART_BAR_FILL_ALPHA), Stroke::new(BORDER_WIDTH, color), StrokeKind::Inside);
    }
    Symbol::Dashed => {
      painter.extend(Shape::dashed_line(&[left, right], Stroke::new(CHART_MEAN_WIDTH, color), CHART_DASH_LENGTH, CHART_DASH_GAP));
    }
    Symbol::Band => {
      painter.rect_filled(Rect::from_center_size(rect.center(), Vec2::new(rect.width(), CHART_LEGEND_SYMBOL_HEIGHT)), 0.0, tint(color, CHART_STD_BAND_ALPHA));
    }
  }
}


/// Draws the legend in the top-right corner of `area`. Clicking an entry hides or shows it; Alt + click shows only it, or all of them again when it already was alone. Returns the key of the entry under the pointer and the legend's rectangle.
fn show_legend(ui: &Ui, id: egui::Id, area: Rect, entries: &[LegendEntry], hidden: &mut HashSet<String>) -> (Option<String>, Rect) {
  let colors = palette(ui);
  let painter = ui.painter_at(area);
  let font = TextStyle::Body.resolve(ui.style());
  let galleys: Vec<_> = entries.iter().map(|entry| painter.layout_no_wrap(entry.label.clone(), font.clone(), colors.text)).collect();
  let row_height = galleys.iter().map(|galley| galley.size().y).fold(0.0, f32::max);
  let text_width = galleys.iter().map(|galley| galley.size().x).fold(0.0, f32::max);
  let size = Vec2::new(CHART_LEGEND_SYMBOL + CHART_LEGEND_GAP + text_width, row_height * entries.len() as f32) + (2.0 * CHART_LEGEND_PADDING);
  let rect = Rect::from_min_size(Pos2::new(area.right() - CHART_LEGEND_MARGIN - size.x, area.top() + CHART_LEGEND_MARGIN), size);
  painter.rect(rect, Theme::get(ui.ctx()).radius_small, colors.surface.gamma_multiply(CHART_LEGEND_ALPHA), Stroke::new(BORDER_WIDTH, colors.border), StrokeKind::Inside);

  let mut hovered = None;
  let mut row = Rect::from_min_size(rect.min + CHART_LEGEND_PADDING, Vec2::new(size.x - (2.0 * CHART_LEGEND_PADDING.x), row_height));
  for (entry, galley) in entries.iter().zip(galleys) {
    let response = ui.interact(row, id.with(&entry.key), Sense::click());
    if response.clicked() {
      if ui.input(|input| input.modifiers.alt) {
        let alone = entries.iter().all(|other| (other.key == entry.key) || hidden.contains(&other.key));
        hidden.clear();
        if !alone {
          hidden.extend(entries.iter().filter(|other| other.key != entry.key).map(|other| other.key.clone()));
        }
      } else if !hidden.remove(&entry.key) {
        hidden.insert(entry.key.clone());
      }
      ui.ctx().request_repaint();
    }

    let (symbol_color, text_color) = match (hidden.contains(&entry.key), response.hovered()) {
      (true, _) => (entry.color.gamma_multiply(CHART_HIDDEN_ALPHA), colors.text_weak),
      (false, true) => (entry.color, colors.text_strong),
      (false, false) => (entry.color, colors.text),
    };
    paint_symbol(&painter, Rect::from_min_size(row.min, Vec2::new(CHART_LEGEND_SYMBOL, row_height)), entry.symbol, symbol_color);
    painter.galley_with_override_text_color(Pos2::new(row.left() + CHART_LEGEND_SYMBOL + CHART_LEGEND_GAP, row.top()), galley, text_color);
    if response.hovered() {
      hovered = Some(entry.key.clone());
    }
    row = row.translate(Vec2::new(0.0, row_height));
  }
  (hovered, rect)
}



// ==================== STRUCTS ====================
/// Mean and standard deviation of a series' y values. The standard deviation is the sample one (divided by n − 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Statistics {
  pub count: usize,
  pub mean: f64,
  pub std_dev: f64,
}


impl Statistics {
  /// Statistics of the finite values; `None` when there are none. Two passes over the values (the second for the deviations from the mean, which keeps σ accurate), without copying them.
  pub fn of(values: impl Iterator<Item = f64> + Clone) -> Option<Statistics> {
    let finite = values.filter(|value| value.is_finite());
    let (count, sum) = finite.clone().fold((0_usize, 0.0), |(count, sum), value| (count + 1, sum + value));
    if count == 0 {
      return None;
    }
    let mean = sum / count as f64;
    let squares: f64 = finite.map(|value| (value - mean).powf(2.0)).sum();
    let variance = if count > 1 {
      squares / (count - 1) as f64
    } else {
      0.0
    };
    Some(Statistics { count, mean, std_dev: variance.sqrt() })
  }
}


/// What the plot reported under the pointer this frame, for Airframe's own hover box.
struct Hover {
  series: Option<String>,
  x: f64,
  y: f64,
}


/// What a legend entry's symbol looks like: the way its item is drawn.
#[derive(Clone, Copy)]
enum Symbol {
  Line,
  Points,
  Bars,
  /// Dashed line (a mean).
  Dashed,
  /// Translucent band (±1σ).
  Band,
}


/// One row of the legend. The key stays the same while the label may show changing values.
struct LegendEntry {
  key: String,
  label: String,
  color: Color32,
  symbol: Symbol,
}


/// Kind of a data series.
enum SeriesKind {
  Line,
  Scatter,
  /// Bars of this width, in x units.
  Bars(f64),
}


/// Points of a series: a slice or a `Vec`, read again every frame, or a [`Samples`], for long recordings. Everything [`Chart2D`] takes points from converts into it.
pub enum SeriesData<'a> {
  Points(Cow<'a, [[f64; 2]]>),
  Samples(&'a Samples),
}


impl SeriesData<'_> {
  pub(crate) fn points(&self) -> &[[f64; 2]] {
    match self {
      SeriesData::Points(points) => points,
      SeriesData::Samples(samples) => samples,
    }
  }


  fn into_points(self) -> Vec<[f64; 2]> {
    match self {
      SeriesData::Points(points) => points.into_owned(),
      SeriesData::Samples(samples) => samples.to_vec(),
    }
  }


  fn is_sorted(&self) -> bool {
    match self {
      SeriesData::Points(points) => points.is_sorted_by(|a, b| a[0] <= b[0]),
      SeriesData::Samples(samples) => samples.is_sorted(),
    }
  }


  /// Changes whenever the points do; `None` when that cannot be known.
  pub(crate) fn revision(&self) -> Option<(u64, usize)> {
    match self {
      SeriesData::Points(_) => None,
      SeriesData::Samples(samples) => Some(samples.revision()),
    }
  }


  /// Lowest and highest finite x and y.
  pub(crate) fn limits(&self) -> [[f64; 2]; 2] {
    match self {
      SeriesData::Points(points) => scan_limits(points),
      SeriesData::Samples(samples) => samples.limits(),
    }
  }


  fn statistics(&self) -> Option<Statistics> {
    match self {
      SeriesData::Points(points) => Statistics::of(points.iter().map(|point| point[1])),
      SeriesData::Samples(samples) => samples.statistics(),
    }
  }


  fn decimate(&self, x_range: (f64, f64), columns: usize) -> Vec<[f64; 2]> {
    match self {
      SeriesData::Points(points) => decimate(points, x_range, columns, |range| scan_extremes(points, range)),
      SeriesData::Samples(samples) => decimate(samples, x_range, columns, |range| samples.extremes(range)),
    }
  }
}


impl<'a, T: Into<Cow<'a, [[f64; 2]]>>> From<T> for SeriesData<'a> {
  fn from(points: T) -> Self {
    SeriesData::Points(points.into())
  }
}


impl<'a> From<&'a Samples> for SeriesData<'a> {
  fn from(samples: &'a Samples) -> Self {
    SeriesData::Samples(samples)
  }
}


/// Marked range of x, shaded across the whole height of the chart.
struct MarkedSpan {
  label: String,
  start: f64,
  end: f64,
}


/// One named data series.
struct Series<'a> {
  name: String,
  points: SeriesData<'a>,
  kind: SeriesKind,
  color: Option<Color32>,
}


/// 2D chart of lines, scatter points and bars.
#[must_use = "call `.show(ui)`"]
pub struct Chart2D<'a> {
  id: egui::IdSalt,
  title: Option<String>,
  x_label: Option<String>,
  y_label: Option<String>,
  height: Option<f32>,
  equal_aspect: bool,
  legend: bool,
  interactive: bool,
  statistics: bool,
  help: bool,
  export: bool,
  /// x of the vertical cursor line.
  cursor: Option<f64>,
  spans: Vec<MarkedSpan>,
  series: Vec<Series<'a>>,
}


impl<'a> Chart2D<'a> {
  /// `id_salt` must be unique among the charts of the same parent; it keeps the zoom and pan between frames.
  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    Chart2D {
      id: egui::IdSalt::new(id_salt),
      title: None,
      x_label: None,
      y_label: None,
      height: None,
      equal_aspect: false,
      legend: true,
      interactive: true,
      statistics: true,
      help: true,
      export: true,
      cursor: None,
      spans: Vec::new(),
      series: Vec::new(),
    }
  }


  /// Heading above the chart.
  pub fn title(mut self, title: impl Into<String>) -> Self {
    self.title = Some(title.into());
    self
  }


  /// Axis label, with the unit in brackets, e.g. `"z [mm]"`.
  pub fn x_label(mut self, label: impl Into<String>) -> Self {
    self.x_label = Some(label.into());
    self
  }


  pub fn y_label(mut self, label: impl Into<String>) -> Self {
    self.y_label = Some(label.into());
    self
  }


  /// Chart height \[px\]; the remaining height by default.
  pub fn height(mut self, height: f32) -> Self {
    self.height = Some(height);
    self
  }


  /// Same scale on both axes (circles look round).
  pub fn equal_aspect(mut self) -> Self {
    self.equal_aspect = true;
    self
  }


  /// Hides the legend.
  pub fn without_legend(mut self) -> Self {
    self.legend = false;
    self
  }


  /// Fixed view: no zoom, pan or box selection.
  pub fn static_view(mut self) -> Self {
    self.interactive = false;
    self
  }


  /// Shows or hides the μ and σ buttons, which draw each series' mean and ±1σ band (shown by default).
  pub fn statistics(mut self, statistics: bool) -> Self {
    self.statistics = statistics;
    self
  }


  /// Shows or hides the ⓘ button that lists the mouse controls (shown by default).
  pub fn help(mut self, help: bool) -> Self {
    self.help = help;
    self
  }


  /// Shows or hides the PDF button that saves the chart as it is on screen (shown by default).
  pub fn export(mut self, export: bool) -> Self {
    self.export = export;
    self
  }


  /// Vertical line across the whole height at `x` (e.g. the current time of a playback), in the accent colour. Not in the legend, not hovered, and kept in the PDF export. The last call wins; a NaN or infinite `x` draws nothing. While the chart follows the data, its x range grows to keep the cursor in view.
  pub fn cursor(mut self, x: f64) -> Self {
    self.cursor = Some(x).filter(|x| x.is_finite());
    self
  }


  /// Marks the range of x from `start` to `end` (e.g. a phase of a test), shaded across the whole height in a tint of the accent colour, with `label` at the top. Not in the legend, not hovered, and kept in the PDF export; it does not change the chart's range. Call it once per span. `start` and `end` may come in any order; a span with a NaN or infinite end is skipped.
  pub fn span(mut self, label: impl Into<String>, start: f64, end: f64) -> Self {
    if start.is_finite() && end.is_finite() {
      self.spans.push(MarkedSpan {
        label: label.into(),
        start: start.min(end),
        end: start.max(end),
      });
    }
    self
  }


  fn add(mut self, name: impl Into<String>, points: impl Into<SeriesData<'a>>, kind: SeriesKind) -> Self {
    self.series.push(Series { name: name.into(), points: points.into(), kind, color: None });
    self
  }


  /// Line through `points` ([x, y]): a slice, a `Vec` or, for long recordings, a [`Samples`] by reference.
  pub fn line(self, name: impl Into<String>, points: impl Into<SeriesData<'a>>) -> Self {
    self.add(name, points, SeriesKind::Line)
  }


  /// Unconnected points.
  pub fn scatter(self, name: impl Into<String>, points: impl Into<SeriesData<'a>>) -> Self {
    self.add(name, points, SeriesKind::Scatter)
  }


  /// One bar per point ([x, height]), `width` wide in x units.
  pub fn bars(self, name: impl Into<String>, points: impl Into<SeriesData<'a>>, width: f64) -> Self {
    self.add(name, points, SeriesKind::Bars(width))
  }


  /// Colour of the series added last (instead of the theme's next series colour).
  pub fn color(mut self, color: Color32) -> Self {
    if let Some(series) = self.series.last_mut() {
      series.color = Some(color);
    }
    self
  }


  pub fn show(self, ui: &mut Ui) -> Response {
    let plot_id = ui.make_persistent_id(self.id);
    let mut export = PdfExport::load(ui, plot_id, "chart.pdf", true);
    // While a PDF is taken, the chart is drawn in Classic light colours, on the CPU and without anything that follows the pointer, and its shapes are recorded.
    let capturing = export.capturing;
    let export_theme = capturing.then(|| ExportTheme::begin(ui));
    let record_start = capturing.then(|| PdfExport::next_shape(ui));
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());

    let title = self.title.clone();

    // egui_plot's hover label is plain text: it only reports what is under the pointer, and Airframe draws the box (series name in bold).
    let x_name = self.x_label.clone().unwrap_or_else(|| "x".into());
    let y_name = self.y_label.clone().unwrap_or_else(|| "y".into());
    let hover: RefCell<Option<Hover>> = RefCell::new(None);
    let label_formatter = |position: &egui_plot::HoverPosition<'_>| {
      let (series, point) = match position {
        egui_plot::HoverPosition::NearDataPoint { plot_name, position, .. } => (Some(plot_name.to_string()), *position),
        egui_plot::HoverPosition::Elsewhere { position } => (None, *position),
      };
      *hover.borrow_mut() = Some(Hover { series, x: point.x, y: point.y });
      None
    };

    // Mean and ±1σ band, switched on and off with the μ and σ buttons.
    let shown_id = plot_id.with("airframe_statistics");
    let (show_mean, show_std) = if self.statistics {
      ui.data(|data| data.get_temp::<(bool, bool)>(shown_id)).unwrap_or_default()
    } else {
      (false, false)
    };
    // Legend entries hidden by a click, and the one under the pointer last frame (its item is highlighted).
    let hidden_id = plot_id.with("airframe_hidden");
    let hovered_id = plot_id.with("airframe_legend_hovered");
    let mut hidden: HashSet<String> = ui.data(|data| data.get_temp(hidden_id)).unwrap_or_default();
    let hovered: Option<String> = ui.data(|data| data.get_temp(hovered_id)).flatten();
    let mut entries: Vec<LegendEntry> = Vec::new();

    let mut chart = egui_plot::Plot::new(self.id).height(self.height.unwrap_or(ui.available_height())).label_formatter(label_formatter);
    if capturing {
      chart = chart.show_x(false).show_y(false);
    }
    if let Some(label) = self.x_label {
      chart = chart.x_axis_label(label);
    }
    if let Some(label) = self.y_label {
      chart = chart.y_axis_label(label);
    }
    if self.equal_aspect {
      chart = chart.data_aspect(1.0);
    }
    if !self.interactive {
      chart = chart.allow_zoom(false).allow_drag(false).allow_scroll(false).allow_boxed_zoom(false).allow_axis_zoom_drag(false);
    }

    let help = self.help;
    let interactive = self.interactive;
    let shown = |key: &str| !hidden.contains(key);
    let highlighted = |key: &str| hovered.as_deref() == Some(key);
    // Title and plot (with axes and legend) in one scope: its rectangle is what a PDF export captures.
    let egui::InnerResponse { inner: plot, response: whole } = ui.scope(|ui| {
      if let Some(title) = &title {
        ui.label(RichText::new(title).size(theme.heading_size).strong().color(colors.text_strong));
      }
      chart.show(ui, |plot_ui| {
        // Visible x range: the whole data while the plot follows the data, otherwise what the user zoomed to.
        let bounds = plot_ui.plot_bounds();
        let follows_data = plot_ui.auto_bounds().x;
        let columns = (plot_ui.response().rect.width() * plot_ui.ctx().pixels_per_point()).max(1.0) as usize;

        // Spans and cursor first, so the data is drawn over them. They have no legend entry, so legend clicks do not hide them.
        for span in &self.spans {
          plot_ui.span(egui_plot::Span::new(span.label.clone(), span.start..=span.end).fill(tint(colors.accent, CHART_SPAN_ALPHA)));
        }
        if let Some(x) = self.cursor {
          plot_ui.vline(
            egui_plot::VLine::new("airframe_cursor", x)
              .id("airframe_cursor")
              .color(colors.accent)
              .width(CHART_CURSOR_WIDTH)
              .allow_hover(false),
          );
        }

        for (index, series) in self.series.into_iter().enumerate() {
          let color = series.color.unwrap_or(colors.series(index));
          let name = series.name.clone();
          let mut add_entry = |key: String, label: String, symbol: Symbol| {
            if !entries.iter().any(|entry| entry.key == key) {
              entries.push(LegendEntry { key, label, color, symbol });
            }
          };
          let symbol = match series.kind {
            SeriesKind::Line => Symbol::Line,
            SeriesKind::Scatter => Symbol::Points,
            SeriesKind::Bars(_) => Symbol::Bars,
          };
          add_entry(name.clone(), name.clone(), symbol);

          // Statistics under the data: ±1σ band over the series' x range, mean line across the plot, each with its value in the legend.
          let statistics = if show_mean || show_std {
            series.points.statistics()
          } else {
            None
          };
          if let Some(statistics) = statistics {
            if show_mean {
              let key = format!("{name} mean");
              if shown(&key) {
                let mean = egui_plot::HLine::new(key.clone(), statistics.mean).id(("airframe_mean", index)).color(color).width(CHART_MEAN_WIDTH).style(LineStyle::dashed_dense());
                plot_ui.hline(mean.highlight(highlighted(&key)));
              }
              add_entry(key, format!("μ = {}", format_value(statistics.mean)), Symbol::Dashed);
            }
            if show_std {
              let key = format!("{name} ±1σ");
              if shown(&key) {
                // Finite x range only, looked up instead of scanned for a `Samples`; without one there is no band.
                let [[x_min, _], [x_max, _]] = series.points.limits();
                if x_min.is_finite() && x_max.is_finite() {
                  let low = statistics.mean - statistics.std_dev;
                  let high = statistics.mean + statistics.std_dev;
                  let band = egui_plot::Polygon::new(key.clone(), vec![[x_min, low], [x_max, low], [x_max, high], [x_min, high]]).id(("airframe_band", index));
                  plot_ui.polygon(band.fill_color(tint(color, CHART_STD_BAND_ALPHA)).stroke(Stroke::new(0.0, color)).allow_hover(false).highlight(highlighted(&key)));
                }
              }
              add_entry(key, format!("σ = {}", format_value(statistics.std_dev)), Symbol::Band);
            }
          }

          if !shown(&name) {
            continue;
          }
          let highlight = highlighted(&name);
          let mut points = series.points;
          // Long lines sorted by x are reduced to a few points per pixel column instead.
          let mark = match series.kind {
            SeriesKind::Line if !points.is_sorted() => Some(Mark::Path(CHART_LINE_WIDTH)),
            SeriesKind::Scatter => Some(Mark::Dots(CHART_POINT_RADIUS)),
            _ => None,
          };
          // Not for a PDF: what the GPU draws is not in the recorded shapes.
          if let Some(mark) = mark
            && !capturing
          {
            match GpuSeries::new(name.clone(), points, color, mark, plot_id.with(("airframe_series", index)), plot_ui) {
              Ok(series) => {
                plot_ui.add(series.highlight(highlight));
                continue;
              }
              Err(returned) => points = returned,
            }
          }

          match series.kind {
            SeriesKind::Line => {
              let reduced = match (points.points().first(), points.points().last()) {
                (Some(first), Some(last)) if mark.is_none() && points.points().len() > (CHART_DECIMATION_FACTOR * columns) => {
                  let x_range = if follows_data {
                    (first[0], last[0])
                  } else {
                    (bounds.min()[0], bounds.max()[0])
                  };
                  points.decimate(x_range, columns)
                }
                _ => points.into_points(),
              };
              plot_ui.line(egui_plot::Line::new(name, reduced).color(color).width(CHART_LINE_WIDTH).highlight(highlight));
            }
            SeriesKind::Scatter => plot_ui.points(egui_plot::Points::new(name, points.into_points()).color(color).radius(CHART_POINT_RADIUS).highlight(highlight)),
            SeriesKind::Bars(width) => {
              let bars = points.points().iter().map(|&[x, height]| egui_plot::Bar::new(x, height).width(width)).collect();
              plot_ui.bar_chart(egui_plot::BarChart::new(name, bars).color(color).highlight(highlight));
            }
          }
        }
      })
    });
    let area = plot.response.rect;

    // ---------- LEGEND ----------
    let (legend_hovered, legend_rect) = if self.legend && !entries.is_empty() {
      show_legend(ui, plot_id.with("airframe_legend"), area, &entries, &mut hidden)
    } else {
      (None, Rect::NOTHING)
    };
    if legend_hovered != hovered {
      ui.ctx().request_repaint();
    }
    ui.data_mut(|data| {
      data.insert_temp(hidden_id, hidden);
      data.insert_temp(hovered_id, legend_hovered);
    });

    // ---------- PDF RECORDING ----------
    // Title, plot and legend are drawn by now: everything the PDF shows.
    if let Some(start) = record_start {
      export.record(ui, start);
    }
    if let Some(export_theme) = export_theme {
      export_theme.end(ui);
    }

    // ---------- HOVER BOX ----------
    // Not while taking the PDF screenshot, nor over the legend (it would cover the entries).
    let hover = hover.take().filter(|_| !capturing);
    if let (Some(hover), Some(pointer)) = (hover, plot.response.hover_pos().filter(|pointer| !legend_rect.contains(*pointer))) {
      hover_box(ui, area, pointer, hover.series.as_deref(), &[(x_name, format_value(hover.x)), (y_name, format_value(hover.y))]);
    }

    // ---------- CORNER BUTTONS ----------
    // Only while the pointer is over the chart, and never in the exported picture.
    let buttons = !capturing && ui.rect_contains_pointer(area);
    // Bottom left: μ and σ.
    if self.statistics && buttons {
      let mut slot = Rect::from_min_size(area.left_bottom() + Vec2::new(OVERLAY_CORNER_MARGIN, -(OVERLAY_CORNER_BUTTON.y + OVERLAY_CORNER_MARGIN)), OVERLAY_CORNER_BUTTON);
      let mut shown = (show_mean, show_std);
      for (on, symbol, tooltip) in [(&mut shown.0, CHART_MEAN_SYMBOL, "Mean of each series"), (&mut shown.1, CHART_STD_SYMBOL, "±1 std band of each series")] {
        if ui.put(slot, IconButton::new(symbol).selected(*on).tooltip(tooltip)).clicked() {
          *on = !*on;
        }
        slot = slot.translate(Vec2::new(OVERLAY_CORNER_BUTTON.x + OVERLAY_CORNER_GAP, 0.0));
      }
      if shown != (show_mean, show_std) {
        ui.data_mut(|data| data.insert_temp(shown_id, shown));
        ui.ctx().request_repaint();
      }
    }

    // Bottom right: help and PDF export.
    let mut help_lines: Vec<(&str, &str)> = Vec::new();
    if interactive {
      help_lines.extend(CHART_HELP_MOVING);
    }
    if self.legend {
      help_lines.extend(CHART_HELP_LEGEND);
    }
    if self.statistics {
      help_lines.push(CHART_HELP_STATISTICS);
    }
    corner_buttons(ui, plot_id, area, buttons, help.then_some(help_lines.as_slice()), self.export.then_some(&mut export), whole.rect);
    export.store(ui, plot_id);

    plot.response
  }
}
