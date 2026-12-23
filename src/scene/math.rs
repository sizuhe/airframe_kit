//! Small 3D vector helpers for the scene. Kept here so Airframe needs no maths crate and does not depend on the app's own vectors.



/// 3D vector or point \[any length unit\].
pub type Vec3 = [f64; 3];





// ==================== FUNCTIONS ====================
pub fn add(a: Vec3, b: Vec3) -> Vec3 {
  [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}


pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
  [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}


pub fn scale(a: Vec3, k: f64) -> Vec3 {
  [a[0] * k, a[1] * k, a[2] * k]
}


pub fn dot(a: Vec3, b: Vec3) -> f64 {
  (a[0] * b[0]) + (a[1] * b[1]) + (a[2] * b[2])
}


pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
  [
    (a[1] * b[2]) - (a[2] * b[1]),
    (a[2] * b[0]) - (a[0] * b[2]),
    (a[0] * b[1]) - (a[1] * b[0]),
  ]
}


pub fn norm(a: Vec3) -> f64 {
  dot(a, a).sqrt()
}


/// Unit vector along `a`; the zero vector stays zero.
pub fn normalize(a: Vec3) -> Vec3 {
  let length = norm(a);
  if length == 0.0 {
    return a;
  }

  scale(a, 1.0 / length)
}
