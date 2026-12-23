//! [`Scene`]: what to draw in 3D, as primitives in world coordinates (lines, points, arrows, triangles, labels), plus helpers for common figures (boxes, grids, axes, surfaces, vector fields).
//!
//! The scene does not know how it is drawn. [`Scene3D`](crate::Scene3D) draws it today with egui shapes on the CPU; a GPU renderer can read the same primitives.



use eframe::egui;
use egui::{Color32, Stroke};

use crate::scene::colormap::Colormap;
use crate::scene::math::{Vec3, add, norm, scale};
use crate::theme::Palette;





// ==================== STRUCTS ====================
/// One thing to draw, in world coordinates.
#[derive(Debug, Clone, PartialEq)]
pub enum Primitive {
  Line { start: Vec3, end: Vec3, stroke: Stroke },
  /// Dot of `radius` \[px\] (stays the same size on screen).
  Point { position: Vec3, radius: f32, color: Color32 },
  /// Arrow from `origin` to `tip`, `width` \[px\] thick with a head on screen.
  Arrow { origin: Vec3, tip: Vec3, color: Color32, width: f32 },
  /// Filled triangle; shaded by its angle to the camera when the scene's shading is on.
  Triangle { corners: [Vec3; 3], color: Color32 },
  /// Text at a point, always facing the screen; drawn on top of everything.
  Label { position: Vec3, text: String, color: Color32, size: f32 },
}


/// Primitives of one frame, filled by the closure given to [`Scene3D::show`](crate::Scene3D::show).
#[derive(Debug, Clone)]
pub struct Scene {
  pub(crate) primitives: Vec<Primitive>,
  pub(crate) shading: bool,
  /// Colours of the current light / dark mode, for helpers and app code.
  pub palette: Palette,
}


impl Scene {
  pub(crate) fn new(palette: Palette) -> Self {
    Scene {
      primitives: Vec::new(),
      shading: true,
      palette,
    }
  }


  /// Number of primitives added so far.
  pub fn len(&self) -> usize {
    self.primitives.len()
  }


  pub fn is_empty(&self) -> bool {
    self.primitives.is_empty()
  }


  /// Turns off the flat shading of triangles (they keep their exact colour, e.g. for colour-mapped data).
  pub fn without_shading(&mut self) {
    self.shading = false;
  }


  // ---------- PRIMITIVES ----------
  pub fn line(&mut self, start: Vec3, end: Vec3, stroke: impl Into<Stroke>) {
    self.primitives.push(Primitive::Line { start, end, stroke: stroke.into() });
  }


  /// Connected lines through `points`; `closed` joins the last point to the first.
  pub fn polyline(&mut self, points: &[Vec3], closed: bool, stroke: impl Into<Stroke>) {
    let stroke = stroke.into();
    for pair in points.windows(2) {
      self.line(pair[0], pair[1], stroke);
    }
    if closed && points.len() > 2 {
      self.line(points[points.len() - 1], points[0], stroke);
    }
  }


  pub fn point(&mut self, position: Vec3, radius: f32, color: Color32) {
    self.primitives.push(Primitive::Point { position, radius, color });
  }


  pub fn arrow(&mut self, origin: Vec3, tip: Vec3, color: Color32, width: f32) {
    self.primitives.push(Primitive::Arrow { origin, tip, color, width });
  }


  pub fn triangle(&mut self, corners: [Vec3; 3], color: Color32) {
    self.primitives.push(Primitive::Triangle { corners, color });
  }


  /// Filled quadrilateral (two triangles), corners in order around the edge.
  pub fn quad(&mut self, corners: [Vec3; 4], color: Color32) {
    self.triangle([corners[0], corners[1], corners[2]], color);
    self.triangle([corners[0], corners[2], corners[3]], color);
  }


  pub fn label(&mut self, position: Vec3, text: impl Into<String>, color: Color32, size: f32) {
    self.primitives.push(Primitive::Label { position, text: text.into(), color, size });
  }


