//! GPU renderer of a [`Scene`](crate::Scene), and of the big series of a [`Chart2D`](crate::Chart2D) (OpenGL through egui_glow): projection, depth testing, shading and anti-aliased lines run on the graphics card. The scene is stored as the GPU reads it, so the CPU only copies it there.
//!
//! Each layer of a scene (and what is not in a layer) has its own buffers, uploaded only when its version changes. The camera only changes uniforms, so turning a scene that did not change costs almost nothing.
//!
//! | Program | Draws | Buffers |
//! |:--|:--|:--|
//! | Mesh | triangles, with the angle of each one calculated per pixel from its position | corners (16 bytes each) and three indices per triangle |
//! | Sprite | lines, points and arrow heads, as flat shapes facing the screen | one instance per element (20 to 32 bytes); the shader makes the corners |
//!
//! Buffers of layers that are no longer in their scene are deleted at once, those of a view that has not been drawn for some seconds the next time another view is (they are uploaded again if it comes back).



use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use eframe::egui;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Id, Rect};

use crate::scene::camera::OrbitCamera;
use crate::scene::primitives::{Dot, Geometry, Layer, Segment, Vertex};
use crate::utils::constants::{
  GPU_COVERAGE_MIN, GPU_DEPTH_RANGE, GPU_HEAD_CORNERS, GPU_IDLE_TIME, GPU_MAX_PENDING_FRAMES, GPU_NEAR_FRACTION, GPU_QUAD_CORNERS, GPU_SHAPE_DOT, GPU_SHAPE_HEAD, GPU_SHAPE_LINE,
  SCENE_AMBIENT_LIGHT, SCENE_ARROW_HEAD_BASE, SCENE_ARROW_HEAD_FRACTION, SCENE_ARROW_HEAD_HALF_WIDTH, SCENE_ARROW_HEAD_WIDTHS,
};





// ==================== SHADERS ====================
/// Start of both vertex shaders: the camera.
const PROJECTION_SHADER: &str = r#"
uniform vec3 u_target;
uniform mat3 u_rotation;       // Rows: screen right, screen up, towards the camera.
uniform vec2 u_pixels_per_unit; // At the target, in points.
uniform float u_distance;      // Camera distance in world units; 0 = orthographic.
uniform vec2 u_half_size;      // Half the view size, in points.
uniform vec2 u_depth;          // Nearest and farthest distance from the camera; orthographic: unused and half the range.

vec3 to_view(vec3 point) {
  return u_rotation * (point - u_target);
}

// Same projection as OrbitCamera::project, as a clip-space position (perspective in w).
vec4 project(vec3 view) {
  if (u_distance <= 0.0) {
    return vec4(view.xy * u_pixels_per_unit / u_half_size, clamp(-view.z / u_depth.y, -1.0, 1.0), 1.0);
  }
  float w = u_distance - view.z;
  vec2 xy = view.xy * u_pixels_per_unit * u_distance / u_half_size;
  // Depth that changes in a straight line across the screen, as the GPU interpolates it: large triangles then cross where they should.
  float z = ((w * (u_depth.y + u_depth.x)) - (2.0 * u_depth.x * u_depth.y)) / (u_depth.y - u_depth.x);
  return vec4(xy, min(z, w), w);
}
"#;

const MESH_VERTEX_SHADER: &str = r#"
in vec3 a_position;
in vec4 a_color;

out vec3 v_view;
flat out vec4 v_color;    // From the last corner of the triangle.

void main() {
  v_view = to_view(a_position);
  v_color = a_color;
  gl_Position = project(v_view);
}
"#;

const MESH_FRAGMENT_SHADER: &str = r#"
in vec3 v_view;
flat in vec4 v_color;

uniform float u_ambient;    // Brightness of a triangle seen edge-on; 1 turns the shading off.

out vec4 f_color;

void main() {
  // The light is at the camera: how much the triangle faces it is the z of its normal, from how its position changes between pixels.
  vec3 normal = cross(dFdx(v_view), dFdy(v_view));
  float size = length(normal);
  float facing = size > 0.0 ? abs(normal.z) / size : 1.0;
  f_color = vec4(v_color.rgb * (u_ambient + ((1.0 - u_ambient) * facing)), v_color.a);
}
"#;

