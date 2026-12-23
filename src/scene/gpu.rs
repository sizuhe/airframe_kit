//! GPU renderer of a [`Scene`] (OpenGL through egui_glow): projection, depth testing and anti-aliased lines run on the graphics card, so the CPU only fills a vertex buffer.
//!
//! Pipeline: `Scene` → `build_vertices` (CPU, once per scene version) → one vertex buffer per view (uploaded only when the version changes) → one draw call. The camera only changes uniforms, so turning a cached scene costs almost nothing.
//!
//! Every primitive becomes triangles in one buffer. Each vertex carries two world points `a` and `b`, a parameter pair, a colour and (mode, width); the vertex shader projects both points and, for lines, points and arrow heads, offsets the vertex in screen pixels:
//!
//! | Mode | Primitive | `a` | `b` | `param` |
//! |:--|:--|:--|:--|:--|
//! | 0 | triangle | corner | normal (for shading) | unused |
//! | 1 | line quad | start | end | (which end 0 / 1, side −1 / +1) |
//! | 2 | point quad | centre | unused | corner (±1, ±1) |
//! | 3 | arrow head | origin | tip | (along, across) in head lengths |



use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use eframe::egui;
use eframe::egui_glow;
use eframe::glow::{self, HasContext};
use egui::{Color32, Id, Rect};

use crate::scene::camera::OrbitCamera;
use crate::scene::math::{cross, normalize, sub};
use crate::scene::primitives::{Primitive, Scene};





// ==================== CONSTANTS ====================
/// Floats per vertex: a (3), b (3), param (2), colour (4), mode and width (2).
const FLOATS_PER_VERTEX: usize = 14;

/// Frames a view waits for its first GPU callback before falling back to the CPU renderer (the callback never runs on a non-OpenGL backend).
pub(crate) const MAX_PENDING_FRAMES: u32 = 3;

/// Darkest flat shading of a triangle seen edge-on (same as the CPU renderer).
const AMBIENT_LIGHT: f32 = 0.35;

const VERTEX_SHADER: &str = r#"
in vec3 a_a;
in vec3 a_b;
in vec2 a_param;
in vec4 a_color;
in vec2 a_mode_width;

uniform vec3 u_target;
uniform mat3 u_rotation;       // Rows: screen right, screen up, towards the camera.
uniform float u_pixels_per_unit; // At the target, in points.
uniform float u_distance;      // Camera distance in world units; 0 = orthographic.
uniform vec2 u_half_size;      // Half the view size, in points.
uniform float u_pixels_per_point;
uniform float u_depth_range;
uniform vec3 u_light;
uniform float u_shading;
uniform float u_ambient;

out vec4 v_color;
out vec2 v_local;
out float v_size;
out float v_mode;

// Same projection as OrbitCamera::project, as a clip-space position (perspective in w).
vec4 project(vec3 point) {
  vec3 view = u_rotation * (point - u_target);
  float w = 1.0;
  float k = 1.0;
  if (u_distance > 0.0) {
    w = u_distance - view.z;
    k = u_distance;
  }
  vec2 xy = view.xy * u_pixels_per_unit * k / u_half_size;
  float z = clamp(-view.z / u_depth_range, -1.0, 1.0);
  return vec4(xy, z * w, w);
}

