//! [`Scene`]: what to draw in 3D, in world coordinates (lines, points, arrows, triangles, labels), plus helpers for common figures (boxes, grids, axes, meshes, surfaces, vector fields).
//!
//! The scene does not know how it is drawn, but it stores everything as the GPU reads it: adding an element is one small copy, the GPU renderer uploads the arrays as they are, and the CPU renderer reads the same ones. Positions are given in `f64` and stored in `f32` (about 7 digits), so keep scenes near the origin: subtract a large offset, such as map coordinates, first.



use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use bytemuck::{Pod, Zeroable};
use eframe::egui;
use egui::{Color32, Stroke};

use crate::scene::colormap::Colormap;
use crate::scene::math::{Vec3, add, norm, scale};
use crate::theme::Palette;
use crate::utils::constants::{
  SCENE_AXIS_LABEL_OFFSET, SCENE_AXIS_LABEL_SIZE, SCENE_AXIS_WIDTH, SCENE_BLOCK_ELEMENTS, SCENE_DYNAMIC_LAYER, SCENE_FIELD_ARROW_WIDTH, SCENE_GRID_ROUND_STEPS, SCENE_GRID_WIDTH,
};
use crate::utils::ids::next_unique_id;





// ==================== FUNCTIONS ====================
/// Hash of `value`, the same during a run of the program.
pub(crate) fn hash_of(value: impl Hash) -> u64 {
  let mut hasher = std::collections::hash_map::DefaultHasher::new();
  value.hash(&mut hasher);
  hasher.finish()
}


/// Position as the GPU stores it.
fn single(position: Vec3) -> [f32; 3] {
  position.map(|value| value as f32)
}


/// Position as the camera calculates with it.
pub(crate) fn double(position: [f32; 3]) -> Vec3 {
  position.map(f64::from)
}


/// Blocks of `SCENE_BLOCK_ELEMENTS` consecutive `elements` with the box around each one, whose corners `corners` gives.
fn blocks_of<T, const N: usize>(elements: &[T], corners: impl Fn(&T) -> [[f32; 3]; N]) -> Vec<Block> {
  elements.chunks(SCENE_BLOCK_ELEMENTS).enumerate().map(|(index, chunk)| {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for corner in chunk.iter().flat_map(&corners) {
      for axis in 0..3 {
        min[axis] = min[axis].min(corner[axis]);
        max[axis] = max[axis].max(corner[axis]);
      }
    }
    let start = index * SCENE_BLOCK_ELEMENTS;
    Block { min: double(min), max: double(max), start, end: start + chunk.len() }
  }).collect()
}



// ==================== STRUCTS ====================
/// Corner of a triangle. A triangle takes the colour of its last corner.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Vertex {
  pub(crate) position: [f32; 3],
  pub(crate) color: [u8; 4],
}


/// Line or arrow, `width` \[px\] thick.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Segment {
  pub(crate) start: [f32; 3],
  pub(crate) end: [f32; 3],
  pub(crate) color: [u8; 4],
  pub(crate) width: f32,
}


/// Dot of `radius` \[px\] (stays the same size on screen).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct Dot {
  pub(crate) position: [f32; 3],
  pub(crate) color: [u8; 4],
  pub(crate) radius: f32,
}


/// Text at a point, always facing the screen; drawn on top of everything.
#[derive(Debug, Clone)]
pub(crate) struct Label {
  pub(crate) position: Vec3,
  pub(crate) text: String,
  pub(crate) color: Color32,
  pub(crate) size: f32,
}


/// Consecutive elements and the box around them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Block {
  pub(crate) min: Vec3,
  pub(crate) max: Vec3,
  pub(crate) start: usize,
  pub(crate) end: usize,
}


/// Blocks of each kind of element that can be under the pointer.
#[derive(Debug, Clone, Default)]
pub(crate) struct Blocks {
  pub(crate) triangles: Vec<Block>,
  pub(crate) arrows: Vec<Block>,
  pub(crate) dots: Vec<Block>,
}