const SPRITE_VERTEX_SHADER: &str = r#"
in vec3 a_start;
in vec3 a_end;
in vec4 a_color;
in float a_width;

uniform int u_shape;       // SHAPE_LINE, SHAPE_DOT or SHAPE_HEAD.
uniform float u_pixels_per_point;

out vec4 v_color;
out vec2 v_local;
out float v_size;

// Line: (which end 0 / 1, side -1 / +1). Dot: corner. Head: (along, across) in head lengths.
const vec2 LINE[6] = vec2[6](vec2(0.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(0.0, -1.0), vec2(1.0, 1.0), vec2(0.0, 1.0));
const vec2 DOT[6] = vec2[6](vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
const vec2 HEAD[3] = vec2[3](vec2(0.0, 0.0), vec2(-1.0, HEAD_HALF_WIDTH), vec2(-1.0, -HEAD_HALF_WIDTH));

void main() {
  float width = a_width * u_pixels_per_point;
  v_color = a_color;
  v_local = vec2(0.0);
  v_size = 0.0;

  vec4 clip_a = project(to_view(a_start));
  vec4 clip_b = u_shape == SHAPE_DOT ? clip_a : project(to_view(a_end));
  if (clip_a.w <= 1e-4 || clip_b.w <= 1e-4) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);    // Behind the camera: outside the view.
    return;
  }
  vec3 ndc_a = clip_a.xyz / clip_a.w;
  vec3 ndc_b = clip_b.xyz / clip_b.w;
  vec2 half_px = u_half_size * u_pixels_per_point;
  vec2 pixel_a = ndc_a.xy * half_px;
  vec2 pixel_b = ndc_b.xy * half_px;

  if (u_shape == SHAPE_DOT) {
    vec2 corner = DOT[gl_VertexID];
    float radius = width + 1.0;
    v_local = corner * radius;
    v_size = width;
    gl_Position = vec4((pixel_a + (corner * radius)) / half_px, ndc_a.z, 1.0);
    return;
  }

  vec2 delta = pixel_b - pixel_a;
  float len = length(delta);
  vec2 dir = len > 1e-4 ? delta / len : vec2(1.0, 0.0);
  vec2 normal = vec2(-dir.y, dir.x);

  if (u_shape == SHAPE_LINE) {
    vec2 corner = LINE[gl_VertexID];
    float half_width = (width * 0.5) + 1.0;    // One extra pixel for the anti-aliased edge.
    vec3 end = corner.x < 0.5 ? ndc_a : ndc_b;
    v_local = vec2(corner.y * half_width, 0.0);
    v_size = width * 0.5;
    gl_Position = vec4(((end.xy * half_px) + (normal * corner.y * half_width)) / half_px, end.z, 1.0);
    return;
  }

  // Arrow head: a fraction of the arrow, at most a few line widths, like the CPU renderer.
  vec2 corner = HEAD[gl_VertexID];
  float head = min(len * HEAD_FRACTION, (HEAD_BASE * u_pixels_per_point) + (HEAD_WIDTHS * width));
  vec2 pixel = pixel_b + (dir * corner.x * head) + (normal * corner.y * head);
  gl_Position = vec4(pixel / half_px, ndc_b.z, 1.0);
}
"#;

const SPRITE_FRAGMENT_SHADER: &str = r#"
in vec4 v_color;
in vec2 v_local;
in float v_size;

uniform int u_shape;

out vec4 f_color;

void main() {
  // Coverage of the pixel by the line or dot: 1 inside, falling to 0 over one pixel at the edge.
  float coverage = u_shape == SHAPE_HEAD ? 1.0 : clamp(v_size + 0.5 - length(v_local), 0.0, 1.0);
  if (coverage <= COVERAGE_MIN) {
    discard;
  }
  f_color = v_color * coverage;    // Premultiplied alpha, like egui.
}
"#;



