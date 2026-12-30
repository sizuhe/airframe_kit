//! Orbit camera: turns around a target point, with Z up. Turns world points into screen points with perspective.



use eframe::egui;
use egui::{Pos2, Rect};

use crate::scene::math::{Vec3, add, dot, norm, scale, sub};
use crate::utils::constants::{CAMERA_DISTANCE, CAMERA_NEAREST_GAP, CAMERA_PITCH_DEFAULT, CAMERA_PITCH_LIMIT, CAMERA_YAW_DEFAULT, CAMERA_ZOOM_RANGE};





// ==================== STRUCTS ====================
/// Camera orbiting a target point, Z axis up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
  /// Point the camera looks at and turns around \[world units\].
  pub target: Vec3,
  /// Rotation around the vertical (Z) axis \[rad\].
  pub yaw: f64,
  /// Elevation above the horizontal plane \[rad\], kept within ±[`OrbitCamera::PITCH_LIMIT`].
  pub pitch: f64,
  /// Zoom factor: 1 makes a scene of the given extent fill the view.
  pub zoom: f64,
  /// Camera distance in scene extents: smaller gives stronger perspective, `f64::INFINITY` an orthographic view.
  pub distance: f64,
  /// View the camera returns to on [`OrbitCamera::reset`] (double-click in [`Scene3D`](crate::Scene3D)).
  home: (Vec3, f64, f64),
}


impl OrbitCamera {
  /// Largest elevation, just short of straight up or down \[rad\].
  pub const PITCH_LIMIT: f64 = CAMERA_PITCH_LIMIT;
  /// Allowed zoom range.
  pub const ZOOM_RANGE: (f64, f64) = CAMERA_ZOOM_RANGE;


  /// Camera looking at the origin from `yaw` and `pitch` \[rad\]; that is also its home view.
  pub fn new(yaw: f64, pitch: f64) -> Self {
    OrbitCamera {
      target: [0.0; 3],
      yaw,
      pitch,
      zoom: 1.0,
      distance: CAMERA_DISTANCE,
      home: ([0.0; 3], yaw, pitch),
    }
  }


  /// Back to the home view and zoom 1.
  pub fn reset(&mut self) {
    (self.target, self.yaw, self.pitch) = self.home;
    self.zoom = 1.0;
  }


  /// Turns the camera by `yaw` and `pitch` \[rad\].
  pub fn rotate(&mut self, yaw: f64, pitch: f64) {
    self.yaw += yaw;
    self.pitch = (self.pitch + pitch).clamp(-Self::PITCH_LIMIT, Self::PITCH_LIMIT);
  }


  /// Multiplies the zoom by `factor`, within [`OrbitCamera::ZOOM_RANGE`].
  pub fn zoom_by(&mut self, factor: f64) {
    self.zoom = (self.zoom * factor).clamp(Self::ZOOM_RANGE.0, Self::ZOOM_RANGE.1);
  }


  /// Screen scale at the target \[px per world unit\], where a scene of half-size `extent` fills the shorter side of `rect`.
  pub fn pixels_per_unit(&self, rect: Rect, extent: f64) -> f64 {
    self.zoom * ((rect.width().min(rect.height()) as f64) * 0.5) / extent
  }


  /// World directions \[unit vectors\] that point right and up on the screen.
  pub fn screen_axes(&self) -> (Vec3, Vec3) {
    let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
    let (sin_pitch, cos_pitch) = self.pitch.sin_cos();

    ([cos_yaw, sin_yaw, 0.0], [-sin_yaw * sin_pitch, cos_yaw * sin_pitch, cos_pitch])
  }


  /// World direction \[unit vector\] from the target towards the camera.
  pub fn toward_camera(&self) -> Vec3 {
    let (sin_yaw, cos_yaw) = self.yaw.sin_cos();
    let (sin_pitch, cos_pitch) = self.pitch.sin_cos();

    [sin_yaw * cos_pitch, -cos_yaw * cos_pitch, sin_pitch]
  }


  /// Moves the target so the scene follows a mouse drag of (`dx`, `dy`) \[px\].
  pub fn pan(&mut self, dx: f64, dy: f64, pixels_per_unit: f64) {
    let (right, up) = self.screen_axes();
    let shift = add(scale(right, -dx / pixels_per_unit), scale(up, dy / pixels_per_unit));
    self.target = add(self.target, shift);
  }