/// Everything in a scene or in one of its layers, one array per kind of element.
#[derive(Debug, Clone, Default)]
pub(crate) struct Geometry {
  pub(crate) vertices: Vec<Vertex>,
  /// Three corners (indices into `vertices`) per triangle.
  pub(crate) triangles: Vec<[u32; 3]>,
  pub(crate) lines: Vec<Segment>,
  pub(crate) arrows: Vec<Segment>,
  pub(crate) dots: Vec<Dot>,
  pub(crate) labels: Vec<Label>,
  /// Triangles keep their exact colour instead of being shaded by their angle to the camera.
  pub(crate) flat: bool,
  blocks: OnceLock<Blocks>,
}


impl Geometry {
  fn len(&self) -> usize {
    self.triangles.len() + self.lines.len() + self.arrows.len() + self.dots.len() + self.labels.len()
  }


  /// Empties it for the next frame, keeping the memory.
  fn clear(&mut self) {
    self.vertices.clear();
    self.triangles.clear();
    self.lines.clear();
    self.arrows.clear();
    self.dots.clear();
    self.labels.clear();
    self.flat = false;
    self.blocks = OnceLock::new();
  }


  /// Corners of a triangle.
  pub(crate) fn corners(&self, triangle: &[u32; 3]) -> [[f32; 3]; 3] {
    triangle.map(|index| self.vertices[index as usize].position)
  }


  /// Boxes around the elements, made the first time the pointer is over the view.
  pub(crate) fn blocks(&self) -> &Blocks {
    self.blocks.get_or_init(|| Blocks {
      triangles: blocks_of(&self.triangles, |triangle| self.corners(triangle)),
      arrows: blocks_of(&self.arrows, |arrow| [arrow.start, arrow.end]),
      dots: blocks_of(&self.dots, |dot| [dot.position]),
    })
  }
}


/// Part of a scene that is kept while its key stays the same: see [`Scene::layer`].
#[derive(Debug, Clone)]
pub(crate) struct Layer {
  /// Which layer of the view it is.
  pub(crate) id: u64,
  key: u64,
  /// Changes with the contents: the GPU uploads the layer again when it does.
  pub(crate) version: u64,
  pub(crate) geometry: Arc<Geometry>,
}


impl Layer {
  /// Everything in a view, as one layer.
  pub(crate) fn whole(geometry: Geometry) -> Self {
    Layer { id: SCENE_DYNAMIC_LAYER, key: 0, version: next_unique_id(), geometry: Arc::new(geometry) }
  }
}


/// What to draw, filled by the closure given to [`Scene3D::show`](crate::Scene3D::show).
#[derive(Debug)]
pub struct Scene {
  geometry: Geometry,
  layers: Vec<Layer>,
  /// Layers of the last frame, taken over while their key stays the same.
  previous: Vec<Layer>,
  /// Whether this is the inside of a layer.
  nested: bool,
  /// Colours of the current light / dark mode, for helpers and app code.
  pub palette: Palette,
}


impl Scene {
  /// Empty scene that can take over the layers in `previous`, and the memory of the last frame's contents when nothing else uses it any more.
  pub(crate) fn new(palette: Palette, mut previous: Vec<Layer>) -> Self {
    let mut geometry = Geometry::default();
    if let Some(index) = previous.iter().position(|layer| layer.id == SCENE_DYNAMIC_LAYER) {
      geometry = Arc::try_unwrap(previous.swap_remove(index).geometry).unwrap_or_default();
      geometry.clear();
    }
    Scene {
      geometry,
      layers: Vec::new(),
      previous,
      nested: false,
      palette,
    }
  }


  /// The finished scene: its layers, and everything else as one more.
  pub(crate) fn finish(mut self) -> Vec<Layer> {
    self.layers.push(Layer::whole(self.geometry));
    self.layers
  }