// ==================== FUNCTIONS ====================
/// GLSL constants that the shaders share with the Rust code, from `utils::constants`, so both renderers and both sides of the sprite program stay in step. Floats are written with `{:?}`, which always has a decimal point or an exponent.
fn shader_constants() -> String {
  format!(
    "const int SHAPE_LINE = {GPU_SHAPE_LINE};\n\
     const int SHAPE_DOT = {GPU_SHAPE_DOT};\n\
     const int SHAPE_HEAD = {GPU_SHAPE_HEAD};\n\
     const float HEAD_FRACTION = {SCENE_ARROW_HEAD_FRACTION:?};\n\
     const float HEAD_BASE = {SCENE_ARROW_HEAD_BASE:?};\n\
     const float HEAD_WIDTHS = {SCENE_ARROW_HEAD_WIDTHS:?};\n\
     const float HEAD_HALF_WIDTH = {SCENE_ARROW_HEAD_HALF_WIDTH:?};\n\
     const float COVERAGE_MIN = {GPU_COVERAGE_MIN:?};\n"
  )
}


/// Shared GPU state of the egui context: the mesh and sprite programs, and the buffers of each layer of each view. Created on first use.
pub(crate) fn shared_state(ctx: &egui::Context) -> Arc<Mutex<GpuState>> {
  ctx.data_mut(|data| data.get_temp_mut_or_default::<Arc<Mutex<GpuState>>>(Id::unique("airframe_gpu_scene")).clone())
}


/// Whether a view at `rect` can be drawn on the GPU. While that is not known yet, says yes and has the next frame drawn at once, and gives up after `GPU_MAX_PENDING_FRAMES`. Call it only when a [`paint_callback`] follows in the same frame.
pub(crate) fn usable(ctx: &egui::Context, rect: Rect) -> bool {
  let state = shared_state(ctx);
  let Ok(mut state) = state.lock() else {
    return false;
  };
  if state.status == GpuStatus::Unknown && rect.is_positive() {
    let frame = ctx.cumulative_frame_nr();
    let first = *state.first_frame.get_or_insert(frame);
    if (frame - first) >= GPU_MAX_PENDING_FRAMES {
      // The paint callback never ran: not an OpenGL backend.
      state.status = GpuStatus::Failed("the GPU callback did not run (not an OpenGL backend)".into());
    } else {
      ctx.request_repaint();
    }
  }
  !matches!(state.status, GpuStatus::Failed(_))
}


/// Renderer that [`Scene3D`](crate::Scene3D) views use in this context, for display: `"GPU"`, `"GPU (starting)"` or `"CPU (<reason>)"`.
pub fn active_renderer(ctx: &egui::Context) -> String {
  let status = shared_state(ctx).lock().map(|state| state.status.clone()).unwrap_or_default();

  match status {
    GpuStatus::Ready => "GPU".into(),
    GpuStatus::Unknown => "not used yet".into(),
    GpuStatus::Failed(reason) => format!("CPU ({reason})"),
  }
}


/// Paint callback that draws `frame` in view `view` into `rect`.
/// `ctx` is used to redraw at once if the GPU renderer fails, so the view switches to the CPU renderer without waiting for input.
pub(crate) fn paint_callback(rect: Rect, view: Id, frame: GpuFrame, state: Arc<Mutex<GpuState>>, ctx: egui::Context) -> egui::PaintCallback {
  egui::PaintCallback {
    rect,
    callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
      let Ok(mut state) = state.lock() else {
        return;
      };
      // SAFETY: called by egui_glow with its current GL context, on the thread that owns it.
      unsafe { state.paint(painter.gl(), view, &frame, &info) };
      if matches!(state.status, GpuStatus::Failed(_)) {
        ctx.request_repaint();
      }
    })),
  }
}



// ==================== STRUCTS ====================
/// Whether the GPU renderer works in this context.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum GpuStatus {
  /// No callback has run yet.
  #[default]
  Unknown,
  Ready,
  /// Shaders or depth buffer unavailable; the views use the CPU renderer.
  Failed(String),
}


/// Shader program and uniform locations.
struct Program {
  program: glow::Program,
  target: Option<glow::UniformLocation>,
  rotation: Option<glow::UniformLocation>,
  pixels_per_unit: Option<glow::UniformLocation>,
  distance: Option<glow::UniformLocation>,
  half_size: Option<glow::UniformLocation>,
  depth: Option<glow::UniformLocation>,
  pixels_per_point: Option<glow::UniformLocation>,
  ambient: Option<glow::UniformLocation>,
  shape: Option<glow::UniformLocation>,
}