  // ---------- FIGURES ----------
  /// Edges of an axis-aligned box centred at `center` with sides `size` (x, y, z).
  pub fn box_edges(&mut self, center: Vec3, size: Vec3, stroke: impl Into<Stroke>) {
    let stroke = stroke.into();
    let half = scale(size, 0.5);

    for axis in 0..3 {
      let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
      for (a, b) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let mut start = center;
        start[axis] -= half[axis];
        start[u] += a * half[u];
        start[v] += b * half[v];
        let mut end = start;
        end[axis] += size[axis];
        self.line(start, end, stroke);
      }
    }
  }


  /// Edges of a cube of side `side` centred at `center`.
  pub fn cube_edges(&mut self, center: Vec3, side: f64, stroke: impl Into<Stroke>) {
    self.box_edges(center, [side; 3], stroke);
  }


  /// Square of side `side` perpendicular to `axis` (0 = X, 1 = Y, 2 = Z), centred on that axis at `offset`.
  pub fn square(&mut self, axis: usize, offset: f64, side: f64, stroke: impl Into<Stroke>) {
    let half = side / 2.0;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let corner = |a: f64, b: f64| {
      let mut point = [0.0; 3];
      point[axis] = offset;
      point[u] = a;
      point[v] = b;
      point
    };

    self.polyline(&[corner(half, half), corner(-half, half), corner(-half, -half), corner(half, -half)], true, stroke);
  }


  /// Square grid in the plane z = `height`, `half_extent` from the centre in x and y, one line every `step`.
  pub fn grid(&mut self, height: f64, half_extent: f64, step: f64, color: Color32) {
    if step <= 0.0 {
      return;
    }
    let lines = (half_extent / step).floor() as i32;
    let reach = lines as f64 * step;
    let stroke = Stroke::new(1.0, color);

    for i in -lines..=lines {
      let position = i as f64 * step;
      self.line([position, -reach, height], [position, reach, height], stroke);
      self.line([-reach, position, height], [reach, position, height], stroke);
    }
  }


  /// Like [`Scene::grid`], with a round spacing (1, 2 or 5 × a power of ten) chosen so there are at most `max_lines` lines across.
  pub fn auto_grid(&mut self, height: f64, half_extent: f64, max_lines: f64, color: Color32) {
    let raw = (2.0 * half_extent) / max_lines.max(1.0);
    let magnitude = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|factor| factor * magnitude).find(|step| *step >= raw).unwrap_or(10.0 * magnitude);

    self.grid(height, half_extent, step, color);
  }


  /// X, Y, Z axes through the origin, `length` each way, labelled at their positive ends in the theme's series colours.
  pub fn axes(&mut self, length: f64) {
    let names = ["x", "y", "z"];
    for (axis, name) in names.iter().enumerate() {
      let (mut negative, mut positive, mut label) = ([0.0; 3], [0.0; 3], [0.0; 3]);
      negative[axis] = -length;
      positive[axis] = length;
      label[axis] = length * 1.08;
      self.line(negative, positive, Stroke::new(1.0, self.palette.scene_axis));
      self.label(label, *name, self.palette.series(axis), 18.0);
    }
  }


  /// Surface z = f(x, y) over a square grid: `samples` × `samples` cells covering ±`half_extent`, coloured by height with `colormap` between `z_range`.
  pub fn surface(&mut self, half_extent: f64, samples: usize, z_range: (f64, f64), colormap: Colormap, height: impl Fn(f64, f64) -> f64) {
    let samples = samples.max(1);
    let step = (2.0 * half_extent) / samples as f64;
    let coordinate = |index: usize| -half_extent + (index as f64 * step);
    // Each grid height once (a corner is shared by up to four quads): the height function is usually the expensive part.
    let heights: Vec<f64> = (0..=samples).flat_map(|i| (0..=samples).map(move |j| (i, j))).map(|(i, j)| height(coordinate(i), coordinate(j))).collect();
    let point = |i: usize, j: usize| [coordinate(i), coordinate(j), heights[(i * (samples + 1)) + j]];
    self.primitives.reserve(2 * samples.pow(2));

    for i in 0..samples {
      for j in 0..samples {
        let corners = [point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)];
        let mean = corners.iter().map(|corner| corner[2]).sum::<f64>() / 4.0;
        self.quad(corners, colormap.map(mean, z_range.0, z_range.1));
      }
    }
  }


  /// Vector field: one arrow per (origin, vector) pair, `length_scale` world units per unit of vector, coloured by magnitude with `colormap` between `magnitude_range`.
  pub fn vector_field(&mut self, field: &[(Vec3, Vec3)], length_scale: f64, colormap: Colormap, magnitude_range: (f64, f64)) {
    self.primitives.reserve(field.len());
    for &(origin, vector) in field {
      let color = colormap.map(norm(vector), magnitude_range.0, magnitude_range.1);
      self.arrow(origin, add(origin, scale(vector, length_scale)), color, 1.5);
    }
  }
}
