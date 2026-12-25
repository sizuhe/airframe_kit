//! Benchmark of the charts and 3D views: runs each scenario for a fixed number of frames in a real window and prints how long they take, as the median (p50) and the 99th percentile (p99, only 1 frame in 100 is slower) in milliseconds. Run with `cargo run --release --example bench`; pass a word to run only the scenarios that contain it.
//!
//! | Column | Time of |
//! |:--|:--|
//! | widget | the call that shows the chart or view (CPU) |
//! | frame | the whole frame on the CPU: the widget, egui's tessellation and handing everything to the driver |
//! | GPU | drawing and uploading on the graphics card, from a timer query around everything egui paints; "-" when the driver has none |
//!
//! CPU and GPU work at the same time, so the slower of frame and GPU limits the frame rate. When the GPU is the slower one, the driver can make the CPU wait for it, and that wait is part of frame.



use std::sync::Arc;
use std::time::Instant;

use eframe::glow::{self, HasContext};
use eframe::{egui, egui_glow};

use airframe_kit::*;





// ==================== CONSTANTS ====================
/// Frames drawn before measuring, and frames measured, per scenario: enough for a p99 that leaves out the 3 slowest.
const FRAMES_WARMUP: usize = 12;
const FRAMES_MEASURED: usize = 300;

/// Nanoseconds (timer queries) and seconds (eframe) to milliseconds.
const NS_TO_MS: f64 = 1e-6;
const S_TO_MS: f64 = 1e3;

/// Window size \[px\].
const WINDOW_SIZE: [f32; 2] = [1280.0, 840.0];



// ==================== FUNCTIONS ====================
fn main() -> eframe::Result {
  let only = std::env::args().nth(1).unwrap_or_default();
  let mut options = native_options("bench", WINDOW_SIZE, WINDOW_SIZE);
  // Measure the work, not the wait for the monitor.
  options.glow_options.vsync = false;
  eframe::run_native("bench", options, Box::new(move |creation| {
    Theme::default().install(&creation.egui_ctx);
    creation.egui_ctx.set_theme(egui::Theme::Dark);
    Ok(Box::new(Bench::new(&only, GpuTimer::new(creation.gl.as_ref()))))
  }))
}


/// Noisy sine of `count` samples, sorted by x.
fn signal(count: usize) -> Vec<[f64; 2]> {
  (0..count).map(|i| {
    let t = i as f64 * (100.0 / count as f64);
    [t, (1.2 * t).sin() + (0.3 * (44.0 * t).sin()) + (0.05 * (i as f64 * 0.37).sin())]
  }).collect()
}


/// Points spread over the plot, not sorted by x.
fn cloud(count: usize) -> Vec<[f64; 2]> {
  (0..count).map(|i| {
    let i = i as f64;
    [(i * 0.754_877_666).fract() + (0.1 * (i * 0.01).sin()), (i * 0.569_840_291).fract()]
  }).collect()
}


/// Smallest of the sorted `times` that at least `fraction` of them do not exceed (nearest rank).
fn percentile(times: &[f64], fraction: f64) -> f64 {
  let rank = (fraction * times.len() as f64).ceil() as usize;
  times[rank.clamp(1, times.len()) - 1]
}


/// p50 and p99 of the times \[ms\] as two columns; "-" without times.
fn summary(times: &mut [f64]) -> String {
  if times.is_empty() {
    return format!("{:>8} {:>8}", "-", "-");
  }
  times.sort_by(f64::total_cmp);
  format!("{:>8.2} {:>8.2}", percentile(times, 0.50), percentile(times, 0.99))
}


/// Grid cells per side of a surface with about `triangles` triangles.
fn side(triangles: usize) -> usize {
  ((triangles / 2) as f64).sqrt() as usize
}


fn wave(x: f64, y: f64, time: f64) -> f64 {
  let r = ((x * x) + (y * y)).sqrt();
  0.15 * ((6.0 * r) - time).cos() * (-1.5 * r).exp()
}



// ==================== STRUCTS ====================
/// Draws a scenario at a time \[s\].
type Draw = Box<dyn FnMut(&mut egui::Ui, f64)>;


/// One thing to measure: a name, whether the pointer is over the view and moving, and what to draw.
struct Scenario {
  name: String,
  hover: bool,
  draw: Draw,
}


/// GPU time of whole frames, from one timer query per measured frame. The results are read after the scenario: reading them sooner would make the CPU wait for the GPU and change both times.
struct GpuTimer {
  gl: Arc<glow::Context>,
  queries: Vec<glow::Query>,
}