/// Both programs.
struct Programs {
  mesh: Program,
  sprite: Program,
}


/// One array of elements on the GPU: a vertex array that describes its buffer, and how many elements it has.
struct Batch {
  vertex_array: glow::VertexArray,
  buffer: glow::Buffer,
  /// Corners of the triangles; only meshes have them.
  indices: Option<glow::Buffer>,
  count: i32,
}


/// Buffers of one layer of one view.
struct LayerBuffers {
  /// Version of the geometry in the buffers.
  version: u64,
  mesh: Batch,
  lines: Batch,
  arrows: Batch,
  dots: Batch,
}


/// Buffers of one view, by layer, and when it was last drawn.
struct ViewBuffers {
  layers: HashMap<u64, LayerBuffers>,
  last_drawn: Instant,
}


/// Everything one frame of one view needs on the GPU.
pub(crate) struct GpuFrame {
  pub layers: Arc<Vec<Layer>>,
  pub view: GpuView,
}


/// Camera of a frame, as the shaders take it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GpuView {
  target: [f32; 3],
  /// Column-major matrix whose rows are the directions that point right, up and towards the camera.
  rotation: [f32; 9],
  /// Screen scale at the target \[px per world unit\], to the right and up.
  pixels_per_unit: [f32; 2],
  /// Camera distance (0 = orthographic), then the nearest and farthest one that can be drawn \[world units\].
  distance: f32,
  near: f32,
  far: f32,
}


impl GpuView {
  /// 3D view of an orbit camera in `rect`.
  pub(crate) fn orbit(camera: &OrbitCamera, rect: Rect, extent: f64) -> Self {
    let (right, up) = camera.screen_axes();
    let toward = camera.toward_camera();
    let range = GPU_DEPTH_RANGE * extent;
    let distance = camera.distance * extent;
    let (distance, near, far) = if distance.is_finite() {
      (distance, GPU_NEAR_FRACTION * distance, distance + range)
    } else {
      (0.0, 0.0, range)
    };
    GpuView {
      target: camera.target.map(|value| value as f32),
      rotation: std::array::from_fn(|index| [right, up, toward][index % 3][index / 3] as f32),
      pixels_per_unit: [camera.pixels_per_unit(rect, extent) as f32; 2],
      distance: distance as f32,
      near: near as f32,
      far: far as f32,
    }
  }


  /// Flat view of the plane z = 0 with `center` in the middle and its own scale for each axis \[px per unit\].
  pub(crate) fn flat(center: [f64; 2], pixels_per_unit: [f64; 2]) -> Self {
    GpuView {
      target: [center[0] as f32, center[1] as f32, 0.0],
      rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
      pixels_per_unit: pixels_per_unit.map(|value| value as f32),
      distance: 0.0,
      near: 0.0,
      far: 1.0,
    }
  }
}


/// GPU resources of an egui context, shared by all views.
#[derive(Default)]
pub(crate) struct GpuState {
  pub status: GpuStatus,
  /// Frame in which a view first asked for the GPU, while the status is unknown.
  first_frame: Option<u64>,
  programs: Option<Programs>,
  views: HashMap<Id, ViewBuffers>,
}


impl Program {
  /// Compiles one shader stage.
  unsafe fn compile(gl: &glow::Context, kind: u32, source: &str) -> Result<glow::Shader, String> {
    unsafe {
      let shader = gl.create_shader(kind)?;
      gl.shader_source(shader, source);
      gl.compile_shader(shader);
      if !gl.get_shader_compile_status(shader) {
        return Err(gl.get_shader_info_log(shader));
      }
      Ok(shader)
    }
  }


