//! Layout of the docks and their look, on [`egui_dock`]. The docks themselves are [`DockGroup`](crate::DockGroup): a [`DockLayout`] is the layout a dock starts with, built with its splits.
//!
//! ```ignore
//! let mut layout = DockLayout::new(vec![Panel::Parameters]);
//! let [_, chart] = layout.main_surface_mut().split_right(NodeIndex::root(), 0.35, vec![Panel::Chart]);
//! layout.main_surface_mut().split_below(chart, 0.6, vec![Panel::Table, Panel::Notes]);
//! ```
//!
//! For anything [`DockGroup`](crate::DockGroup) does not cover, use `egui_dock` directly: it is re-exported as [`egui_dock`], [`style`] gives it Airframe's look, and `show_clipped` keeps it inside a scroll area.



use eframe::egui;
use egui::layers::ShapeIdx;
use egui::{CornerRadius, Margin, Stroke, Ui};

pub use egui_dock;
pub use egui_dock::{DockState as DockLayout, NodeIndex, SurfaceIndex};

use crate::theme::{Theme, palette, tint};
use crate::utils::constants::{BORDER_WIDTH, DOCK_DROP_HIGHLIGHT, DOCK_GAP, DOCK_TAB_BAR_HEIGHT};





// ==================== FUNCTIONS ====================
/// Airframe's look for an `egui_dock` area: each panel is a card whose tab bar is its header, the gaps show the background, and the drop target of a dragged panel is tinted with the accent.
pub fn style(ui: &Ui) -> egui_dock::Style {
  let colors = palette(ui);
  let theme = Theme::get(ui.ctx());
  let top = CornerRadius { nw: theme.radius, ne: theme.radius, sw: 0, se: 0 };
  let tab_corners = CornerRadius { nw: theme.radius_small, ne: theme.radius_small, sw: 0, se: 0 };
  let mut style = egui_dock::Style::from_egui(ui.style());

  style.dock_area_padding = None;
  style.main_surface_border_stroke = Stroke::NONE;

  style.separator.width = DOCK_GAP;
  style.separator.color_idle = colors.background;
  style.separator.color_hovered = colors.border;
  style.separator.color_dragged = colors.accent;

  style.tab_bar.bg_fill = colors.surface;
  style.tab_bar.height = DOCK_TAB_BAR_HEIGHT;
  style.tab_bar.corner_radius = top;
  style.tab_bar.hline_color = colors.border;

  // Active tab: the card colour, open into the body. Others: a control fill, darker or lighter on hover.
  for (state, fill, text) in [
    (&mut style.tab.active, colors.surface, colors.text_strong),
    (&mut style.tab.focused, colors.surface, colors.text_strong),
    (&mut style.tab.inactive, colors.control, colors.text),
    (&mut style.tab.hovered, colors.control_hover, colors.text_strong),
  ] {
    state.bg_fill = fill;
    state.text_color = text;
    state.outline_color = colors.border;
    state.corner_radius = tab_corners;
  }
  style.tab.hline_below_active_tab_name = false;
  style.tab.tab_body.bg_fill = colors.surface;
  style.tab.tab_body.stroke = Stroke::new(BORDER_WIDTH, colors.border);
  style.tab.tab_body.corner_radius = CornerRadius { nw: 0, ne: 0, sw: theme.radius, se: theme.radius };
  style.tab.tab_body.inner_margin = Margin::same(theme.card_margin);

  style.buttons.close_tab_color = colors.text_weak;
  style.buttons.close_tab_active_color = colors.text_strong;
  style.buttons.close_tab_bg_fill = colors.control_hover;

  style.overlay.selection_color = tint(colors.accent, DOCK_DROP_HIGHLIGHT);
  style.overlay.button_color = colors.control;
  style.overlay.button_border_stroke = Stroke::new(BORDER_WIDTH, colors.border);
  style.overlay.hovered_leaf_highlight.color = tint(colors.accent, theme.accent_tint);
  style.overlay.hovered_leaf_highlight.stroke = Stroke::new(BORDER_WIDTH, colors.accent);
  style.overlay.hovered_leaf_highlight.corner_radius = CornerRadius::same(theme.radius);

  style
}


/// Draws `show` (an `egui_dock` area) clipped to what `ui` shows. `egui_dock` clips each panel to its own rectangle only, so inside a scroll area a dock scrolled under a bar would be painted over it.
pub fn show_clipped<R>(ui: &mut Ui, show: impl FnOnce(&mut Ui) -> R) -> R {
  let visible = ui.clip_rect();
  let layer = ui.layer_id();
  let first = ui.ctx().graphics(|graphics| graphics.get(layer).map_or(0, |list| list.next_idx().0));
  let inner = show(ui);
  ui.ctx().graphics_mut(|graphics| {
    let list = graphics.entry(layer);
    for index in first..list.next_idx().0 {
      list.mutate_shape(ShapeIdx(index), |shape| shape.clip_rect = shape.clip_rect.intersect(visible));
    }
  });
  inner
}