impl GpuTimer {
  /// Timer for the window's OpenGL context, or why there is none.
  fn new(gl: Option<&Arc<glow::Context>>) -> Result<Self, String> {
    let gl = gl.ok_or("the window does not use OpenGL")?;
    let version = gl.version();
    if version.is_embedded || ((version.major, version.minor) < (3, 3) && !gl.supported_extensions().contains("GL_ARB_timer_query")) {
      return Err(format!("OpenGL {}.{} has no timer queries (needs desktop OpenGL 3.3)", version.major, version.minor));
    }
    Ok(GpuTimer { gl: gl.clone(), queries: Vec::new() })
  }


  /// Times everything painted in this frame between this call and [`GpuTimer::end`].
  fn begin(&mut self, ui: &egui::Ui) -> Result<(), String> {
    // SAFETY: eframe keeps the context of `App::ui` current.
    let query = unsafe { self.gl.create_query() }?;
    self.queries.push(query);
    ui.painter().add(Self::callback(ui, move |gl| unsafe { gl.begin_query(glow::TIME_ELAPSED, query) }));
    Ok(())
  }


  /// Ends the time of the frame, on the layer egui paints last.
  fn end(ui: &egui::Ui) {
    let layer = egui::LayerId::new(egui::Order::Debug, egui::Id::unique("gpu_timer"));
    ui.ctx().layer_painter(layer).add(Self::callback(ui, |gl| unsafe { gl.end_query(glow::TIME_ELAPSED) }));
  }


  /// Runs `action` when egui paints this point of the frame.
  fn callback(ui: &egui::Ui, action: impl Fn(&glow::Context) + Send + Sync + 'static) -> egui::PaintCallback {
    egui::PaintCallback { rect: ui.ctx().content_rect(), callback: Arc::new(egui_glow::CallbackFn::new(move |_info, painter| action(painter.gl()))) }
  }


  /// Times of the frames since the last call \[ms\]. Waits for the GPU to finish them.
  fn take_ms(&mut self) -> Vec<f64> {
    self.queries.drain(..).map(|query| {
      // SAFETY: as in `begin`; the frames of these queries are painted by now.
      unsafe {
        let elapsed = self.gl.get_query_parameter_u64(query, glow::QUERY_RESULT);
        self.gl.delete_query(query);
        elapsed as f64 * NS_TO_MS
      }
    }).collect()
  }
}


struct Bench {
  /// GPU timer, or why there is none.
  timer: Result<GpuTimer, String>,
  scenarios: Vec<Scenario>,
  index: usize,
  closing: bool,
  frame: usize,
  widget_ms: Vec<f64>,
  frame_ms: Vec<f64>,
}


impl eframe::App for Bench {
  fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
    let Some(scenario) = self.scenarios.get(self.index) else {
      return;
    };
    if scenario.hover {
      let offset = (self.frame % 20) as f32;
      raw_input.events.push(egui::Event::PointerMoved(egui::pos2(640.0 + offset, 420.0 + offset)));
    } else {
      raw_input.events.push(egui::Event::PointerGone);
    }
  }


  fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
    // CPU time of the frame before this one.
    if self.frame > FRAMES_WARMUP {
      self.frame_ms.extend(frame.info().cpu_usage.map(|seconds| f64::from(seconds) * S_TO_MS));
    }
    if self.frame == (FRAMES_WARMUP + FRAMES_MEASURED) {
      self.report();
    }
    // The window takes another frame to close: nothing more to print in it.
    if self.closing {
      return;
    }
    let Some(scenario) = self.scenarios.get_mut(self.index) else {
      self.closing = true;
      println!("renderer: {}", scene::gpu::active_renderer(ui.ctx()));
      if let Err(reason) = &self.timer {
        println!("no GPU times: {reason}");
      }
      ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
      return;
    };

    let measured = self.frame >= FRAMES_WARMUP;
    if measured && let Ok(timer) = &mut self.timer
      && let Err(reason) = timer.begin(ui)
    {
      self.timer = Err(reason);
    }

    let time = self.frame as f64 * 0.02;
    let start = Instant::now();
    egui::CentralPanel::default().show(ui, |ui| ui.push_id(self.index, |ui| (scenario.draw)(ui, time)));
    if measured {
      self.widget_ms.push(start.elapsed().as_secs_f64() * S_TO_MS);
    }
    if measured && self.timer.is_ok() {
      GpuTimer::end(ui);
    }

    self.frame += 1;
    ui.ctx().request_repaint();
  }
}


impl Bench {
  fn add(&mut self, name: impl Into<String>, hover: bool, draw: impl FnMut(&mut egui::Ui, f64) + 'static) {
    self.scenarios.push(Scenario { name: name.into(), hover, draw: Box::new(draw) });
  }