  /// Program from both sources, after `header` (the GLSL version and the shared constants), with `attributes` at locations 0, 1, 2…
  unsafe fn new(gl: &glow::Context, header: &str, vertex: &str, fragment: &str, attributes: &[&str]) -> Result<Program, String> {
    unsafe {
      let vertex = Self::compile(gl, glow::VERTEX_SHADER, &format!("{header}{PROJECTION_SHADER}{vertex}"))?;
      let fragment = Self::compile(gl, glow::FRAGMENT_SHADER, &format!("{header}{fragment}"))?;

      let program = gl.create_program()?;
      gl.attach_shader(program, vertex);
      gl.attach_shader(program, fragment);
      for (index, name) in attributes.iter().enumerate() {
        gl.bind_attrib_location(program, index as u32, name);
      }
      gl.link_program(program);
      if !gl.get_program_link_status(program) {
        return Err(gl.get_program_info_log(program));
      }
      for shader in [vertex, fragment] {
        gl.detach_shader(program, shader);
        gl.delete_shader(shader);
      }

      let uniform = |name: &str| gl.get_uniform_location(program, name);
      Ok(Program {
        program,
        target: uniform("u_target"),
        rotation: uniform("u_rotation"),
        pixels_per_unit: uniform("u_pixels_per_unit"),
        distance: uniform("u_distance"),
        half_size: uniform("u_half_size"),
        depth: uniform("u_depth"),
        pixels_per_point: uniform("u_pixels_per_point"),
        ambient: uniform("u_ambient"),
        shape: uniform("u_shape"),
      })
    }
  }


  /// Makes this the current program and sets its camera.
  unsafe fn start(&self, gl: &glow::Context, frame: &GpuFrame, info: &egui::PaintCallbackInfo) {
    let view = &frame.view;
    let half_size = info.viewport.size() / 2.0;

    unsafe {
      gl.use_program(Some(self.program));
      gl.uniform_3_f32_slice(self.target.as_ref(), &view.target);
      gl.uniform_matrix_3_f32_slice(self.rotation.as_ref(), false, &view.rotation);
      gl.uniform_2_f32_slice(self.pixels_per_unit.as_ref(), &view.pixels_per_unit);
      gl.uniform_1_f32(self.distance.as_ref(), view.distance);
      gl.uniform_2_f32(self.half_size.as_ref(), half_size.x, half_size.y);
      gl.uniform_2_f32(self.depth.as_ref(), view.near, view.far);
      gl.uniform_1_f32(self.pixels_per_point.as_ref(), info.pixels_per_point);
    }
  }
}


impl Batch {
  /// Empty batch of elements of type `T`. Each of `attributes` is a location, its number of components and type, and its offset in `T` \[bytes\]; with `instanced`, they advance once per element instead of once per corner.
  unsafe fn new<T>(gl: &glow::Context, attributes: &[(u32, i32, u32, usize)], instanced: bool) -> Result<Batch, String> {
    unsafe {
      let vertex_array = gl.create_vertex_array()?;
      let buffer = gl.create_buffer()?;
      gl.bind_vertex_array(Some(vertex_array));
      gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
      for (location, components, kind, offset) in attributes {
        gl.enable_vertex_attrib_array(*location);
        // Bytes are colour channels: 0 to 255 becomes 0 to 1.
        gl.vertex_attrib_pointer_f32(*location, *components, *kind, *kind == glow::UNSIGNED_BYTE, size_of::<T>() as i32, *offset as i32);
        if instanced {
          gl.vertex_attrib_divisor(*location, 1);
        }
      }
      let indices = if instanced {
        None
      } else {
        let indices = gl.create_buffer()?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(indices));
        Some(indices)
      };
      gl.bind_vertex_array(None);
      Ok(Batch { vertex_array, buffer, indices, count: 0 })
    }
  }


  /// Replaces the contents. With `indices` (three per triangle) the count is theirs, otherwise the number of `elements`.
  unsafe fn upload<T: bytemuck::Pod>(&mut self, gl: &glow::Context, elements: &[T], indices: &[[u32; 3]]) {
    unsafe {
      gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
      gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(elements), glow::DYNAMIC_DRAW);
      self.count = elements.len() as i32;
      if let Some(buffer) = self.indices {
        // The vertex array remembers its index buffer, so that one must be bound while it is filled.
        gl.bind_vertex_array(Some(self.vertex_array));
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffer));
        gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(indices), glow::DYNAMIC_DRAW);
        gl.bind_vertex_array(None);
        self.count = (3 * indices.len()) as i32;
      }
    }
  }


  /// Draws the elements as `shape` with the current sprite program.
  unsafe fn draw_sprites(&self, gl: &glow::Context, program: &Program, shape: i32, corners: i32) {
    if self.count == 0 {
      return;
    }
    unsafe {
      gl.uniform_1_i32(program.shape.as_ref(), shape);
      gl.bind_vertex_array(Some(self.vertex_array));
      gl.draw_arrays_instanced(glow::TRIANGLES, 0, corners, self.count);
    }
  }


  unsafe fn delete(&self, gl: &glow::Context) {
    unsafe {
      gl.delete_vertex_array(self.vertex_array);
      gl.delete_buffer(self.buffer);
      if let Some(indices) = self.indices {
        gl.delete_buffer(indices);
      }
    }
  }
}


