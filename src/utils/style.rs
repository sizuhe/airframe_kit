//! Look shared by several components: the size of icon buttons, the accent wash on hovered headers and tabs, and the colours of items that can be selected.



use eframe::egui::{Color32, Ui, Vec2};

use crate::theme::{Palette, Theme, tint};
use crate::utils::constants::{HOVER_TINT_FACTOR, ICON_BUTTON_PADDING};





// ==================== FUNCTIONS ====================
/// Size of an icon button around an icon of `icon_size` \[px\].
pub fn icon_button_size(icon_size: f32) -> Vec2 {
  Vec2::splat(icon_size) + ICON_BUTTON_PADDING
}


/// Light accent wash on hovered tabs, accordion headers and the clickable window title.
pub fn hover_wash(colors: &Palette, theme: &Theme) -> Color32 {
  tint(colors.accent, theme.accent_tint * HOVER_TINT_FACTOR)
}


/// Fill and content colour of an icon button or sidebar item: the accent while selected, egui's hover fill while hovered, no fill otherwise.
pub fn item_colors(ui: &Ui, colors: &Palette, selected: bool, hovered: bool) -> (Color32, Color32) {
  if selected {
    (colors.accent, colors.on_accent)
  } else if hovered {
    (ui.visuals().widgets.hovered.weak_bg_fill, colors.text_strong)
  } else {
    (Color32::TRANSPARENT, colors.text)
  }
}
