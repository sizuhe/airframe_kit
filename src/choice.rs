//! [`Choice`]: an enum the user picks from. Implement it once and the enum works in [`Tabs`](crate::Tabs), [`Segmented`](crate::Segmented), [`Select`](crate::Select) and [`Sidebar::pages`](crate::Sidebar::pages) without writing its list of options again.
//!
//! ```ignore
//! impl Choice for Shape {
//!   const ALL: &'static [Shape] = &[Shape::Square, Shape::Circle];
//!   fn label(self) -> &'static str {
//!     match self {
//!       Shape::Square => "Square",
//!       Shape::Circle => "Circle",
//!     }
//!   }
//! }
//!
//! ui.add(Segmented::of(&mut self.shape));
//! ui.add(Select::of("shape", &mut self.shape));
//! ```



use std::borrow::Cow;





// ==================== FUNCTIONS ====================
/// Every value of `T` with its label, as the widgets take them.
pub(crate) fn options<'a, T: Choice>() -> Cow<'a, [(T, &'a str)]> {
  T::ALL.iter().map(|option| (*option, option.label())).collect()
}



// ==================== TRAITS ====================
/// Value picked from a fixed list, usually an enum.
pub trait Choice: Copy + PartialEq + 'static {
  /// Every value, in the order shown.
  const ALL: &'static [Self];


  /// Text shown for the value.
  fn label(self) -> &'static str;


  /// Icon shown where there is room for one (e.g. in a sidebar).
  fn icon(self) -> Option<&'static str> {
    None
  }
}
