//! [`Samples`]: a long recording for charts, kept in the app's state and passed to [`Chart2D`](crate::Chart2D) by reference. It keeps the lowest and highest value of every block of points, so drawing a line costs about the same for ten thousand points as for ten million, and its mean and standard deviation are always ready.
//!
//! ```ignore
//! // In the app's state:
//! signal: Samples,
//! // When data arrives:
//! self.signal.push(time, value);
//! // Every frame:
//! Chart2D::new("signal").line("Signal", &self.signal).show(ui);
//! ```
//!
//! A slice or a `Vec` also works in a chart, but then every point is read again in every frame.



use std::ops::{Deref, Range};

use crate::charts::Statistics;
use crate::utils::constants::{SAMPLES_BLOCK_SIZES, SAMPLES_NO_LIMITS, SAMPLES_SCAN_LANES};
use crate::utils::ids::next_unique_id;





// ==================== FUNCTIONS ====================
/// Lowest and highest point of `range`, reading every point: first the values, several at once, then where they are. That is about four times faster than keeping the indices on the way.
pub(crate) fn scan_extremes(points: &[[f64; 2]], range: Range<usize>) -> Extremes {
  let start = range.start;
  let values = &points[range];
  let mut lows = [f64::INFINITY; SAMPLES_SCAN_LANES];
  let mut highs = [f64::NEG_INFINITY; SAMPLES_SCAN_LANES];
  let mut include = |lane: usize, value: f64| {
    // NaN compares as false, so it is skipped.
    lows[lane] = if value < lows[lane] {
      value
    } else {
      lows[lane]
    };
    highs[lane] = if value > highs[lane] {
      value
    } else {
      highs[lane]
    };
  };
  let (chunks, rest) = values.as_chunks::<SAMPLES_SCAN_LANES>();
  for chunk in chunks {
    for (lane, point) in chunk.iter().enumerate() {
      include(lane, point[1]);
    }
  }
  for point in rest {
    include(0, point[1]);
  }
  let low = lows.into_iter().fold(f64::INFINITY, f64::min);
  let high = highs.into_iter().fold(f64::NEG_INFINITY, f64::max);

  if low.is_finite() && high.is_finite() {
    let index_of = |value: f64| start + values.iter().position(|point| point[1] == value).unwrap_or_default();
    return Extremes { low, high, low_index: index_of(low), high_index: index_of(high) };
  }
  // Infinite values among them, or nothing finite: rare, so one by one.
  let mut extremes = Extremes::EMPTY;
  for (index, point) in values.iter().enumerate() {
    extremes.include(point[1], start + index);
  }
  extremes
}


/// Widens `limits` (\[lowest x, y\], \[highest x, y\]) to include the finite coordinates of `point`.
#[inline]
fn include_limits(limits: &mut [[f64; 2]; 2], point: [f64; 2]) {
  for axis in 0..2 {
    if point[axis].is_finite() {
      limits[0][axis] = limits[0][axis].min(point[axis]);
      limits[1][axis] = limits[1][axis].max(point[axis]);
    }
  }
}


/// Lowest and highest finite x and y of `points`.
pub(crate) fn scan_limits(points: &[[f64; 2]]) -> [[f64; 2]; 2] {
  let mut limits = SAMPLES_NO_LIMITS;
  for point in points {
    include_limits(&mut limits, *point);
  }
  limits
}



// ==================== STRUCTS ====================
/// Lowest and highest finite value of some points, and where they are. The first one wins between equal values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Extremes {
  low: f64,
  high: f64,
  pub(crate) low_index: usize,
  pub(crate) high_index: usize,
}


impl Extremes {
  const EMPTY: Extremes = Extremes { low: f64::INFINITY, high: f64::NEG_INFINITY, low_index: usize::MAX, high_index: usize::MAX };


  /// Whether there was no finite value.
  pub(crate) fn is_empty(&self) -> bool {
    self.low_index == usize::MAX
  }


  #[inline]
  fn include(&mut self, value: f64, index: usize) {
    // Not finite (a gap in the data): never an extreme. Written as one comparison because this runs once per point.
    if value.abs() >= f64::INFINITY {
      return;
    }
    if value < self.low {
      self.low = value;
      self.low_index = index;
    }
    if value > self.high {
      self.high = value;
      self.high_index = index;
    }
  }


  fn merge(&mut self, other: &Extremes) {
    if other.low < self.low {
      self.low = other.low;
      self.low_index = other.low_index;
    }
    if other.high > self.high {
      self.high = other.high;
      self.high_index = other.high_index;
    }
  }
}


