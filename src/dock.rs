//! [`Dock`]: freeform layout of the panels inside a page, on [`egui_dock`]. Drag a panel's tab onto another panel to stack them as tabs, onto one of its edges to split it, or out of the dock to float it; drag the gaps between panels to resize them. With [`Dock::docking`] off the layout is locked: panels keep their place and can only be resized.
//!
//! ```ignore
//! // Once (e.g. in the app's constructor): the panels and where they start.
//! let mut layout = DockLayout::new(vec![Panel::Parameters]);
//! let [_, chart] = layout.main_surface_mut().split_right(NodeIndex::root(), 0.35, vec![Panel::Chart]);
//! layout.main_surface_mut().split_below(chart, 0.6, vec![Panel::Table, Panel::Notes]);
//! // Every frame:
//! Dock::new("page", &mut self.layout).docking(self.docking).show(ui, |panel| panel.title(), |ui, panel| match panel { ... });
//! ```
//!
//! The layout is the app's own state, so it survives page changes and panels can hold data. Titles must be unique within a dock (they identify the panels). For anything this wrapper does not cover, use `egui_dock` directly: it is re-exported as [`egui_dock`], and [`style`] gives it Airframe's look.



use std::marker::PhantomData;

use eframe::egui;
use egui::{CornerRadius, Margin, Stroke, Ui, WidgetText};

pub use egui_dock;
pub use egui_dock::{DockState as DockLayout, NodeIndex, SurfaceIndex};

use crate::theme::{Theme, palette, tint};





// ==================== CONSTANTS ====================
/// Height of the tab bar on top of each panel \[px\].
const TAB_BAR_HEIGHT: f32 = 32.0;

/// Gap between panels, which is also the handle that resizes them \[px\].
const GAP: f32 = 10.0;

/// Opacity of the accent over the area a dragged panel will take (0 to 1).
const DROP_HIGHLIGHT: f32 = 0.35;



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

  style.separator.width = GAP;
  style.separator.color_idle = colors.background;
  style.separator.color_hovered = colors.border;
  style.separator.color_dragged = colors.accent;

  style.tab_bar.bg_fill = colors.surface;
  style.tab_bar.height = TAB_BAR_HEIGHT;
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
  style.tab.tab_body.stroke = Stroke::new(1.0, colors.border);
  style.tab.tab_body.corner_radius = CornerRadius { nw: 0, ne: 0, sw: theme.radius, se: theme.radius };
  style.tab.tab_body.inner_margin = Margin::same(theme.card_margin);

  style.buttons.close_tab_color = colors.text_weak;
  style.buttons.close_tab_active_color = colors.text_strong;
  style.buttons.close_tab_bg_fill = colors.control_hover;

  style.overlay.selection_color = tint(colors.accent, DROP_HIGHLIGHT);
  style.overlay.button_color = colors.control;
  style.overlay.button_border_stroke = Stroke::new(1.0, colors.border);
  style.overlay.hovered_leaf_highlight.color = tint(colors.accent, theme.accent_tint);
  style.overlay.hovered_leaf_highlight.stroke = Stroke::new(1.0, colors.accent);
  style.overlay.hovered_leaf_highlight.corner_radius = CornerRadius::same(theme.radius);

  style
}



// ==================== STRUCTS ====================
/// Freeform dock of panels: drag tabs to rearrange, split and float them, or lock the layout with [`Dock::docking`].
#[must_use = "call `.show(ui, |panel| title, |ui, panel| contents)`"]
pub struct Dock<'a, Panel> {
  id: egui::IdSalt,
  layout: &'a mut DockLayout<Panel>,
  docking: bool,
  closable: bool,
}


/// Adapter from the two closures of [`Dock::show`] to `egui_dock`'s tab viewer.
struct Viewer<Panel, Title, Contents> {
  dock_id: egui::Id,
  title: Title,
  contents: Contents,
  closable: bool,
  panel: PhantomData<fn(&mut Panel)>,
}


impl<Panel, Title, Contents> egui_dock::TabViewer for Viewer<Panel, Title, Contents>
where
  Title: FnMut(&Panel) -> String,
  Contents: FnMut(&mut Ui, &mut Panel),
{
  type Tab = Panel;


  fn id(&mut self, panel: &mut Panel) -> egui::Id {
    self.dock_id.with((self.title)(panel))
  }


  fn title(&mut self, panel: &mut Panel) -> WidgetText {
    (self.title)(panel).into()
  }


  fn ui(&mut self, ui: &mut Ui, panel: &mut Panel) {
    (self.contents)(ui, panel);
  }


  fn is_closeable(&self, _panel: &Panel) -> bool {
    self.closable
  }
}


impl<'a, Panel> Dock<'a, Panel> {
  /// `id_salt` must be unique among the docks of the same parent; `layout` is the app's state of this dock.
  pub fn new(id_salt: impl egui::AsIdSalt, layout: &'a mut DockLayout<Panel>) -> Self {
    Dock {
      id: egui::IdSalt::new(id_salt),
      layout,
      docking: true,
      closable: false,
    }
  }


  /// Whether panels can be dragged to other places, tabs or floating windows (default). Off, the layout is locked and only the gaps between panels still resize them.
  pub fn docking(mut self, docking: bool) -> Self {
    self.docking = docking;
    self
  }


  /// Shows a close button on each tab (off by default: a closed panel only comes back if the app adds it again).
  pub fn closable(mut self, closable: bool) -> Self {
    self.closable = closable;
    self
  }


  /// Draws the dock in the remaining space. `title` names a panel (unique within the dock); `contents` draws it.
  pub fn show(self, ui: &mut Ui, title: impl FnMut(&Panel) -> String, contents: impl FnMut(&mut Ui, &mut Panel)) {
    let style = style(ui);
    let id = ui.make_persistent_id(self.id);
    let mut viewer = Viewer { dock_id: id, title, contents, closable: self.closable, panel: PhantomData };

    egui_dock::DockArea::new(self.layout)
      .id(id)
      .style(style)
      .draggable_tabs(self.docking)
      .tab_context_menus(self.docking)
      .show_close_buttons(self.closable)
      .show_leaf_close_all_buttons(self.closable)
      .show_leaf_collapse_buttons(false)
      .show_inside(ui, &mut viewer);
  }
}
