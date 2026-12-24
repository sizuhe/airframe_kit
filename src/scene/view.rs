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

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::overlay::{PdfExport, corner_buttons, format_value, hover_box};
use crate::scene::camera::OrbitCamera;
use crate::scene::gpu::{self, GpuFrame, GpuStatus};
use crate::scene::math::{Vec3, cross, dot, norm, normalize, sub};
use crate::scene::primitives::{Primitive, Scene};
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
fn render_cpu(ui: &Ui, rect: Rect, camera: &OrbitCamera, extent: f64, scene: &Scene) {
  let painter = ui.painter_at(rect);
  let light = camera.toward_camera();
  let project = |point| camera.project(point, rect, extent);

  // (depth, item): larger depth is nearer, so it is painted later.
  let mut shapes: Vec<(f32, CpuItem)> = Vec::with_capacity(scene.primitives.len());

  for primitive in &scene.primitives {
    match *primitive {
      Primitive::Line { start, end, stroke } => {
        if let (Some((a, depth_a)), Some((b, depth_b))) = (project(start), project(end)) {
          shapes.push(((depth_a + depth_b) / 2.0, CpuItem::Shape(Shape::line_segment([a, b], stroke))));
        }
      }
      Primitive::Point { position, radius, color } => {
        if let Some((point, depth)) = project(position) {
          shapes.push((depth, CpuItem::Shape(Shape::circle_filled(point, radius, color))));
        }
      }
      Primitive::Arrow { origin, tip, color, width } => {
        let (Some((a, depth_a)), Some((b, depth_b))) = (project(origin), project(tip)) else {
          continue;
        };
        let depth = (depth_a + depth_b) / 2.0;
        let length = (b - a).length();
        if length < 0.5 {
          continue;
        }

        // Head in screen space: a third of the arrow, at most a few line widths.
        let direction = (b - a) / length;
        let normal = Vec2::new(-direction.y, direction.x);
        let head = (length * 0.35).min(6.0 + (2.5 * width));
        let base = b - (direction * head);
        shapes.push((depth, CpuItem::Shape(Shape::line_segment([a, base], Stroke::new(width, color)))));
        shapes.push((depth, CpuItem::Shape(Shape::convex_polygon(vec![b, base + (normal * head * 0.45), base - (normal * head * 0.45)], color, Stroke::NONE))));
      }
      Primitive::Triangle { ref corners, color } => {
        let (Some((a, depth_a)), Some((b, depth_b)), Some((c, depth_c))) = (project(corners[0]), project(corners[1]), project(corners[2])) else {
          continue;
        };
        let fill = if scene.shading {
          let normal = normalize(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0])));
          let facing = dot(normal, light).abs() as f32;
          darken(color, AMBIENT_LIGHT + ((1.0 - AMBIENT_LIGHT) * facing))
        } else {
          color
        };
        shapes.push(((depth_a + depth_b + depth_c) / 3.0, CpuItem::Triangle([a, b, c], fill)));
      }
      Primitive::Label { .. } => {}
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
fn render_labels(ui: &Ui, rect: Rect, camera: &OrbitCamera, extent: f64, scene: &Scene) {
  let painter = ui.painter_at(rect);

  for primitive in &scene.primitives {
    if let Primitive::Label { position, text, color, size } = primitive
      && let Some((point, _)) = camera.project(*position, rect, extent)
    {
      painter.text(point, Align2::CENTER_CENTER, text, FontId::proportional(*size), *color);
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


/// What is under `pointer`: of the points and arrows within a few pixels and the triangles under it, the one closest to the camera.
fn pick(scene: &Scene, camera: &OrbitCamera, rect: Rect, extent: f64, pointer: Pos2) -> Option<Picked> {
  let project = |point| camera.project(point, rect, extent);
  // Closest so far: depth (larger is closer), title, position, arrow length and mark.
  let mut best: Option<(f32, &'static str, Vec3, Option<f64>, Pos2)> = None;
  let mut consider = |depth: f32, title: &'static str, position: Vec3, length: Option<f64>, mark: Pos2| {
    if best.is_none_or(|(closest, ..)| depth > closest) {
      best = Some((depth, title, position, length, mark));
    }
  };

  for primitive in &scene.primitives {
    match *primitive {
      Primitive::Point { position, radius, .. } => {
        if let Some((at, depth)) = project(position)
          && at.distance(pointer) <= (radius + PICK_DISTANCE)
        {
          consider(depth, "Point", position, None, at);
        }
      }
      Primitive::Arrow { origin, tip, width, .. } => {
        if let (Some((a, depth_a)), Some((b, depth_b))) = (project(origin), project(tip))
          && segment_distance(pointer, a, b) <= ((width / 2.0) + PICK_DISTANCE)
        {
          consider((depth_a + depth_b) / 2.0, "Arrow", origin, Some(norm(sub(tip, origin))), a);
        }
      }
      Primitive::Triangle { ref corners, .. } => {
        let (Some((a, depth_a)), Some((b, depth_b)), Some((c, depth_c))) = (project(corners[0]), project(corners[1]), project(corners[2])) else {
          continue;
        };
        if let Some(weights) = barycentric(pointer, [a, b, c])
          && weights.iter().all(|weight| *weight >= 0.0)
        {
          // Screen-space weights: close enough for the small triangles of a surface.
          let depth = (weights[0] * depth_a) + (weights[1] * depth_b) + (weights[2] * depth_c);
          let position = [0, 1, 2].map(|axis| weights.iter().zip(corners).map(|(weight, corner)| f64::from(*weight) * corner[axis]).sum());
          consider(depth, "Surface", position, None, pointer);
        }
      }
      Primitive::Line { .. } | Primitive::Label { .. } => {}
    }
  }

  best.map(|(_, title, position, length, mark)| Picked { title, position, length, mark })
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
  /// GPU when it works (OpenGL backend, GLSL 1.40 / ES 3.00, depth buffer), otherwise CPU.
  #[default]
  Auto,
  /// GPU only; still falls back to the CPU if the GPU renderer failed.
  Gpu,
  /// CPU only (egui shapes).
  Cpu,
}


/// What a view remembers between frames: the last scene and its key, and how long it has waited for the GPU.
#[derive(Clone, Default)]
struct ViewMemory {
  /// Cache key of the stored scene (`None` = rebuilt every frame).
  key: Option<u64>,
  scene: Option<Arc<Scene>>,
  /// GPU vertices of `scene`, built on first GPU use.
  vertices: Option<Arc<Vec<f32>>>,
  /// Increases every time the scene is rebuilt; the GPU re-uploads when it changes.
  version: u64,
  /// Frames drawn while the GPU status was still unknown.
  pending_frames: u32,
}


/// Makes the lines (name, value) of the hover box from the position under the pointer: see [`Scene3D::hover_lines`].
type HoverLines<'a> = Box<dyn FnOnce(Vec3) -> Vec<(String, String)> + 'a>;


/// Interactive 3D view: left-drag rotates, right-drag / middle-drag / Shift+drag moves, scroll zooms, double-click resets the camera. Hovering shows what is under the pointer; ⓘ and PDF buttons appear in the bottom-right corner.
#[must_use = "call `.show(ui, |scene| ...)`"]
pub struct Scene3D<'a> {
  camera: &'a mut OrbitCamera,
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
  pub fn new(camera: &'a mut OrbitCamera) -> Self {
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


  /// Rebuilds the scene only when `key` changes (e.g. a hash of the inputs, or a simulation step counter). Without it the scene is rebuilt every frame, which is right for animations.
  pub fn cache_key(mut self, key: impl Hash) -> Self {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    self.cache_key = Some(hasher.finish());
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
    let camera = self.camera;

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
    let view_id = ui.make_persistent_id(self.id_salt.unwrap_or(egui::IdSalt::new("airframe_scene3d")));
    // While the PDF screenshot is taken, the view is drawn without the hover box and buttons.
    let mut export = PdfExport::load(ui, view_id, "scene.pdf");
    let capturing = export.capturing;
    let mut memory: ViewMemory = ui.data(|data| data.get_temp(view_id)).unwrap_or_default();
    let dark_mode = ui.visuals().dark_mode;
    // The theme is baked into the scene's colours, so a theme change also rebuilds it.
    let key = self.cache_key.map(|key| key ^ u64::from(dark_mode));
    if key.is_none() || key != memory.key || memory.scene.is_none() {
      let mut scene = Scene::new(palette(ui));
      build(&mut scene);
      memory.scene = Some(Arc::new(scene));
      memory.vertices = None;
      memory.version = memory.version.wrapping_add(1);
      memory.key = key;
    }
    let scene = memory.scene.clone().expect("the scene was just built");

    // ---------- RENDERER ----------
    let state = gpu::shared_state(ui.ctx());
    let mut status = state.lock().map(|state| state.status.clone()).unwrap_or(GpuStatus::Failed("lock".into()));
    if status == GpuStatus::Unknown && memory.pending_frames >= gpu::MAX_PENDING_FRAMES {
      // The paint callback never ran: not an OpenGL backend.
      status = GpuStatus::Failed("the GPU callback did not run (not an OpenGL backend)".into());
      if let Ok(mut state) = state.lock() {
        state.status = status.clone();
      }
    }
    let use_gpu = self.renderer != Renderer::Cpu && !matches!(status, GpuStatus::Failed(_));

    // ---------- DRAWING ----------
    if let Some(color) = self.background {
      ui.painter().rect_filled(rect, 0.0, color);
    }
    if use_gpu {
      let vertices = memory.vertices.get_or_insert_with(|| Arc::new(gpu::build_vertices(&scene))).clone();
      let frame = GpuFrame { vertices, version: memory.version, camera: *camera, extent: self.extent, shading: scene.shading };
      ui.painter().add(gpu::paint_callback(rect, view_id, frame, state, ui.ctx().clone()));
      if status == GpuStatus::Unknown {
        memory.pending_frames += 1;
        ui.ctx().request_repaint();
      }
    } else {
      render_cpu(ui, rect, camera, self.extent, &scene);
    }
    render_labels(ui, rect, camera, self.extent, &scene);
    if self.gizmo {
      axis_gizmo(ui, rect, camera);
    }

    // ---------- OVERLAYS ----------
    // What is under the pointer, while the view is not being turned or moved.
    if !capturing
      && !response.dragged()
      && let Some(pointer) = response.hover_pos()
      && let Some(picked) = pick(&scene, camera, rect, self.extent, pointer)
    {
      let lines = match self.hover_lines {
        Some(hover_lines) => hover_lines(picked.position),
        None => picked.lines(&self.axis_labels),
      };
      ui.painter_at(rect).circle_stroke(picked.mark, PICK_RING, Stroke::new(1.5, palette(ui).text_strong));
      hover_box(ui, rect, pointer, Some(picked.title), &lines);
    }
    let buttons = !capturing && ui.rect_contains_pointer(rect);
    corner_buttons(ui, view_id, rect, buttons, self.help.then_some(HELP.as_slice()), self.export.then_some(&mut export), rect);
    export.store(ui, view_id);

    ui.data_mut(|data| data.insert_temp(view_id, memory));
    response
  }
}