/// Points (\[x, y\]) that grow at the end, with their extremes and statistics kept up to date. Reads like a slice.
#[derive(Debug)]
pub struct Samples {
  /// With the number of points it says whether the contents changed: they only grow, and clearing them gives a new id.
  id: u64,
  points: Vec<[f64; 2]>,
  /// Extremes of each block, per level of `SAMPLES_BLOCK_SIZES`.
  levels: [Vec<Extremes>; SAMPLES_BLOCK_SIZES.len()],
  sorted: bool,
  limits: [[f64; 2]; 2],
  /// Running mean and sum of squared deviations of the finite values (Welford's method).
  count: usize,
  mean: f64,
  squares: f64,
}


impl Samples {
  pub fn new() -> Self {
    Samples {
      id: next_unique_id(),
      points: Vec::new(),
      levels: Default::default(),
      sorted: true,
      limits: SAMPLES_NO_LIMITS,
      count: 0,
      mean: 0.0,
      squares: 0.0,
    }
  }


  /// Adds a point at the end. A chart draws long lines fast only while x never decreases.
  pub fn push(&mut self, x: f64, y: f64) {
    let index = self.points.len();
    if self.points.last().is_some_and(|last| !matches!(last[0].partial_cmp(&x), Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal))) {
      self.sorted = false;
    }
    self.points.push([x, y]);
    include_limits(&mut self.limits, [x, y]);

    for (level, size) in self.levels.iter_mut().zip(SAMPLES_BLOCK_SIZES) {
      let block = index / size;
      if level.len() == block {
        level.push(Extremes::EMPTY);
      }
      level[block].include(y, index);
    }

    if y.is_finite() {
      self.count += 1;
      let deviation = y - self.mean;
      self.mean += deviation / self.count as f64;
      self.squares += deviation * (y - self.mean);
    }
  }


  /// Removes every point, keeping the memory for new ones.
  pub fn clear(&mut self) {
    self.points.clear();
    for level in &mut self.levels {
      level.clear();
    }
    self.id = next_unique_id();
    self.sorted = true;
    self.limits = SAMPLES_NO_LIMITS;
    self.count = 0;
    self.mean = 0.0;
    self.squares = 0.0;
  }


  /// Whether x never decreases.
  pub fn is_sorted(&self) -> bool {
    self.sorted
  }


  /// Mean and standard deviation of the finite y values, without reading them again; `None` when there are none.
  pub fn statistics(&self) -> Option<Statistics> {
    if self.count == 0 {
      return None;
    }
    let std_dev = (self.squares / (self.count - 1).max(1) as f64).sqrt();
    Some(Statistics { count: self.count, mean: self.mean, std_dev })
  }


  /// Changes whenever the points do.
  pub(crate) fn revision(&self) -> (u64, usize) {
    (self.id, self.points.len())
  }


  /// Lowest and highest finite x and y.
  pub(crate) fn limits(&self) -> [[f64; 2]; 2] {
    self.limits
  }


  /// Lowest and highest point of `range`: whole blocks where they fit, single points at the ends.
  pub(crate) fn extremes(&self, range: Range<usize>) -> Extremes {
    let first_block = range.start.next_multiple_of(SAMPLES_BLOCK_SIZES[0]).min(range.end);
    let mut extremes = scan_extremes(&self.points, range.start..first_block);

    let mut index = first_block;
    while (index + SAMPLES_BLOCK_SIZES[0]) <= range.end {
      // Largest block that starts here and ends within the range; the first level always does.
      let level = SAMPLES_BLOCK_SIZES.iter().rposition(|size| index.is_multiple_of(*size) && ((index + size) <= range.end)).unwrap_or(0);
      extremes.merge(&self.levels[level][index / SAMPLES_BLOCK_SIZES[level]]);
      index += SAMPLES_BLOCK_SIZES[level];
    }
    extremes.merge(&scan_extremes(&self.points, index..range.end));
    extremes
  }
}


impl Clone for Samples {
  /// The copy gets its own id: both can grow in different ways from here.
  fn clone(&self) -> Self {
    Samples { id: next_unique_id(), points: self.points.clone(), levels: self.levels.clone(), ..*self }
  }
}


impl Default for Samples {
  fn default() -> Self {
    Self::new()
  }
}


impl Deref for Samples {
  type Target = [[f64; 2]];


  fn deref(&self) -> &Self::Target {
    &self.points
  }
}


impl Extend<[f64; 2]> for Samples {
  fn extend<T: IntoIterator<Item = [f64; 2]>>(&mut self, points: T) {
    for [x, y] in points {
      self.push(x, y);
    }
  }
}


impl FromIterator<[f64; 2]> for Samples {
  fn from_iter<T: IntoIterator<Item = [f64; 2]>>(points: T) -> Self {
    let mut samples = Samples::new();
    samples.extend(points);
    samples
  }
}


impl From<Vec<[f64; 2]>> for Samples {
  fn from(points: Vec<[f64; 2]>) -> Self {
    points.into_iter().collect()
  }
}