void main() {
  int mode = int(a_mode_width.x + 0.5);
  float width = a_mode_width.y * u_pixels_per_point;
  v_color = a_color;
  v_mode = float(mode);
  v_local = vec2(0.0);
  v_size = 0.0;

  if (mode == 0) {
    if (u_shading > 0.5) {
      float facing = abs(dot(normalize(a_b), u_light));
      v_color.rgb *= u_ambient + ((1.0 - u_ambient) * facing);
    }
    gl_Position = project(a_a);
    return;
  }

  vec4 clip_a = project(a_a);
  vec4 clip_b = project(a_b);
  if (clip_a.w <= 1e-4 || (mode != 2 && clip_b.w <= 1e-4)) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);    // Behind the camera: outside the view.
    return;
  }
  vec3 ndc_a = clip_a.xyz / clip_a.w;
  vec3 ndc_b = clip_b.xyz / max(clip_b.w, 1e-4);
  vec2 half_px = u_half_size * u_pixels_per_point;
  vec2 pixel_a = ndc_a.xy * half_px;
  vec2 pixel_b = ndc_b.xy * half_px;

  if (mode == 2) {
    float radius = width + 1.0;
    v_local = a_param * radius;
    v_size = width;
    gl_Position = vec4((pixel_a + (a_param * radius)) / half_px, ndc_a.z, 1.0);
    return;
  }

  vec2 delta = pixel_b - pixel_a;
  float len = length(delta);
  vec2 dir = len > 1e-4 ? delta / len : vec2(1.0, 0.0);
  vec2 normal = vec2(-dir.y, dir.x);

  if (mode == 1) {
    float half_width = (width * 0.5) + 1.0;    // One extra pixel for the anti-aliased edge.
    vec3 end = a_param.x < 0.5 ? ndc_a : ndc_b;
    v_local = vec2(a_param.y * half_width, 0.0);
    v_size = width * 0.5;
    gl_Position = vec4(((end.xy * half_px) + (normal * a_param.y * half_width)) / half_px, end.z, 1.0);
    return;
  }

  // Arrow head: a third of the arrow, at most a few line widths, like the CPU renderer.
  float head = min(len * 0.35, (6.0 * u_pixels_per_point) + (2.5 * width));
  vec2 pixel = pixel_b + (dir * a_param.x * head) + (normal * a_param.y * head);
  gl_Position = vec4(pixel / half_px, ndc_b.z, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"
in vec4 v_color;
in vec2 v_local;
in float v_size;
in float v_mode;

out vec4 f_color;

void main() {
  // Coverage of the pixel by the line or dot: 1 inside, falling to 0 over one pixel at the edge.
  float coverage = 1.0;
  if (v_mode > 0.5 && v_mode < 1.5) {
    coverage = clamp(v_size + 0.5 - abs(v_local.x), 0.0, 1.0);
  } else if (v_mode > 1.5 && v_mode < 2.5) {
    coverage = clamp(v_size + 0.5 - length(v_local), 0.0, 1.0);
  }
  if (coverage <= 0.02) {
    discard;
  }
  f_color = v_color * coverage;    // Premultiplied alpha, like egui.
}
"#;



// ==================== FUNCTIONS ====================
/// Colour as premultiplied floats (egui's colours already are).
fn color_floats(color: Color32) -> [f32; 4] {
  color.to_array().map(|channel| channel as f32 * (1.0 / 255.0))
}


/// Appends one vertex, as a single copy (several small `extend`s each check the capacity).
fn push_vertex(out: &mut Vec<f32>, a: [f64; 3], b: [f64; 3], param: [f32; 2], color: [f32; 4], mode: f32, width: f32) {
  let vertex: [f32; FLOATS_PER_VERTEX] = [a[0] as f32, a[1] as f32, a[2] as f32, b[0] as f32, b[1] as f32, b[2] as f32, param[0], param[1], color[0], color[1], color[2], color[3], mode, width];
  out.extend_from_slice(&vertex);
}


/// Vertices of the triangles, lines, points and arrows of `scene` (labels are drawn by egui). See the module doc for the layout.
pub(crate) fn build_vertices(scene: &Scene) -> Vec<f32> {
  // Two triangles per line or point quad.
  const QUAD: [[f32; 2]; 6] = [[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, -1.0], [1.0, 1.0], [0.0, 1.0]];
  const CORNERS: [[f32; 2]; 6] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
  const HEAD: [[f32; 2]; 3] = [[0.0, 0.0], [-1.0, 0.45], [-1.0, -0.45]];

  let mut out = Vec::with_capacity(scene.primitives.len() * 6 * FLOATS_PER_VERTEX);

  for primitive in &scene.primitives {
    match primitive {
      Primitive::Triangle { corners, color } => {
        let (normal, color) = (normalize(cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]))), color_floats(*color));
        for corner in corners {
          push_vertex(&mut out, *corner, normal, [0.0, 0.0], color, 0.0, 0.0);
        }
      }
      Primitive::Line { start, end, stroke } => {
        let color = color_floats(stroke.color);
        for param in QUAD {
          push_vertex(&mut out, *start, *end, param, color, 1.0, stroke.width);
        }
      }
      Primitive::Point { position, radius, color } => {
        let color = color_floats(*color);
        for param in CORNERS {
          push_vertex(&mut out, *position, *position, param, color, 2.0, *radius);
        }
      }
      Primitive::Arrow { origin, tip, color, width } => {
        let color = color_floats(*color);
        for param in QUAD {
          push_vertex(&mut out, *origin, *tip, param, color, 1.0, *width);
        }
        for param in HEAD {
          push_vertex(&mut out, *origin, *tip, param, color, 3.0, *width);
        }
      }
      Primitive::Label { .. } => {}
    }
  }

  out
}