impl LayerBuffers {
  /// Empty buffers with the layouts of [`Vertex`], [`Segment`] and [`Dot`].
  unsafe fn new(gl: &glow::Context) -> Result<LayerBuffers, String> {
    use std::mem::offset_of;

    let segment = [
      (0, 3, glow::FLOAT, offset_of!(Segment, start)),
      (1, 3, glow::FLOAT, offset_of!(Segment, end)),
      (2, 4, glow::UNSIGNED_BYTE, offset_of!(Segment, color)),
      (3, 1, glow::FLOAT, offset_of!(Segment, width)),
    ];
    let dot = [(0, 3, glow::FLOAT, offset_of!(Dot, position)), (2, 4, glow::UNSIGNED_BYTE, offset_of!(Dot, color)), (3, 1, glow::FLOAT, offset_of!(Dot, radius))];
    let vertex = [(0, 3, glow::FLOAT, offset_of!(Vertex, position)), (1, 4, glow::UNSIGNED_BYTE, offset_of!(Vertex, color))];

    unsafe {
      Ok(LayerBuffers {
        // Versions start at 1.
        version: 0,
        mesh: Batch::new::<Vertex>(gl, &vertex, false)?,
        lines: Batch::new::<Segment>(gl, &segment, true)?,
        arrows: Batch::new::<Segment>(gl, &segment, true)?,
        dots: Batch::new::<Dot>(gl, &dot, true)?,
      })
    }
  }


  unsafe fn upload(&mut self, gl: &glow::Context, geometry: &Geometry) {
    unsafe {
      self.mesh.upload(gl, &geometry.vertices, &geometry.triangles);
      self.lines.upload(gl, &geometry.lines, &[]);
      self.arrows.upload(gl, &geometry.arrows, &[]);
      self.dots.upload(gl, &geometry.dots, &[]);
    }
  }


  unsafe fn delete(&self, gl: &glow::Context) {
    for batch in [&self.mesh, &self.lines, &self.arrows, &self.dots] {
      unsafe { batch.delete(gl) };
    }
  }
}


impl GpuState {
  /// Checks the context and builds the programs. Errors when the GL version is too old or there is no depth buffer.
  unsafe fn create_programs(gl: &glow::Context) -> Result<Programs, String> {
    let version = egui_glow::ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
      return Err(format!("GLSL {version:?} is too old (needs 1.40 or ES 3.00)"));
    }
    // One instance per element needs OpenGL 3.3 or ES 3.0.
    let gl_version = gl.version();
    if !version.is_embedded() && (gl_version.major, gl_version.minor) < (3, 3) && !gl.supported_extensions().contains("GL_ARB_instanced_arrays") {
      return Err(format!("OpenGL {}.{} is too old (needs 3.3)", gl_version.major, gl_version.minor));
    }

