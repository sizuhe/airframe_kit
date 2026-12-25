//! Series of [`Chart2D`](crate::Chart2D) with many points, drawn on the GPU by the renderer of the 3D views: scatter points as dots, and lines that are not sorted by x as one segment per pair of points. egui would build the triangles of every point again in every frame; here they are uploaded once, and moving or zooming the chart only changes the view.



use std::cell::OnceCell;
use std::ops::RangeInclusive;
use std::sync::Arc;

use eframe::egui;
use egui::{Color32, Id, Pos2, Shape, Ui};
use egui_plot::{ClosestElem, PlotBounds, PlotGeometry, PlotItem, PlotItemBase, PlotPoint, PlotTransform, PlotUi};

use crate::charts::SeriesData;
use crate::scene::gpu::{self, GpuFrame, GpuView};
use crate::scene::primitives::{Dot, Geometry, Layer, Segment};





// ==================== CONSTANTS ====================
/// Series with fewer points than this are drawn by egui_plot.
pub(crate) const MIN_POINTS: usize = 2_000;

/// Largest scale \[px per half of the data range\] at which the GPU's 32-bit positions are still exact to about a quarter of a pixel.
const MAX_SCALE: f64 = 4e6;

/// How much bigger dots and lines are while highlighted, as egui_plot does it.
const HIGHLIGHT_DOT: f32 = std::f32::consts::SQRT_2;
const HIGHLIGHT_LINE: f32 = 2.0;



// ==================== STRUCTS ====================
/// How the points are drawn: dots of this radius, or segments of this width between them \[px\].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Mark {
  Dots(f32),
  Path(f32),
}


/// What was uploaded, so it is only made again when it changes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Contents {
  /// State of the [`Samples`](crate::Samples); `None` for a slice, which could have changed without a trace.
  revision: Option<(u64, usize)>,
  mark: Mark,
  color: Color32,
}


/// Series as the GPU draws it: positions from -1 to 1 over the range of the data, so they keep their precision in 32 bits whatever the values are.
#[derive(Clone)]
struct Uploaded {
  contents: Contents,
  middle: [f64; 2],
  half_range: [f64; 2],
  layers: Arc<Vec<Layer>>,
}


impl Uploaded {
  fn new(points: &[[f64; 2]], limits: [[f64; 2]; 2], contents: Contents) -> Self {
    let [low, high] = limits;
    let middle = [0, 1].map(|axis| (low[axis] + high[axis]) / 2.0);
    let half_range = [0, 1].map(|axis| {
      let half = (high[axis] - low[axis]) / 2.0;
      if half > 0.0 {
        half
      } else {
        1.0
      }
    });
    let position = |point: &[f64; 2]| [((point[0] - middle[0]) / half_range[0]) as f32, ((point[1] - middle[1]) / half_range[1]) as f32, 0.0];
    let finite = |point: &&[f64; 2]| point[0].is_finite() && point[1].is_finite();
    let color = contents.color.to_array();

    let mut geometry = Geometry::default();
    match contents.mark {
      Mark::Dots(radius) => geometry.dots = points.iter().filter(finite).map(|point| Dot { position: position(point), color, radius }).collect(),
      Mark::Path(width) => {
        // A point that is not finite leaves a gap.
        let pairs = points.windows(2).filter(|pair| pair.iter().all(|point| finite(&point)));
        geometry.lines = pairs.map(|pair| Segment { start: position(&pair[0]), end: position(&pair[1]), color, width }).collect();
      }
    }
    Uploaded { contents, middle, half_range, layers: Arc::new(vec![Layer::whole(geometry)]) }
  }
}


/// The plot item. Bounds, hovering and the legend work as for egui_plot's own items.
pub(crate) struct GpuSeries<'a> {
  base: PlotItemBase,
  points: SeriesData<'a>,
  color: Color32,
  mark: Mark,
  /// Lowest and highest finite x and y.
  limits: [[f64; 2]; 2],
  id: Id,
  /// Point closest to the pointer, once `find_closest` found it. egui_plot then reads it as the only point of the item, so the others need no copy in its own type.
  closest: OnceCell<PlotPoint>,
}