  /// Number of elements added so far (lines, points, arrows, triangles and labels), layers included.
  pub fn len(&self) -> usize {
    self.geometry.len() + self.layers.iter().map(|layer| layer.geometry.len()).sum::<usize>()
  }


  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }


  /// Turns off the flat shading of triangles (they keep their exact colour, e.g. for colour-mapped data). Inside a layer it affects only that layer.
  pub fn without_shading(&mut self) {
    self.geometry.flat = true;
  }


  /// Part of the scene that stays on the GPU: `build` only runs when `key` changes (e.g. a hash of the inputs, or a counter), the light / dark mode or the theme. Use it for the still parts of an animated scene, such as a mesh behind moving arrows. `name` must be unique in the view. A layer inside another one belongs to the outer one.
  pub fn layer(&mut self, name: impl Hash, key: impl Hash, build: impl FnOnce(&mut Scene)) {
    if self.nested {
      build(self);
      return;
    }

    // Never the id of the contents outside layers.
    let id = hash_of(name).max(SCENE_DYNAMIC_LAYER + 1);
    let key = hash_of((hash_of(key), self.palette));
    if let Some(index) = self.previous.iter().position(|layer| layer.id == id && layer.key == key) {
      self.layers.push(self.previous.swap_remove(index));
      return;
    }

    let mut scene = Scene { geometry: Geometry::default(), layers: Vec::new(), previous: Vec::new(), nested: true, palette: self.palette };
    build(&mut scene);
    self.layers.push(Layer { id, key, version: next_unique_id(), geometry: Arc::new(scene.geometry) });
  }


  // ---------- PRIMITIVES ----------
  pub fn line(&mut self, start: Vec3, end: Vec3, stroke: impl Into<Stroke>) {
    let stroke = stroke.into();
    self.geometry.lines.push(Segment { start: single(start), end: single(end), color: stroke.color.to_array(), width: stroke.width });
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


  /// Dot of `radius` \[px\] (stays the same size on screen).
  pub fn point(&mut self, position: Vec3, radius: f32, color: Color32) {
    self.geometry.dots.push(Dot { position: single(position), color: color.to_array(), radius });
  }


  /// Arrow from `origin` to `tip`, `width` \[px\] thick with a head on screen.
  pub fn arrow(&mut self, origin: Vec3, tip: Vec3, color: Color32, width: f32) {
    self.geometry.arrows.push(Segment { start: single(origin), end: single(tip), color: color.to_array(), width });
  }


  /// Filled triangle; shaded by its angle to the camera unless [`Scene::without_shading`]. For many triangles that share corners use [`Scene::mesh`], which stores each corner once.
  pub fn triangle(&mut self, corners: [Vec3; 3], color: Color32) {
    self.mesh(&corners, &[[0, 1, 2]], color);
  }


  /// Triangles between `corners`: each one is three indices into them.
  pub fn mesh(&mut self, corners: &[Vec3], triangles: &[[u32; 3]], color: Color32) {
    let first = self.geometry.vertices.len() as u32;
    let color = color.to_array();
    self.geometry.vertices.extend(corners.iter().map(|corner| Vertex { position: single(*corner), color }));
    self.geometry.triangles.extend(triangles.iter().map(|triangle| triangle.map(|index| first + index)));
  }


  /// Filled quadrilateral (two triangles), corners in order around the edge.
  pub fn quad(&mut self, corners: [Vec3; 4], color: Color32) {
    self.mesh(&corners, &[[1, 2, 0], [2, 3, 0]], color);
  }


  /// Text at a point, always facing the screen; drawn on top of everything.
  pub fn label(&mut self, position: Vec3, text: impl Into<String>, color: Color32, size: f32) {
    self.geometry.labels.push(Label { position, text: text.into(), color, size });
  }


  // ---------- FIGURES ----------
  /// Edges of an axis-aligned box centred at `center` with sides `size` (x, y, z).
  pub fn box_edges(&mut self, center: Vec3, size: Vec3, stroke: impl Into<Stroke>) {
    let stroke = stroke.into();
    let half = scale(size, 0.5);

    for axis in 0..3 {
      let u = (axis + 1) % 3;
      let v = (axis + 2) % 3;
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
    let u = (axis + 1) % 3;
    let v = (axis + 2) % 3;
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
    let stroke = Stroke::new(SCENE_GRID_WIDTH, color);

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
    let largest = SCENE_GRID_ROUND_STEPS[SCENE_GRID_ROUND_STEPS.len() - 1] * magnitude;
    let step = SCENE_GRID_ROUND_STEPS.into_iter().map(|factor| factor * magnitude).find(|step| *step >= raw).unwrap_or(largest);

    self.grid(height, half_extent, step, color);
  }


  /// X, Y, Z axes through the origin, `length` each way, labelled at their positive ends in the theme's series colours.
  pub fn axes(&mut self, length: f64) {
    let names = ["x", "y", "z"];
    for (axis, name) in names.iter().enumerate() {
      let mut negative = [0.0; 3];
      let mut positive = [0.0; 3];
      let mut label = [0.0; 3];
      negative[axis] = -length;
      positive[axis] = length;
      label[axis] = length * SCENE_AXIS_LABEL_OFFSET;
      self.line(negative, positive, Stroke::new(SCENE_AXIS_WIDTH, self.palette.scene_axis));
      self.label(label, *name, self.palette.series(axis), SCENE_AXIS_LABEL_SIZE);
    }
  }


  /// Surface z = f(x, y) over a square grid: `samples` × `samples` cells covering ±`half_extent`, coloured by height with `colormap` between `z_range`.
  pub fn surface(&mut self, half_extent: f64, samples: usize, z_range: (f64, f64), colormap: Colormap, height: impl Fn(f64, f64) -> f64) {
    let samples = samples.max(1);
    let step = (2.0 * half_extent) / samples as f64;
    let coordinate = |index: usize| -half_extent + (index as f64 * step);
    // Each grid height once (a corner is shared by up to four quads): the height function is usually the expensive part.
    let heights: Vec<f64> = (0..=samples).flat_map(|i| (0..=samples).map(move |j| (i, j))).map(|(i, j)| height(coordinate(i), coordinate(j))).collect();
    let index = |i: usize, j: usize| (i * (samples + 1)) + j;

    let first = self.geometry.vertices.len() as u32;
    self.geometry.vertices.reserve((samples + 1).pow(2));
    self.geometry.triangles.reserve(2 * samples.pow(2));
    for i in 0..=samples {
      for j in 0..=samples {
        let position = single([coordinate(i), coordinate(j), heights[index(i, j)]]);
        if i == samples || j == samples {
          // Far edges: no quad starts here, so nothing takes this colour.
          self.geometry.vertices.push(Vertex { position, color: [0; 4] });
          continue;
        }

        // The quad that starts at this corner has its colour: both its triangles end with this corner, and a triangle takes the colour of its last one. The corners are then shared, although each quad has its own colour.
        let quad = [index(i, j), index(i + 1, j), index(i + 1, j + 1), index(i, j + 1)];
        let mean = quad.iter().map(|corner| heights[*corner]).sum::<f64>() / quad.len() as f64;
        self.geometry.vertices.push(Vertex { position, color: colormap.map(mean, z_range.0, z_range.1).to_array() });
        let quad = quad.map(|corner| first + corner as u32);
        self.geometry.triangles.push([quad[1], quad[2], quad[0]]);
        self.geometry.triangles.push([quad[2], quad[3], quad[0]]);
      }
    }
  }


  /// Vector field: one arrow per (origin, vector) pair, `length_scale` world units per unit of vector, coloured by magnitude with `colormap` between `magnitude_range`.
  pub fn vector_field(&mut self, field: &[(Vec3, Vec3)], length_scale: f64, colormap: Colormap, magnitude_range: (f64, f64)) {
    self.geometry.arrows.reserve(field.len());
    for &(origin, vector) in field {
      let color = colormap.map(norm(vector), magnitude_range.0, magnitude_range.1);
      self.arrow(origin, add(origin, scale(vector, length_scale)), color, SCENE_FIELD_ARROW_WIDTH);
    }
  }
}
