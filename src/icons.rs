//! Icon constants: the Phosphor icon font (regular weight), re-exported so apps write `airframe_kit::icons::CUBE`, plus [`paint`] to draw an icon exactly centred and [`paint_label`] to draw an icon and a text centred together.
//!
//! [`Theme::install`](crate::Theme::install) adds the font to egui, so an icon can also go in any text: `format!("{} Save", icons::FLOPPY_DISK)`. Browse the icons at <https://phosphoricons.com>.



pub use egui_phosphor::regular::*;

use std::sync::Arc;

use eframe::egui;
use egui::{Align, Color32, FontId, Galley, Painter, Pos2, Rect};

use crate::utils::constants::{ICON_LABEL_GAP, ICON_PRIVATE_USE};
// Public name of the icon-to-text gap, kept for apps that use it.
pub use crate::utils::constants::ICON_LABEL_GAP as LABEL_GAP;





// ==================== FUNCTIONS ====================
/// Union of the drawn areas (ink) of a galley's glyphs, relative to the galley origin; the whole galley when it draws nothing.
fn ink_rect(galley: &Galley) -> Rect {
  let mut ink = Rect::NOTHING;
  for row in &galley.rows {
    for glyph in &row.glyphs {
      let min = row.pos + glyph.pos.to_vec2() + glyph.uv_rect.offset;
      ink = ink.union(Rect::from_min_size(min, glyph.uv_rect.size));
    }
  }
  if ink.is_positive() {
    ink
  } else {
    galley.rect
  }
}


/// Height from the top of a line of `font` text to the middle of its capital letters \[px\]. Text looks centred when this point is on the middle line: the middle of the line box sits lower, because the box also holds accents and descenders.
pub fn cap_middle(painter: &Painter, font: &FontId) -> f32 {
  // egui caches the layout, so measuring "H" every frame costs a hash lookup.
  ink_rect(&painter.layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE)).center().y
}


/// How far the middle of `font`'s capitals sits above the middle of its line box \[px\]. Move text that egui centres by its line box (e.g. in a `TextEdit`) down by this much to centre it by its capitals.
pub fn cap_offset(painter: &Painter, font: &FontId) -> f32 {
  let galley = painter.layout_no_wrap("H".to_owned(), font.clone(), Color32::WHITE);
  galley.rect.center().y - ink_rect(&galley).center().y
}


/// Draws `icon` at `size` \[px\] with the centre of its visible shape (ink) at `center`, and returns the ink rectangle.
///
/// Text layout centres a glyph's line box, not its shape: icons then sit a little off, differently at each size. Centring the ink puts every icon in the middle of its button or row, whatever its size.
pub fn paint(painter: &Painter, center: Pos2, icon: &str, size: f32, color: Color32) -> Rect {
  let galley = painter.layout_no_wrap(icon.to_string(), FontId::proportional(size), color);
  let ink = ink_rect(&galley);

  let origin = center - ink.center().to_vec2();
  painter.galley(origin, galley, color);
  ink.translate(origin.to_vec2())
}


/// Splits a label that starts with an icon (e.g. `format!("{SUN} Light")`) into the icon and the rest of the text, so they can be centred separately with [`paint_label`]. Icons are the font's private-use characters.
pub fn split_icon(label: &str) -> (Option<&str>, &str) {
  match label.chars().next() {
    Some(first) if ICON_PRIVATE_USE.contains(&first) => {
      let end = first.len_utf8();
      (Some(&label[..end]), label[end..].trim_start())
    }
    _ => (None, label),
  }
}


/// Text laid out for [`paint_label`], and the width of the optional icon (with its size \[px\]) and the text together \[px\].
pub fn label_layout(painter: &Painter, icon: Option<(&str, f32)>, text: &str, font: &FontId, color: Color32) -> (Arc<Galley>, f32) {
  let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), color);
  let icon_width = match (icon, text.is_empty()) {
    (Some((_, size)), true) => size,
    (Some((_, size)), false) => size + ICON_LABEL_GAP,
    (None, _) => 0.0,
  };
  let width = icon_width + galley.size().x;
  (galley, width)
}


/// Draws an optional icon (with its size \[px\]) followed by a text on the middle line of `rect`: the text centred by its capitals ([`cap_middle`]), the icon by its ink ([`paint`]), so both look centred and level. `align` places the group at the left edge, the centre or the right edge of `rect`.
pub fn paint_label(painter: &Painter, rect: Rect, align: Align, icon: Option<(&str, f32)>, text: &str, font: &FontId, color: Color32) {
  let (galley, width) = label_layout(painter, icon, text, font, color);
  let middle = rect.center().y;
  let mut left = match align {
    Align::Min => rect.left(),
    Align::Center => rect.center().x - (width / 2.0),
    Align::Max => rect.right() - width,
  };

  if let Some((icon, size)) = icon {
    paint(painter, Pos2::new(left + (size / 2.0), middle), icon, size, color);
    left += size + ICON_LABEL_GAP;
  }
  if !text.is_empty() {
    painter.galley(Pos2::new(left, middle - cap_middle(painter, font)), galley, color);
  }
}