impl<'a> GpuSeries<'a> {
  /// Series `name` for the chart, or its points back when egui_plot has to draw them: too few to matter, zoomed in so far that 32-bit positions are too coarse, or no GPU. `id` must be unique in the app and the same in every frame.
  pub(crate) fn new(name: String, points: SeriesData<'a>, color: Color32, mark: Mark, id: Id, plot_ui: &PlotUi<'_>) -> Result<Self, SeriesData<'a>> {
    if points.points().len() < MIN_POINTS {
      return Err(points);
    }
    let limits = points.limits();
    let scale = plot_ui.transform().dpos_dvalue();
    // An axis that follows the data shows all of it, so its scale is never too big (the transform can still be from before the data).
    let follows = [plot_ui.auto_bounds().x, plot_ui.auto_bounds().y];
    for axis in 0..2 {
      let half_range = (limits[1][axis] - limits[0][axis]) / 2.0;
      // Not finite when no point is.
      if !half_range.is_finite() || (!follows[axis] && (half_range * scale[axis]).abs() > MAX_SCALE) {
        return Err(points);
      }
    }
    // Last: it counts on something being drawn on the GPU in this frame.
    if !gpu::usable(plot_ui.ctx(), plot_ui.response().rect) {
      return Err(points);
    }
    Ok(GpuSeries { base: PlotItemBase::new(name), points, color, mark, limits, id, closest: OnceCell::new() })
  }


  /// Draws the series bigger, e.g. while its legend entry is hovered.
  pub(crate) fn highlight(mut self, highlight: bool) -> Self {
    if highlight {
      self.mark = match self.mark {
        Mark::Dots(radius) => Mark::Dots(radius * HIGHLIGHT_DOT),
        Mark::Path(width) => Mark::Path(width * HIGHLIGHT_LINE),
      };
    }
    self
  }


  /// The series ready for the GPU: from the last frame when it is known not to have changed.
  fn uploaded(&self, ui: &Ui) -> Uploaded {
    let contents = Contents { revision: self.points.revision(), mark: self.mark, color: self.color };
    if contents.revision.is_none() {
      return Uploaded::new(self.points.points(), self.limits, contents);
    }

    let last: Option<Uploaded> = ui.data(|data| data.get_temp(self.id));
    if let Some(uploaded) = last.filter(|uploaded| uploaded.contents == contents) {
      return uploaded;
    }
    let uploaded = Uploaded::new(self.points.points(), self.limits, contents);
    ui.data_mut(|data| data.insert_temp(self.id, uploaded.clone()));
    uploaded
  }
}


impl PlotItem for GpuSeries<'_> {
  fn shapes(&self, ui: &Ui, transform: &PlotTransform, shapes: &mut Vec<Shape>) {
    let Uploaded { middle, half_range, layers, .. } = self.uploaded(ui);
    let (bounds, per_value) = (transform.bounds(), transform.dpos_dvalue());
    let center = [0, 1].map(|axis| (((bounds.min()[axis] + bounds.max()[axis]) / 2.0) - middle[axis]) / half_range[axis]);
    // Screen y grows downwards, the view's upwards.
    let scale = [half_range[0] * per_value[0], -(half_range[1] * per_value[1])];
    let view = GpuView::flat(center, scale);
    let ctx = ui.ctx().clone();
    shapes.push(gpu::paint_callback(*transform.frame(), self.id, GpuFrame { layers, view }, gpu::shared_state(&ctx), ctx).into());
  }


  fn initialize(&mut self, _x_range: RangeInclusive<f64>) {}


  fn color(&self) -> Color32 {
    self.color
  }


  fn geometry(&self) -> PlotGeometry<'_> {
    match self.closest.get() {
      Some(point) => PlotGeometry::Points(std::slice::from_ref(point)),
      None => PlotGeometry::None,
    }
  }


  fn bounds(&self) -> PlotBounds {
    PlotBounds::from_min_max(self.limits[0], self.limits[1])
  }


  fn base(&self) -> &PlotItemBase {
    &self.base
  }


  fn base_mut(&mut self) -> &mut PlotItemBase {
    &mut self.base
  }


  fn find_closest(&self, pointer: Pos2, transform: &PlotTransform) -> Option<ClosestElem> {
    let (at, scale) = (transform.value_from_position(pointer), transform.dpos_dvalue());
    let distance = |point: &[f64; 2]| ((point[0] - at.x) * scale[0]).powf(2.0) + ((point[1] - at.y) * scale[1]).powf(2.0);
    let (mut closest, mut lowest) = (None, f64::INFINITY);
    for point in self.points.points() {
      let distance = distance(point);
      if distance < lowest {
        (closest, lowest) = (Some(point), distance);
      }
    }
    let point = closest?;
    // Called once per frame, and an item lives for one frame.
    self.closest.get_or_init(|| PlotPoint::new(point[0], point[1]));
    Some(ClosestElem { index: 0, dist_sq: lowest as f32 })
  }
}