/// Shared GPU state of the egui context: the shader program and one vertex buffer per view. Created on first use.
pub(crate) fn shared_state(ctx: &egui::Context) -> Arc<Mutex<GpuState>> {
  ctx.data_mut(|data| data.get_temp_mut_or_default::<Arc<Mutex<GpuState>>>(Id::unique("airframe_gpu_scene")).clone())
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


/// Paint callback that draws the scene vertices of view `view` into `rect`.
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
  pixels_per_point: Option<glow::UniformLocation>,
  depth_range: Option<glow::UniformLocation>,
  light: Option<glow::UniformLocation>,
  shading: Option<glow::UniformLocation>,
  ambient: Option<glow::UniformLocation>,
}


/// Vertex buffer of one view.
struct ViewBuffer {
  vertex_array: glow::VertexArray,
  buffer: glow::Buffer,
  vertex_count: i32,
  /// Scene version in the buffer.
  version: u64,
}


/// Everything one frame of one view needs on the GPU.
pub(crate) struct GpuFrame {
  pub vertices: Arc<Vec<f32>>,
  pub version: u64,
  pub camera: OrbitCamera,
  pub extent: f64,
  pub shading: bool,
}


/// GPU resources of an egui context, shared by all views.
#[derive(Default)]
pub(crate) struct GpuState {
  pub status: GpuStatus,
  program: Option<Program>,
  views: HashMap<Id, ViewBuffer>,
}


impl GpuState {
  /// Compiles one shader stage.
  unsafe fn compile(gl: &glow::Context, kind: u32, header: &str, source: &str) -> Result<glow::Shader, String> {
    unsafe {
      let shader = gl.create_shader(kind)?;
      gl.shader_source(shader, &format!("{header}{source}"));
      gl.compile_shader(shader);
      if !gl.get_shader_compile_status(shader) {
        return Err(gl.get_shader_info_log(shader));
      }
      Ok(shader)
    }
  }