  /// Prints the times of the current scenario and moves on to the next one.
  fn report(&mut self) {
    let mut gpu_ms = self.timer.as_mut().map(GpuTimer::take_ms).unwrap_or_default();
    println!("{:<46} {} {} {}", self.scenarios[self.index].name, summary(&mut self.widget_ms), summary(&mut self.frame_ms), summary(&mut gpu_ms));
    self.frame = 0;
    self.index += 1;
    self.widget_ms.clear();
    self.frame_ms.clear();
  }


  fn new(only: &str, timer: Result<GpuTimer, String>) -> Self {
    println!("{:<46} {:>17} {:>17} {:>17}", "times in ms", "widget p50   p99", "frame p50   p99", "GPU p50   p99");
    let mut bench = Bench { timer, scenarios: Vec::new(), index: 0, closing: false, frame: 0, widget_ms: Vec::new(), frame_ms: Vec::new() };

    bench.add("empty window", false, |_ui, _time| {});

    // ---------- 2D ----------
    for count in [100_000, 500_000, 5_000_000] {
      let samples = signal(count);
      bench.add(format!("2d line {count}"), false, move |ui, _time| {
        Chart2D::new("line").line("Signal", &samples).show(ui);
      });
    }
    let samples = cloud(100_000);
    bench.add("2d line 100000 unsorted", false, move |ui, _time| {
      Chart2D::new("unsorted").line("Path", &samples).show(ui);
    });
    for count in [10_000, 100_000, 500_000] {
      let samples = cloud(count);
      bench.add(format!("2d scatter {count}"), false, move |ui, _time| {
        Chart2D::new("scatter").scatter("Cloud", &samples).show(ui);
      });
    }

    // ---------- 3D ----------
    for triangles in [20_000, 200_000, 1_000_000] {
      for (state, hover, cached) in [("rebuilt", false, false), ("cached", false, true), ("cached, hover", true, true)] {
        let mut camera = OrbitCamera::default();
        bench.add(format!("3d surface {triangles} {state}"), hover, move |ui, time| {
          let mut view = Scene3D::new(&mut camera).extent(1.3);
          if cached {
            view = view.cache_key(triangles);
          }
          view.show(ui, |scene| {
            scene.surface(1.0, side(triangles), (-0.15, 0.15), Colormap::Viridis, |x, y| wave(x, y, if cached { 0.0 } else { time }));
          });
        });
      }
    }
    for arrows in [1_000, 50_000] {
      let mut camera = OrbitCamera::default();
      let field: Vec<(scene::Vec3, scene::Vec3)> = cloud(arrows).iter().map(|[x, y]| ([(2.0 * x) - 1.0, (2.0 * y) - 1.0, 0.0], [*y, *x, 0.5])).collect();
      bench.add(format!("3d vector field {arrows} rebuilt"), false, move |ui, _time| {
        Scene3D::new(&mut camera).extent(1.3).show(ui, |scene| scene.vector_field(&field, 0.1, Colormap::Viridis, (0.0, 1.5)));
      });
    }
    let mut camera = OrbitCamera::default();
    bench.add("3d static 200000 + one moving arrow", false, move |ui, time| {
      Scene3D::new(&mut camera).extent(1.3).show(ui, |scene| {
        scene.surface(1.0, side(200_000), (-0.15, 0.15), Colormap::Viridis, |x, y| wave(x, y, 0.0));
        scene.arrow([0.0; 3], [time.cos(), time.sin(), 0.5], egui::Color32::RED, 3.0);
      });
    });
    let mut camera = OrbitCamera::default();
    bench.add("3d layer 200000 + one moving arrow", false, move |ui, time| {
      Scene3D::new(&mut camera).extent(1.3).show(ui, |scene| {
        scene.layer("surface", 0, |scene| scene.surface(1.0, side(200_000), (-0.15, 0.15), Colormap::Viridis, |x, y| wave(x, y, 0.0)));
        scene.arrow([0.0; 3], [time.cos(), time.sin(), 0.5], egui::Color32::RED, 3.0);
      });
    });
    for count in [100_000, 500_000, 5_000_000] {
      let samples = Samples::from(signal(count));
      bench.add(format!("2d line {count} Samples"), false, move |ui, _time| {
        Chart2D::new("samples").line("Signal", &samples).show(ui);
      });
    }
    let samples = Samples::from(cloud(500_000));
    bench.add("2d scatter 500000 Samples", false, move |ui, _time| {
      Chart2D::new("samples").scatter("Cloud", &samples).show(ui);
    });
    let mut samples = Samples::from(signal(500_000));
    bench.add("2d live 500000 Samples, 1000 new per frame", false, move |ui, _time| {
      for _ in 0..1_000 {
        let index = samples.len() as f64;
        samples.push(index * 2e-4, (index * 2.4e-4).sin());
      }
      Chart2D::new("live").line("Signal", &samples).show(ui);
    });

    bench.scenarios.retain(|scenario| scenario.name.contains(only));
    bench
  }
}
