//! [`Scene3D`]: interactive 3D view. Handles the mouse (rotate, pan, zoom, reset), asks the app for a [`Scene`] and draws it.
//!
//! Like the charts, it shows what is under the pointer (a point, an arrow or a surface, with its coordinates, or the lines the app gives with [`Scene3D::hover_lines`]) and, while the pointer is over it, an ⓘ button listing the mouse controls and a PDF button that saves the view as it is on screen. `.help(false)` and `.export(false)` remove them.
//!
//! Two renderers draw the same [`Scene`] (see [`Renderer`]):
//! * **GPU** (default when available): OpenGL shaders project the scene and a depth buffer sorts it (see [`super::gpu`]). Correct overlap, anti-aliased lines, and very little CPU work.
//! * **CPU** (fallback): every primitive is projected, sorted from far to near and painted with egui shapes, neighbouring triangles as one mesh (painter's algorithm). Works everywhere; intersecting triangles can be sorted wrongly, and the cost grows with the number of primitives.
//!
//! With [`Scene3D::cache_key`] the scene is only rebuilt (and re-uploaded to the GPU) when the key changes, so turning the camera around a static scene is nearly free.



use eframe::egui;
use egui::{Align2, Color32, FontId, Mesh, PointerButton, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

use std::hash::Hash;
use std::sync::Arc;

use crate::overlay::{PdfExport, corner_buttons, format_value, hover_box};
use crate::scene::camera::OrbitCamera;
use crate::scene::gpu::{self, GpuFrame, GpuView};
use crate::scene::math::{Vec3, cross, dot, norm, normalize, sub};
use crate::scene::primitives::{Block, Layer, Scene, double, hash_of};
use crate::theme::{darken, palette};





// ==================== CONSTANTS ====================
/// Camera rotation per pixel of mouse drag \[rad/px\].
const ROTATE_SPEED: f64 = 0.008;

/// Zoom change per pixel of scroll.
const ZOOM_SPEED: f64 = 0.0015;

/// Darkest flat shading of a triangle seen edge-on (1 = facing the camera).
const AMBIENT_LIGHT: f32 = 0.35;

/// Length of the axis gizmo arms and distance of its centre from the corner \[px\].
const GIZMO_LENGTH: f32 = 22.0;
const GIZMO_OFFSET: f32 = 36.0;

/// How far from a point or an arrow the pointer may be for the hover box to show it \[px\]; radius of the ring that marks it.
const PICK_DISTANCE: f32 = 6.0;
const PICK_RING: f32 = 4.0;

/// Margin of the search for triangles under the pointer, only for rounding \[px\].
const ROUNDING_MARGIN: f32 = 0.5;

/// Controls listed by the help button.
const HELP: [(&str, &str); 5] = [
  ("Left drag", "turn the view"),
  ("Right or middle drag", "move the view"),
  ("Shift + left drag", "move the view"),
  ("Scroll", "zoom"),
  ("Double click", "reset the view"),
];



// ==================== FUNCTIONS ====================
/// CPU renderer: projects and sorts the scene, then paints it into `rect`.
fn render_cpu(ui: &Ui, rect: Rect, camera: &OrbitCamera, extent: f64, layers: &[Layer]) {
  let painter = ui.painter_at(rect);
  let light = camera.toward_camera();
  let projector = camera.projector(rect, extent);
  let project = |point: [f32; 3]| projector.project(double(point));
  let color_of = |[r, g, b, a]: [u8; 4]| Color32::from_rgba_premultiplied(r, g, b, a);

  // (depth, item): larger depth is nearer, so it is painted later.
  let mut shapes: Vec<(f32, CpuItem)> = Vec::new();

  for layer in layers {
    let geometry = &layer.geometry;

    // Corners shared by several triangles are projected once.
    let projected: Vec<Option<(Pos2, f32)>> = geometry.vertices.iter().map(|vertex| project(vertex.position)).collect();
    for triangle in &geometry.triangles {
      let [Some((a, depth_a)), Some((b, depth_b)), Some((c, depth_c))] = triangle.map(|index| projected[index as usize]) else {
        continue;
      };
      let color = color_of(geometry.vertices[triangle[2] as usize].color);
      let fill = if geometry.flat {
        color
      } else {
        let corners = geometry.corners(triangle).map(double);
        let normal = normalize(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
        let facing = dot(normal, light).abs() as f32;
        darken(color, AMBIENT_LIGHT + ((1.0 - AMBIENT_LIGHT) * facing))
      };
      shapes.push(((depth_a + depth_b + depth_c) / 3.0, CpuItem::Triangle([a, b, c], fill)));
    }

    for line in &geometry.lines {
      if let (Some((a, depth_a)), Some((b, depth_b))) = (project(line.start), project(line.end)) {
        shapes.push(((depth_a + depth_b) / 2.0, CpuItem::Shape(Shape::line_segment([a, b], Stroke::new(line.width, color_of(line.color))))));
      }
    }

    for dot in &geometry.dots {
      if let Some((point, depth)) = project(dot.position) {
        shapes.push((depth, CpuItem::Shape(Shape::circle_filled(point, dot.radius, color_of(dot.color)))));
      }
    }

    for arrow in &geometry.arrows {
      let (Some((a, depth_a)), Some((b, depth_b))) = (project(arrow.start), project(arrow.end)) else {
        continue;
      };
      let depth = (depth_a + depth_b) / 2.0;
      let length = (b - a).length();
      if length < 0.5 {
        continue;
      }

      // Head in screen space: a third of the arrow, at most a few line widths.
      let color = color_of(arrow.color);
      let direction = (b - a) / length;
      let normal = Vec2::new(-direction.y, direction.x);
      let head = (length * 0.35).min(6.0 + (2.5 * arrow.width));
      let base = b - (direction * head);
      shapes.push((depth, CpuItem::Shape(Shape::line_segment([a, base], Stroke::new(arrow.width, color)))));
      shapes.push((depth, CpuItem::Shape(Shape::convex_polygon(vec![b, base + (normal * head * 0.45), base - (normal * head * 0.45)], color, Stroke::NONE))));
    }
  }

  // Unstable sort: in place, without the scratch copy of every shape a stable sort makes. Equal depths need no order.
  shapes.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

  // Consecutive triangles go into one mesh: egui copies its vertices instead of tessellating an anti-aliased outline per triangle, and shared edges show no seams (like the GPU renderer).
  let mut mesh = Mesh::default();
  for (_, item) in shapes {
    match item {
      CpuItem::Triangle(corners, color) => {
        let first = mesh.vertices.len() as u32;
        for corner in corners {
          mesh.colored_vertex(corner, color);
        }
        mesh.add_triangle(first, first + 1, first + 2);
      }
      CpuItem::Shape(shape) => {
        if !mesh.is_empty() {
          painter.add(std::mem::take(&mut mesh));
        }
        painter.add(shape);
      }
    }
  }
  if !mesh.is_empty() {
    painter.add(mesh);
  }
}


/// Text labels of the scene, painted on top by egui (both renderers).
fn render_labels(ui: &Ui, rect: Rect, camera: &OrbitCamera, extent: f64, layers: &[Layer]) {
  let painter = ui.painter_at(rect);
  let projector = camera.projector(rect, extent);

  for label in layers.iter().flat_map(|layer| &layer.geometry.labels) {
    if let Some((point, _)) = projector.project(label.position) {
      painter.text(point, Align2::CENTER_CENTER, &label.text, FontId::proportional(label.size), label.color);
    }
  }
}


/// Small X / Y / Z cross in the bottom-left corner showing how the view is turned.
fn axis_gizmo(ui: &Ui, rect: Rect, camera: &OrbitCamera) {
  let colors = palette(ui);
  let painter = ui.painter_at(rect);
  let center = Pos2::new(rect.left() + GIZMO_OFFSET, rect.bottom() - GIZMO_OFFSET);
  let (right, up) = camera.screen_axes();
  let toward = camera.toward_camera();

  let mut arms: Vec<(f64, usize)> = (0..3).map(|axis| (toward[axis], axis)).collect();
  arms.sort_by(|a, b| a.0.total_cmp(&b.0));    // Back arms first, so front ones cover them.

  for (_, axis) in arms {
    let end = center + (Vec2::new(right[axis] as f32, -(up[axis] as f32)) * GIZMO_LENGTH);
    let color = colors.series(axis);
    painter.line_segment([center, end], Stroke::new(2.0, color));
    painter.text(end + ((end - center) * 0.25), Align2::CENTER_CENTER, ["x", "y", "z"][axis], FontId::proportional(11.0), color);
  }
}



/// Distance from `point` to the segment from `a` to `b` \[px\].
fn segment_distance(point: Pos2, a: Pos2, b: Pos2) -> f32 {
  let along = b - a;
  let fraction = if along.length_sq() > 0.0 {
    ((point - a).dot(along) / along.length_sq()).clamp(0.0, 1.0)
  } else {
    0.0
  };
  point.distance(a + (along * fraction))
}


/// Weights of `point` relative to the screen triangle `corners` (all of them ≥ 0 inside it); `None` for a triangle seen edge-on.
fn barycentric(point: Pos2, [a, b, c]: [Pos2; 3]) -> Option<[f32; 3]> {
  let (ab, ac, ap) = (b - a, c - a, point - a);
  let area = (ab.x * ac.y) - (ac.x * ab.y);
  if area.abs() < f32::EPSILON {
    return None;
  }
  let weight_b = ((ap.x * ac.y) - (ac.x * ap.y)) / area;
  let weight_c = ((ab.x * ap.y) - (ap.x * ab.y)) / area;
  Some([1.0 - weight_b - weight_c, weight_b, weight_c])
}


/// What is under `pointer`: of the points and arrows within a few pixels and the triangles under it, the one closest to the camera. Elements are looked at in blocks, and only in those the line of sight passes through.
fn pick(layers: &[Layer], camera: &OrbitCamera, rect: Rect, extent: f64, pointer: Pos2) -> Option<Picked> {
  let projector = camera.projector(rect, extent);
  let project = |point: [f32; 3]| projector.project(double(point));
  let sees = |block: &&Block, margin: f32| projector.sees_box(pointer, block.min, block.max, f64::from(margin));
  // Closest so far, with its depth (larger is closer).
  let mut best: Option<(f32, Picked)> = None;
  let mut consider = |depth: f32, title: &'static str, position: Vec3, length: Option<f64>, mark: Pos2| {
    if best.as_ref().is_none_or(|(closest, _)| depth > *closest) {
      best = Some((depth, Picked { title, position, length, mark }));
    }
  };

  for layer in layers {
    let geometry = &layer.geometry;
    let blocks = geometry.blocks();

    // The margins of the blocks are for their thickest element.
    let radius = geometry.dots.iter().map(|dot| dot.radius).fold(0.0, f32::max);
    for block in blocks.dots.iter().filter(|block| sees(block, radius + PICK_DISTANCE)) {
      for dot in &geometry.dots[block.start..block.end] {
        if let Some((at, depth)) = project(dot.position)
          && at.distance(pointer) <= (dot.radius + PICK_DISTANCE)
        {
          consider(depth, "Point", double(dot.position), None, at);
        }
      }
    }

    let width = geometry.arrows.iter().map(|arrow| arrow.width).fold(0.0, f32::max);
    for block in blocks.arrows.iter().filter(|block| sees(block, (width / 2.0) + PICK_DISTANCE)) {
      for arrow in &geometry.arrows[block.start..block.end] {
        if let (Some((a, depth_a)), Some((b, depth_b))) = (project(arrow.start), project(arrow.end))
          && segment_distance(pointer, a, b) <= ((arrow.width / 2.0) + PICK_DISTANCE)
        {
          let (origin, tip) = (double(arrow.start), double(arrow.end));
          consider((depth_a + depth_b) / 2.0, "Arrow", origin, Some(norm(sub(tip, origin))), a);
        }
      }
    }

    for block in blocks.triangles.iter().filter(|block| sees(block, ROUNDING_MARGIN)) {
      for triangle in &geometry.triangles[block.start..block.end] {
        let corners = geometry.corners(triangle);
        let [Some((a, depth_a)), Some((b, depth_b)), Some((c, depth_c))] = corners.map(project) else {
          continue;
        };
        if let Some(weights) = barycentric(pointer, [a, b, c])
          && weights.iter().all(|weight| *weight >= 0.0)
        {
          // Screen-space weights: close enough for the small triangles of a surface.
          let depth = (weights[0] * depth_a) + (weights[1] * depth_b) + (weights[2] * depth_c);
          let position = [0, 1, 2].map(|axis| weights.iter().zip(&corners).map(|(weight, corner)| f64::from(*weight) * f64::from(corner[axis])).sum());
          consider(depth, "Surface", position, None, pointer);
        }
      }
    }
  }

  best.map(|(_, picked)| picked)
}



// ==================== STRUCTS ====================
/// What is under the pointer: its kind (the hover box title), its position in world coordinates (a point, an arrow's origin or the spot on a surface), an arrow's length, and where to mark it on screen.
struct Picked {
  title: &'static str,
  position: Vec3,
  length: Option<f64>,
  mark: Pos2,
}


impl Picked {
  /// Default lines of the hover box: the coordinates named by `labels`, and an arrow's length.
  fn lines(&self, labels: &[String; 3]) -> Vec<(String, String)> {
    let mut lines: Vec<(String, String)> = labels.iter().zip(self.position).map(|(label, value)| (label.clone(), format_value(value))).collect();
    if let Some(length) = self.length {
      lines.push(("length".to_owned(), format_value(length)));
    }
    lines
  }
}


/// What the CPU renderer paints: an egui shape, or a triangle that joins its neighbours in one mesh.
enum CpuItem {
  Shape(Shape),
  Triangle([Pos2; 3], Color32),
}


/// Which renderer a [`Scene3D`] uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Renderer {
  /// GPU when it works (OpenGL 3.3 / ES 3.0 backend, depth buffer), otherwise CPU.
  #[default]
  Auto,
  /// GPU only; still falls back to the CPU if the GPU renderer failed.
  Gpu,
  /// CPU only (egui shapes).
  Cpu,
}


