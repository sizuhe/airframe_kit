//! Time control for animated simulations: [`Playback`] (state: time, playing, speed, loop) and [`PlaybackControls`] (play / pause, restart, time slider, speed, loop).
//!
//! ```ignore
//! // Every frame:
//! playback.advance(ui.ctx());                     // moves the time while playing
//! ui.add(PlaybackControls::new(&mut playback));
//! let state = simulation.at(playback.time);        // the app computes its state at that time
//! ```



use eframe::egui;
use egui::{Response, RichText, Ui, Widget};

use crate::buttons::IconButton;
use crate::icons::{PAUSE, PLAY, REPEAT, SKIP_BACK};
use crate::utils::constants::{PLAYBACK_ID, PLAYBACK_MAX_STEP, PLAYBACK_SPEED_WIDTH, PLAYBACK_SPEEDS, TEXT_SIZE_CAPTION};





// ==================== FUNCTIONS ====================
/// Valid playback speed: negative speeds become 0 (time does not run backwards), and NaN or infinite speeds become 0 too, because they would make the time NaN.
fn clamp_speed(speed: f64) -> f64 {
  if !speed.is_finite() {
    return 0.0;
  }
  speed.max(0.0)
}



// ==================== STRUCTS ====================
/// Simulation time and how it advances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Playback {
  /// Current time \[s of simulation\].
  pub time: f64,
  /// End time \[s\].
  pub duration: f64,
  pub playing: bool,
  /// Simulation seconds per real second. `advance` clamps it to 0 or more (NaN and infinite become 0), and pauses at 0.
  pub speed: f64,
  /// Starts again at 0 after the end instead of stopping.
  pub looping: bool,
}


impl Playback {
  /// Stopped at 0, looping, real-time speed.
  pub fn new(duration: f64) -> Self {
    Playback {
      time: 0.0,
      duration: duration.max(f64::EPSILON),
      playing: false,
      speed: 1.0,
      looping: true,
    }
  }


  /// Advances the time by this frame's duration while playing, and keeps egui redrawing. Returns whether the time changed. Call it once per frame. At speed 0 it pauses, so it does not redraw.
  pub fn advance(&mut self, ctx: &egui::Context) -> bool {
    self.speed = clamp_speed(self.speed);
    if self.speed == 0.0 {
      self.playing = false;
    }
    if !self.playing {
      return false;
    }

    let step = (ctx.input(|input| input.stable_dt) as f64).min(PLAYBACK_MAX_STEP);
    self.time += step * self.speed;
    if self.time >= self.duration {
      if self.looping {
        self.time %= self.duration;
      } else {
        self.time = self.duration;
        self.playing = false;
      }
    }

    ctx.request_repaint();
    true
  }


  /// Back to time 0, keeping the play state.
  pub fn restart(&mut self) {
    self.time = 0.0;
  }


  /// Progress from 0 (start) to 1 (end).
  pub fn fraction(&self) -> f64 {
    self.time / self.duration
  }
}


/// Row of playback controls: restart, play / pause, time slider with the time, speed and loop.
#[must_use = "add it with `ui.add(controls)`"]
pub struct PlaybackControls<'a> {
  playback: &'a mut Playback,
  unit: String,
  /// Speeds offered by the speed picker \[simulation seconds per real second\].
  speeds: &'a [f64],
  /// Identity of the speed picker, so several controls can share a parent.
  id_salt: egui::IdSalt,
}


impl<'a> PlaybackControls<'a> {
  pub fn new(playback: &'a mut Playback) -> Self {
    PlaybackControls {
      playback,
      unit: "s".into(),
      speeds: &PLAYBACK_SPEEDS,
      id_salt: egui::IdSalt::new(PLAYBACK_ID),
    }
  }


  /// Unit of the shown time (`"s"` by default).
  pub fn unit(mut self, unit: impl Into<String>) -> Self {
    self.unit = unit.into();
    self
  }


  /// Speeds offered by the speed picker (\[simulation seconds per real second\], 0.1, 0.25, 0.5, 1, 2 and 4 by default), for simulations much slower or faster than real time. Negative, NaN and infinite speeds are shown and used as 0.
  pub fn speeds(mut self, speeds: &'a [f64]) -> Self {
    self.speeds = speeds;
    self
  }


  /// Identity of the controls. Needed when several controls share a parent.
  pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
    self.id_salt = egui::IdSalt::new(id_salt);
    self
  }
}


impl Widget for PlaybackControls<'_> {
  fn ui(self, ui: &mut Ui) -> Response {
    let playback = self.playback;

    // Two rows, so it fits narrow panels: buttons, time, speed and loop on top; the time slider under them, full width.
    ui.vertical(|ui| {
      ui.horizontal(|ui| {
        if ui.add(IconButton::new(SKIP_BACK).tooltip("Restart")).clicked() {
          playback.restart();
        }

        let (icon, tooltip) = if playback.playing {
          (PAUSE, "Pause")
        } else {
          (PLAY, "Play")
        };
        if ui.add(IconButton::new(icon).tooltip(tooltip)).clicked() {
          // Playing again from the end of a non-looping run starts over.
          if !playback.playing && playback.time >= playback.duration {
            playback.restart();
          }
          // At speed 0 it stays paused, the same as `advance` does.
          playback.playing = !playback.playing && (clamp_speed(playback.speed) > 0.0);
        }

        ui.label(RichText::new(format!("{:.2} / {:.2} {}", playback.time, playback.duration, self.unit)).monospace().size(TEXT_SIZE_CAPTION));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          if ui.add(IconButton::new(REPEAT).selected(playback.looping).tooltip("Loop")).clicked() {
            playback.looping = !playback.looping;
          }
          egui::ComboBox::from_id_salt(self.id_salt)
            .width(PLAYBACK_SPEED_WIDTH)
            .selected_text(format!("{}×", clamp_speed(playback.speed)))
            .show_ui(ui, |ui| {
              for &speed in self.speeds {
                let speed = clamp_speed(speed);
                ui.selectable_value(&mut playback.speed, speed, format!("{speed}×"));
              }
            });
        });
      });

      ui.spacing_mut().slider_width = ui.available_width();
      ui.add(egui::Slider::new(&mut playback.time, 0.0..=playback.duration).show_value(false))
    })
    .inner
  }
}
