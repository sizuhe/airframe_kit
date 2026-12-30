//! Unique numbers, to tell apart versions of data that could otherwise look the same (a [`Samples`](crate::Samples) after it was cleared, a new upload of a 3D layer).



use std::sync::atomic::{AtomicU64, Ordering};





// ==================== FUNCTIONS ====================
/// A number not given before in this run of the program; never 0.
pub fn next_unique_id() -> u64 {
  static NEXT: AtomicU64 = AtomicU64::new(1);
  NEXT.fetch_add(1, Ordering::Relaxed)
}