/// What a view remembers between frames: the last scene and its key.
#[derive(Clone, Default)]
struct ViewMemory {
  /// Cache key of the stored scene (`None` = rebuilt every frame).
  key: Option<u64>,
  /// The scene; empty before the first frame.
  layers: Arc<Vec<Layer>>,
}


/// Where the camera of a view lives.
enum ViewCamera<'a> {
  /// In the app's state.
  App(&'a mut OrbitCamera),
  /// In egui's memory, starting as this one.
  Remembered(OrbitCamera),
}


/// Makes the lines (name, value) of the hover box from the position under the pointer: see [`Scene3D::hover_lines`].
type HoverLines<'a> = Box<dyn FnOnce(Vec3) -> Vec<(String, String)> + 'a>;


/// Interactive 3D view: left-drag rotates, right-drag / middle-drag / Shift+drag moves, scroll zooms, double-click resets the camera. Hovering shows what is under the pointer; ⓘ and PDF buttons appear in the bottom-right corner.
#[must_use = "call `.show(ui, |scene| ...)`"]
pub struct Scene3D<'a> {
  camera: ViewCamera<'a>,
  extent: f64,
  height: Option<f32>,
  gizmo: bool,
  background: Option<Color32>,
  renderer: Renderer,
  cache_key: Option<u64>,
  id_salt: Option<egui::IdSalt>,
  axis_labels: [String; 3],
  /// Lines of the hover box from the position under the pointer, in place of the default ones.
  hover_lines: Option<HoverLines<'a>>,
  help: bool,
  export: bool,
}


