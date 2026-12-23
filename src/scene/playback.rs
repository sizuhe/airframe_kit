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





// ==================== STRUCTS ====================
/// Simulation time and how it advances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Playback {
  /// Current time \[s of simulation\].
  pub time: f64,
  /// End time \[s\].
  pub duration: f64,
  pub playing: bool,
  /// Simulation seconds per real second.
  pub speed: f64,
  /// Starts again at 0 after the end instead of stopping.
  pub looping: bool,
}


impl Playback {
  /// Longest frame step taken into account \[s\]: after a pause or a slow frame the time does not jump.
  const MAX_STEP: f64 = 0.1;
  /// Speeds offered by the controls.
  const SPEEDS: [f64; 6] = [0.1, 0.25, 0.5, 1.0, 2.0, 4.0];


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


  /// Advances the time by this frame's duration while playing, and keeps egui redrawing. Returns whether the time changed. Call it once per frame.
  pub fn advance(&mut self, ctx: &egui::Context) -> bool {
    if !self.playing {
      return false;
    }

    let step = (ctx.input(|input| input.stable_dt) as f64).min(Self::MAX_STEP);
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
}


impl<'a> PlaybackControls<'a> {
  pub fn new(playback: &'a mut Playback) -> Self {
    PlaybackControls {
      playback,
      unit: "s".into(),
    }
  }


  /// Unit of the shown time (`"s"` by default).
  pub fn unit(mut self, unit: impl Into<String>) -> Self {
    self.unit = unit.into();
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
          playback.playing = !playback.playing;
        }

        ui.label(RichText::new(format!("{:.2} / {:.2} {}", playback.time, playback.duration, self.unit)).monospace().size(12.0));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          if ui.add(IconButton::new(REPEAT).selected(playback.looping).tooltip("Loop")).clicked() {
            playback.looping = !playback.looping;
          }
          egui::ComboBox::from_id_salt("playback_speed")
            .width(56.0)
            .selected_text(format!("{}×", playback.speed))
            .show_ui(ui, |ui| {
              for speed in Playback::SPEEDS {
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