  /// Checks the context and builds the program. Errors when the GL version is too old or there is no depth buffer.
  unsafe fn create_program(gl: &glow::Context) -> Result<Program, String> {
    let version = egui_glow::ShaderVersion::get(gl);
    if !version.is_new_shader_interface() {
      return Err(format!("GLSL {version:?} is too old (needs 1.40 or ES 3.00)"));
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
      let header = format!("{}\n{precision}", version.version_declaration());
      let vertex = Self::compile(gl, glow::VERTEX_SHADER, &header, VERTEX_SHADER)?;
      let fragment = Self::compile(gl, glow::FRAGMENT_SHADER, &header, FRAGMENT_SHADER)?;

      let program = gl.create_program()?;
      gl.attach_shader(program, vertex);
      gl.attach_shader(program, fragment);
      for (index, name) in ["a_a", "a_b", "a_param", "a_color", "a_mode_width"].iter().enumerate() {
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
        pixels_per_point: uniform("u_pixels_per_point"),
        depth_range: uniform("u_depth_range"),
        light: uniform("u_light"),
        shading: uniform("u_shading"),
        ambient: uniform("u_ambient"),
      })
    }
  }


  /// Vertex array and buffer for a new view, with the attribute layout of the module doc.
  unsafe fn create_view(gl: &glow::Context) -> Result<ViewBuffer, String> {
    unsafe {
      let vertex_array = gl.create_vertex_array()?;
      let buffer = gl.create_buffer()?;
      gl.bind_vertex_array(Some(vertex_array));
      gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));

      let stride = (FLOATS_PER_VERTEX * size_of::<f32>()) as i32;
      let mut offset = 0;
      for (index, size) in [3, 3, 2, 4, 2].into_iter().enumerate() {
        gl.enable_vertex_attrib_array(index as u32);
        gl.vertex_attrib_pointer_f32(index as u32, size, glow::FLOAT, false, stride, offset);
        offset += size * size_of::<f32>() as i32;
      }
      gl.bind_vertex_array(None);

      Ok(ViewBuffer { vertex_array, buffer, vertex_count: 0, version: u64::MAX })
    }
  }


  /// Draws one view: creates the program and buffer on first use, uploads the vertices when their version changed, sets the camera uniforms and draws with depth testing inside the view's rectangle.
  unsafe fn paint(&mut self, gl: &glow::Context, view: Id, frame: &GpuFrame, info: &egui::PaintCallbackInfo) {
    if matches!(self.status, GpuStatus::Failed(_)) {
      return;
    }

    unsafe {
      // ---------- SET-UP ----------
      if self.program.is_none() {
        match Self::create_program(gl) {
          Ok(program) => self.program = Some(program),
          Err(error) => {
            self.status = GpuStatus::Failed(error);
            return;
          }
        }
      }
      if let std::collections::hash_map::Entry::Vacant(entry) = self.views.entry(view) {
        match Self::create_view(gl) {
          Ok(buffer) => {
            entry.insert(buffer);
          }
          Err(error) => {
            self.status = GpuStatus::Failed(error);
            return;
          }
        }
      }
      self.status = GpuStatus::Ready;
      let (Some(program), Some(buffer)) = (self.program.as_ref(), self.views.get_mut(&view)) else {
        return;
      };

      // ---------- UPLOAD ----------
      // Only when the scene changed: turning the camera reuses the buffer.
      if buffer.version != frame.version {
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer.buffer));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(frame.vertices.as_slice()), glow::DYNAMIC_DRAW);
        buffer.vertex_count = (frame.vertices.len() / FLOATS_PER_VERTEX) as i32;
        buffer.version = frame.version;
      }
      if buffer.vertex_count == 0 {
        return;
      }

      // ---------- UNIFORMS ----------
      let camera = &frame.camera;
      let (right, up) = camera.screen_axes();
      let toward = camera.toward_camera();
      // Column-major mat3 whose rows are right, up and toward.
      let rotation: [f32; 9] = std::array::from_fn(|index| [right, up, toward][index % 3][index / 3] as f32);
      let view_size = info.viewport.size();
      let pixels_per_unit = camera.pixels_per_unit(info.viewport, frame.extent) as f32;
      let distance = if camera.distance.is_finite() {
        (camera.distance * frame.extent) as f32
      } else {
        0.0
      };
      let shading = if frame.shading {
        1.0
      } else {
        0.0
      };

      gl.use_program(Some(program.program));
      gl.uniform_3_f32(program.target.as_ref(), camera.target[0] as f32, camera.target[1] as f32, camera.target[2] as f32);
      gl.uniform_matrix_3_f32_slice(program.rotation.as_ref(), false, &rotation);
      gl.uniform_1_f32(program.pixels_per_unit.as_ref(), pixels_per_unit);
      gl.uniform_1_f32(program.distance.as_ref(), distance);
      gl.uniform_2_f32(program.half_size.as_ref(), view_size.x / 2.0, view_size.y / 2.0);
      gl.uniform_1_f32(program.pixels_per_point.as_ref(), info.pixels_per_point);
      gl.uniform_1_f32(program.depth_range.as_ref(), (8.0 * frame.extent) as f32);
      gl.uniform_3_f32(program.light.as_ref(), toward[0] as f32, toward[1] as f32, toward[2] as f32);
      gl.uniform_1_f32(program.shading.as_ref(), shading);
      gl.uniform_1_f32(program.ambient.as_ref(), AMBIENT_LIGHT);

      // ---------- DRAW ----------
      // egui has set the scissor to the view's clip rectangle, so this clears only the view's depth.
      gl.depth_mask(true);
      gl.clear_depth_f32(1.0);
      gl.clear(glow::DEPTH_BUFFER_BIT);
      gl.enable(glow::DEPTH_TEST);
      gl.depth_func(glow::LEQUAL);

      gl.bind_vertex_array(Some(buffer.vertex_array));
      gl.draw_arrays(glow::TRIANGLES, 0, buffer.vertex_count);
      gl.bind_vertex_array(None);

      // egui restores the rest of its state after the callback.
      gl.disable(glow::DEPTH_TEST);
    }
  }
}