impl<'a> Scene3D<'a> {
  /// View whose camera is part of the app's state, so the app can read and move it. Give several views in the same parent an [`Scene3D::id_salt`] each.
  pub fn new(camera: &'a mut OrbitCamera) -> Self {
    Self::with_camera(ViewCamera::App(camera))
  }


  /// View that remembers its own camera, starting at `home`; a double click returns there. `id_salt` must be unique among the views of the same parent.
  pub fn remembered(id_salt: impl egui::AsIdSalt, home: OrbitCamera) -> Self {
    Self::with_camera(ViewCamera::Remembered(home)).id_salt(id_salt)
  }


  fn with_camera(camera: ViewCamera<'a>) -> Self {
    Scene3D {
      camera,
      extent: 1.0,
      height: None,
      gizmo: true,
      background: None,
      renderer: Renderer::Auto,
      cache_key: None,
      id_salt: None,
      axis_labels: ["x", "y", "z"].map(str::to_owned),
      hover_lines: None,
      help: true,
      export: true,
    }
  }


  /// Chooses the renderer; [`Renderer::Auto`] by default.
  pub fn renderer(mut self, renderer: Renderer) -> Self {
    self.renderer = renderer;
    self
  }


  /// Rebuilds the scene only when `key` changes (e.g. a hash of the inputs, or a simulation step counter), the light / dark mode or the theme. Without it the scene is rebuilt every frame, which is right for animations; keep the still parts of one in a [`Scene::layer`].
  pub fn cache_key(mut self, key: impl Hash) -> Self {
    self.cache_key = Some(hash_of(key));
    self
  }