    unsafe {
      let depth_bits = gl.get_framebuffer_attachment_parameter_i32(glow::FRAMEBUFFER, glow::DEPTH, glow::FRAMEBUFFER_ATTACHMENT_DEPTH_SIZE);
      if depth_bits <= 0 {
        return Err("the window has no depth buffer (use airframe_kit::native_options)".into());
      }

      let precision = if version.is_embedded() {
        "precision highp float;\n"
      } else {
        ""
      };
      let header = format!("{}\n{precision}{}", version.version_declaration(), shader_constants());
      Ok(Programs {
        mesh: Program::new(gl, &header, MESH_VERTEX_SHADER, MESH_FRAGMENT_SHADER, &["a_position", "a_color"])?,
        sprite: Program::new(gl, &header, SPRITE_VERTEX_SHADER, SPRITE_FRAGMENT_SHADER, &["a_start", "a_end", "a_color", "a_width"])?,
      })
    }
  }


  /// Brings the buffers of `view` up to date: uploads the layers that changed, and deletes those that are gone and the buffers of views not drawn for a while.
  unsafe fn update(&mut self, gl: &glow::Context, view: Id, frame: &GpuFrame) -> Result<(), String> {
    let now = Instant::now();
    let buffers = self.views.entry(view).or_insert_with(|| ViewBuffers { layers: HashMap::new(), last_drawn: now });
    buffers.last_drawn = now;

    for layer in frame.layers.iter() {
      let buffers = match buffers.layers.entry(layer.id) {
        std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::hash_map::Entry::Vacant(entry) => entry.insert(unsafe { LayerBuffers::new(gl) }?),
      };
      if buffers.version != layer.version {
        unsafe { buffers.upload(gl, &layer.geometry) };
        buffers.version = layer.version;
      }
    }

    buffers.layers.retain(|id, buffers| {
      let used = frame.layers.iter().any(|layer| layer.id == *id);
      if !used {
        unsafe { buffers.delete(gl) };
      }
      used
    });
    self.views.retain(|_, buffers| {
      let used = now.duration_since(buffers.last_drawn) < GPU_IDLE_TIME;
      if !used {
        for layer in buffers.layers.values() {
          unsafe { layer.delete(gl) };
        }
      }
      used
    });
    Ok(())
  }


  /// Draws one view with depth testing inside its rectangle, after creating the programs on first use and uploading what changed.
  unsafe fn paint(&mut self, gl: &glow::Context, view: Id, frame: &GpuFrame, info: &egui::PaintCallbackInfo) {
    if matches!(self.status, GpuStatus::Failed(_)) {
      return;
    }

    unsafe {
      // ---------- SET-UP ----------
      if self.programs.is_none() {
        match Self::create_programs(gl) {
          Ok(programs) => self.programs = Some(programs),
          Err(error) => {
            self.status = GpuStatus::Failed(error);
            return;
          }
        }
      }
      if let Err(error) = self.update(gl, view, frame) {
        self.status = GpuStatus::Failed(error);
        return;
      }
      self.status = GpuStatus::Ready;
      let (Some(programs), Some(buffers)) = (&self.programs, self.views.get(&view)) else {
        return;
      };
      let layers = || frame.layers.iter().filter_map(|layer| Some((layer, buffers.layers.get(&layer.id)?)));

      // ---------- DRAW ----------
      // egui has set the scissor to the view's clip rectangle, so this clears only the view's depth.
      gl.depth_mask(true);
      gl.clear_depth_f32(1.0);
      gl.clear(glow::DEPTH_BUFFER_BIT);
      gl.enable(glow::DEPTH_TEST);
      gl.depth_func(glow::LEQUAL);

      // Triangles first, so the soft edges of lines and points blend with what is behind them.
      programs.mesh.start(gl, frame, info);
      for (layer, buffers) in layers() {
        if buffers.mesh.count == 0 {
          continue;
        }
        let ambient = if layer.geometry.flat {
          1.0
        } else {
          SCENE_AMBIENT_LIGHT
        };
        gl.uniform_1_f32(programs.mesh.ambient.as_ref(), ambient);
        gl.bind_vertex_array(Some(buffers.mesh.vertex_array));
        gl.draw_elements(glow::TRIANGLES, buffers.mesh.count, glow::UNSIGNED_INT, 0);
      }

      programs.sprite.start(gl, frame, info);
      for (_, buffers) in layers() {
        buffers.lines.draw_sprites(gl, &programs.sprite, GPU_SHAPE_LINE, GPU_QUAD_CORNERS);
        buffers.arrows.draw_sprites(gl, &programs.sprite, GPU_SHAPE_LINE, GPU_QUAD_CORNERS);
        buffers.arrows.draw_sprites(gl, &programs.sprite, GPU_SHAPE_HEAD, GPU_HEAD_CORNERS);
        buffers.dots.draw_sprites(gl, &programs.sprite, GPU_SHAPE_DOT, GPU_QUAD_CORNERS);
      }
      gl.bind_vertex_array(None);

      // egui restores the rest of its state after the callback.
      gl.disable(glow::DEPTH_TEST);
    }
  }
}