  /// Screen position of `point` and its depth (larger is closer to the camera), for a view centred in `rect` where a scene of half-size `extent` fills the shorter side. `None` when the point is behind the camera.
  pub fn project(&self, point: Vec3, rect: Rect, extent: f64) -> Option<(Pos2, f32)> {
    self.projector(rect, extent).project(point)
  }


  /// The view of this camera in `rect`, for projecting many points: the directions and the scale are calculated once.
  pub(crate) fn projector(&self, rect: Rect, extent: f64) -> Projector {
    let (right, up) = self.screen_axes();
    Projector {
      target: self.target,
      right,
      up,
      toward: self.toward_camera(),
      center: rect.center(),
      pixels_per_unit: self.pixels_per_unit(rect, extent),
      distance: self.distance * extent,
      nearest: CAMERA_NEAREST_GAP * extent,
    }
  }
}


/// An [`OrbitCamera`] in a view of a given size.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Projector {
  target: Vec3,
  right: Vec3,
  up: Vec3,
  toward: Vec3,
  center: Pos2,
  pixels_per_unit: f64,
  /// From the target to the camera \[world units\]; infinite for an orthographic view.
  distance: f64,
  /// Points closer to the camera than this are not drawn \[world units\].
  nearest: f64,
}


impl Projector {
  /// Screen position of `point` and its depth (larger is closer to the camera); `None` behind the camera.
  #[inline]
  pub(crate) fn project(&self, point: Vec3) -> Option<(Pos2, f32)> {
    let point = sub(point, self.target);
    let toward = dot(point, self.toward);

    // Perspective: closer points are drawn bigger. An infinite distance gives an orthographic view.
    let mut scale = self.pixels_per_unit;
    if self.distance.is_finite() {
      let gap = self.distance - toward;
      if gap <= self.nearest {
        return None;
      }
      scale *= self.distance / gap;
    }

    let position = Pos2::new(self.center.x + (dot(point, self.right) * scale) as f32, self.center.y - (dot(point, self.up) * scale) as f32);
    Some((position, toward as f32))
  }


  /// Whether the line of sight through `pixel` passes within `margin` \[px\] of the box from `min` to `max`. Can say yes for a box a little farther away, never no for one that is within.
  pub(crate) fn sees_box(&self, pixel: Pos2, min: Vec3, max: Vec3, margin: f64) -> bool {
    // Line of sight as `start` + t × `direction`: through this point of the plane of the target, away from the camera.
    let across = add(scale(self.right, f64::from(pixel.x - self.center.x) / self.pixels_per_unit), scale(self.up, -f64::from(pixel.y - self.center.y) / self.pixels_per_unit));
    let on_plane = add(self.target, across);
    let mut margin = margin / self.pixels_per_unit;
    let (start, direction) = if self.distance.is_finite() {
      let camera = add(self.target, scale(self.toward, self.distance));
      // A pixel covers more world units farther away: the margin at the farthest corner of the box.
      let farthest = [0, 1, 2].map(|axis| (min[axis] - camera[axis]).abs().max((max[axis] - camera[axis]).abs()));
      margin *= norm(farthest) / self.distance;
      (camera, sub(on_plane, camera))
    } else {
      (on_plane, scale(self.toward, -1.0))
    };

    // The part of the line between each pair of sides; it crosses the box where the three parts overlap.
    let mut enter = f64::NEG_INFINITY;
    let mut leave = f64::INFINITY;
    for axis in 0..3 {
      let low = min[axis] - margin - start[axis];
      let high = max[axis] + margin - start[axis];
      if direction[axis] == 0.0 {
        if low > 0.0 || high < 0.0 {
          return false;
        }
        continue;
      }
      let a = low / direction[axis];
      let b = high / direction[axis];
      enter = enter.max(a.min(b));
      leave = leave.min(a.max(b));
    }
    enter <= leave
  }
}


impl Default for OrbitCamera {
  fn default() -> Self {
    Self::new(CAMERA_YAW_DEFAULT, CAMERA_PITCH_DEFAULT)
  }
}