  /// Identity of the view, for its cache and GPU buffer. Needed when several views share a parent.
  pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
    self.id_salt = Some(egui::IdSalt::new(id_salt));
    self
  }


  /// Half-size of the scene \[world units\]: at zoom 1 a sphere of this radius around the target fills the view.
  pub fn extent(mut self, extent: f64) -> Self {
    self.extent = extent.max(f64::EPSILON);
    self
  }


  /// View height \[px\]; the remaining space by default.
  pub fn height(mut self, height: f32) -> Self {
    self.height = Some(height);
    self
  }


  /// Hides the axis gizmo in the corner.
  pub fn without_gizmo(mut self) -> Self {
    self.gizmo = false;
    self
  }


  /// Names of the axes in the hover box, with their unit, e.g. `["x [mm]", "y [mm]", "z [mm]"]`.
  pub fn axis_labels(mut self, labels: [&str; 3]) -> Self {
    self.axis_labels = labels.map(str::to_owned);
    self
  }


  /// Lines of the hover box (name, value), made from the position under the pointer in world coordinates: a point, an arrow's origin or the spot on a surface. They replace the coordinates and an arrow's length, so the app can show its own units and values there, e.g. a field calculated at that position. Called only on frames where something is under the pointer.
  pub fn hover_lines(mut self, lines: impl FnOnce(Vec3) -> Vec<(String, String)> + 'a) -> Self {
    self.hover_lines = Some(Box::new(lines));
    self
  }


  /// Shows or hides the ⓘ button that lists the mouse controls (shown by default).
  pub fn help(mut self, help: bool) -> Self {
    self.help = help;
    self
  }


  /// Shows or hides the PDF button that saves the view as it is on screen (shown by default).
  pub fn export(mut self, export: bool) -> Self {
    self.export = export;
    self
  }


  /// Fills the view with a colour (transparent by default, showing what is behind).
  pub fn background(mut self, color: Color32) -> Self {
    self.background = Some(color);
    self
  }


  /// Handles the mouse, asks `build` for the scene (every frame, or when the cache key changed) and draws it.
  pub fn show(self, ui: &mut Ui, build: impl FnOnce(&mut Scene)) -> Response {
    let size = Vec2::new(ui.available_width(), self.height.unwrap_or(ui.available_height()));
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let view_id = ui.make_persistent_id(self.id_salt.unwrap_or(egui::IdSalt::new("airframe_scene3d")));
    let camera_id = view_id.with("camera");
    let mut remembered;
    let (camera, remember) = match self.camera {
      ViewCamera::App(camera) => (camera, false),
      ViewCamera::Remembered(home) => {
        remembered = ui.data(|data| data.get_temp(camera_id)).unwrap_or(home);
        (&mut remembered, true)
      }
    };

    // Two views with the same id would rebuild each other's scene in every frame: egui then shows a warning in debug builds.
    ui.ctx().check_for_id_clash(view_id, rect, "Scene3D");

    // Scrolled out of sight, or no room: nothing to draw. The scene is kept.
    if !ui.is_rect_visible(rect) {
      return response;
    }

    // ---------- CAMERA CONTROL ----------
    let drag = response.drag_delta();
    let shift = ui.input(|input| input.modifiers.shift);
    let moving = response.dragged_by(PointerButton::Secondary) || response.dragged_by(PointerButton::Middle) || (shift && response.dragged_by(PointerButton::Primary));

    if moving {
      let pixels_per_unit = camera.pixels_per_unit(rect, self.extent);
      camera.pan(drag.x as f64, drag.y as f64, pixels_per_unit);
    } else if response.dragged_by(PointerButton::Primary) {
      camera.rotate(-(drag.x as f64) * ROTATE_SPEED, (drag.y as f64) * ROTATE_SPEED);
    }
    if response.hovered() {
      let scroll = ui.input(|input| input.smooth_scroll_delta.y) as f64;
      camera.zoom_by((scroll * ZOOM_SPEED).exp());
    }
    if response.double_clicked() {
      camera.reset();
    }

    // ---------- SCENE ----------
    // While the PDF screenshot is taken, the view is drawn without the hover box and buttons.
    let mut export = PdfExport::load(ui, view_id, "scene.pdf");
    let capturing = export.capturing;
    let mut memory: ViewMemory = ui.data_mut(|data| data.remove_temp(view_id)).unwrap_or_default();
    // The theme is baked into the scene's colours, so a change of theme or mode also rebuilds it.
    let palette = palette(ui);
    let key = self.cache_key.map(|key| hash_of((key, palette)));
    if key.is_none() || key != memory.key || memory.layers.is_empty() {
      // The last frame is drawn by now, so its layers and its memory can usually be taken over instead of copied.
      let mut scene = Scene::new(palette, Arc::unwrap_or_clone(memory.layers));
      build(&mut scene);
      memory.layers = Arc::new(scene.finish());
      memory.key = key;
    }
    let layers = memory.layers.clone();

    // ---------- DRAWING ----------
    if let Some(color) = self.background {
      ui.painter().rect_filled(rect, 0.0, color);
    }
    if self.renderer != Renderer::Cpu && gpu::usable(ui.ctx(), rect) {
      let frame = GpuFrame { layers: layers.clone(), view: GpuView::orbit(camera, rect, self.extent) };
      ui.painter().add(gpu::paint_callback(rect, view_id, frame, gpu::shared_state(ui.ctx()), ui.ctx().clone()));
    } else {
      render_cpu(ui, rect, camera, self.extent, &layers);
    }
    render_labels(ui, rect, camera, self.extent, &layers);
    if self.gizmo {
      axis_gizmo(ui, rect, camera);
    }

    // ---------- OVERLAYS ----------
    // What is under the pointer, while the view is not being turned or moved.
    if !capturing
      && !response.dragged()
      && let Some(pointer) = response.hover_pos()
      && let Some(picked) = pick(&layers, camera, rect, self.extent, pointer)
    {
      let lines = match self.hover_lines {
        Some(hover_lines) => hover_lines(picked.position),
        None => picked.lines(&self.axis_labels),
      };
      ui.painter_at(rect).circle_stroke(picked.mark, PICK_RING, Stroke::new(1.5, palette.text_strong));
      hover_box(ui, rect, pointer, Some(picked.title), &lines);
    }
    let buttons = !capturing && ui.rect_contains_pointer(rect);
    corner_buttons(ui, view_id, rect, buttons, self.help.then_some(HELP.as_slice()), self.export.then_some(&mut export), rect);
    export.store(ui, view_id);

    ui.data_mut(|data| data.insert_temp(view_id, memory));
    if remember {
      let camera = *camera;
      ui.data_mut(|data| data.insert_temp(camera_id, camera));
    }
    response
  }
}
