//! Performance readout: [`FrameStats`] keeps a smoothed CPU time per frame and frame rate, and can print them once a second.
//!
//! ```ignore
//! // In App::ui, first thing:
//! self.stats.update(ui, frame);
//! ui.weak(self.stats.label());    // e.g. "4.2 ms · 144 fps"
//! ```
//!
//! Set the environment variable `AIRFRAME_FRAME_LOG` to print one line per second (frames per second and CPU time per frame), e.g. to compare builds.



use eframe::egui;





// ==================== CONSTANTS ====================
/// Weight of the newest frame in the smoothed values (0 to 1).
const SMOOTHING: f64 = 0.1;

/// Environment variable that turns on the once-a-second log.
pub const LOG_VARIABLE: &str = "AIRFRAME_FRAME_LOG";



// ==================== STRUCTS ====================
/// Smoothed frame statistics.
#[derive(Debug, Clone, Default)]
pub struct FrameStats {
  /// CPU time of the last frames: `App::ui`, tessellation and submitting the draw, without the wait for vsync \[ms\].
  pub cpu_ms: f64,
  /// Frames per second over the last frames.
  pub fps: f64,
  log_frames: u32,
  log_cpu_ms: f64,
  log_start: f64,
  last_time: Option<f64>,
}


impl FrameStats {
  pub fn new() -> Self {
    Self::default()
  }


  /// Records the previous frame. Call it once per frame. It does not request repaints: when nothing changes the app stays idle.
  pub fn update(&mut self, ui: &egui::Ui, frame: &eframe::Frame) {
    let now = ui.input(|input| input.time);
    if let Some(last) = self.last_time {
      let step = now - last;
      if step > 0.0 {
        self.fps = ((1.0 - SMOOTHING) * self.fps) + (SMOOTHING / step);
      }
    }
    self.last_time = Some(now);

    let Some(cpu) = frame.info().cpu_usage else {
      return;
    };
    let ms = (cpu as f64) * 1e3;
    self.cpu_ms = ((1.0 - SMOOTHING) * self.cpu_ms) + (SMOOTHING * ms);

    if std::env::var_os(LOG_VARIABLE).is_none() {
      return;
    }
    self.log_frames += 1;
    self.log_cpu_ms += ms;
    let elapsed = now - self.log_start;
    if elapsed >= 1.0 {
      println!("fps {:.0}  cpu {:.2} ms/frame", self.log_frames as f64 / elapsed, self.log_cpu_ms / self.log_frames as f64);
      (self.log_frames, self.log_cpu_ms, self.log_start) = (0, 0.0, now);
    }
  }


  /// Short text for a status bar, e.g. `"4.2 ms · 144 fps"`.
  pub fn label(&self) -> String {
    format!("{:.1} ms · {:.0} fps", self.cpu_ms, self.fps)
  }
}
