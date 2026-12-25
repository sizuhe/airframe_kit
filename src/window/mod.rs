//! Window decorations for apps without the system frame: a drag strip along the top, a title (floating tab or full bar), the window controls (minimise, maximise, close), a corner button, the minimise / maximise animation, resize edges and border.
//!
//! ```ignore
//! // Start-up: no system frame.
//! eframe::run_native(name, airframe::native_options(name, [1200.0, 800.0], [500.0, 400.0]), ...);
//! // Every frame, after the panels (leave `Decorations::TOP_INSET` free at the top of the content):
//! let response = Decorations::new("My app").subtitle("Design").corner_button(icons::CARET_LEFT, "Hide").show(ui, frame, &mut window_state);
//! ```



pub mod snap_layout;

use eframe::egui;
use egui::{Color32, CornerRadius, CursorIcon, FontId, Id, Margin, Pos2, Rect, ResizeDirection, Sense, Shadow, Stroke, StrokeKind, Vec2, ViewportCommand};

use crate::icons;
use crate::theme::{HOVER_DARKEN, Theme, darken, palette, tint};





// ==================== CONSTANTS ====================
/// Height of the title tab or bar \[px\].
const TITLE_HEIGHT: f32 = 40.0;

/// Space on each side of the text in the title tab \[px\].
const TITLE_TAB_PADDING: f32 = 22.0;

/// Font sizes of the title and the subtitle \[px\].
const TITLE_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 11.0;

/// Shadow under the floating tabs.
const TAB_SHADOW: Shadow = Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(45) };

/// Size of the corner button tab in the top-left corner \[px\].
const CORNER_TAB_SIZE: Vec2 = Vec2::new(40.0, 30.0);

/// Window buttons from left to right: WhiteSur's order on a title bar with the buttons on the right (GNOME layout `:minimize,maximize,close`).
const WINDOW_BUTTONS: [WindowButton; 3] = [WindowButton::Minimize, WindowButton::Maximize, WindowButton::Close];

/// Height of the window controls tab and space between its edge and the first / last button \[px\].
const CONTROLS_HEIGHT: f32 = 30.0;
const CONTROLS_PADDING: f32 = 10.0;

/// Window buttons: radius and darker ring as WhiteSur draws them, distance between their centres (8 px gaps, a little wider than WhiteSur's 4 px) \[px\].
const BUTTON_RADIUS: f32 = 7.0;
const BUTTON_RING: f32 = 0.5;
const BUTTON_SPACING: f32 = 22.0;

/// Width of the band along the window edges that resizes the window \[px\].
const RESIZE_MARGIN: f32 = 6.0;

/// How long the title menu stays open \[s\], and the fade-out at its end \[s\].
const TITLE_MENU_DURATION: f64 = 5.0;
const TITLE_MENU_FADE: f64 = 0.4;

/// Gap between the title and its menu \[px\].
const TITLE_MENU_GAP: f32 = 6.0;

/// Space around the page in [`Decorations::show_around`]; at the top it includes the title and the window controls \[px\].
const PAGE_MARGIN: Margin = Margin { left: 16, right: 16, top: Decorations::TOP_INSET as i8, bottom: 12 };

/// Depth buffer precision requested for the window \[bits\]; the GPU scene renderer needs one.
const DEPTH_BUFFER_BITS: u8 = 24;

/// Duration of the minimise / maximise animation \[s\]. 0 turns the animation off.
const ANIMATION_DURATION: f64 = 0.18;

/// Size the window shrinks to before it is minimised, as a fraction of its size.
const MINIMIZE_SCALE: f32 = 0.3;



// ==================== FUNCTIONS ====================
/// Window options for an app that draws its own decorations: no system frame, initial and minimum size \[px\], and a depth buffer for the GPU renderer of [`Scene3D`](crate::Scene3D). On Windows 11 keep the minimum width at about 500 px or less, or snap layouts cannot snap the window into a third or a quarter of the screen.
///
/// Frames are synchronised with the monitor (eframe's default vsync), so animations run at its refresh rate, 60 or 144 Hz alike, without tearing; every Airframe animation advances by real time, not by frame count.
pub fn native_options(title: &str, size: [f32; 2], min_size: [f32; 2]) -> eframe::NativeOptions {
  eframe::NativeOptions {
    viewport: egui::ViewportBuilder::default()
      .with_title(title)
      .with_inner_size(size)
      .with_min_inner_size(min_size)
      .with_decorations(false),
    depth_buffer: DEPTH_BUFFER_BITS,
    // Scene3D draws with OpenGL. Without this, eframe picks wgpu as soon as any crate of the app turns that feature on.
    renderer: eframe::Renderer::Glow,
    ..Default::default()
  }
}


/// Smoothstep easing: slow start, slow end. `t` goes from 0 to 1.
fn ease(t: f32) -> f32 {
  (t.powf(2.0)) * (3.0 - (2.0 * t))
}


/// Rectangle of the monitor that holds `window` \[px\]. egui only gives the monitor size, so the monitor is assumed to sit on a grid of monitors of that size (exact for one monitor or same-size monitors side by side).
fn monitor_rect(window: Rect, monitor_size: Vec2) -> Rect {
  let column = (window.center().x / monitor_size.x).floor();
  let row = (window.center().y / monitor_size.y).floor();
  let origin = Pos2::new(column * monitor_size.x, row * monitor_size.y);

  Rect::from_min_size(origin, monitor_size)
}


/// Paints a tab hanging from the top edge: shadow, then the chrome fill with the given rounded corners.
fn paint_tab(ui: &egui::Ui, rect: Rect, corner_radius: CornerRadius) {
  let painter = ui.painter();
  painter.add(TAB_SHADOW.as_shape(rect, corner_radius));
  painter.rect_filled(rect, corner_radius, palette(ui).chrome);
}


/// Area of the title at the top centre of `window` \[px\]: as wide as the longer of `title` and `subtitle` plus padding.
fn title_area(ui: &egui::Ui, window: Rect, title: &str, subtitle: &str) -> Rect {
  let painter = ui.painter();
  let title = painter.layout_no_wrap(title.to_string(), FontId::proportional(TITLE_SIZE), Color32::WHITE);
  let subtitle = painter.layout_no_wrap(subtitle.to_string(), FontId::proportional(SUBTITLE_SIZE), Color32::WHITE);
  let width = title.size().x.max(subtitle.size().x) + (2.0 * TITLE_TAB_PADDING);

  Rect::from_center_size(Pos2::new(window.center().x, window.top() + (TITLE_HEIGHT / 2.0)), Vec2::new(width, TITLE_HEIGHT))
}


/// Title in `area`: `title` and `subtitle` under it, in a tab (`tab` true) or on the bar behind. `highlight` marks it as clickable (hovered, with a title menu).
fn paint_title(ui: &egui::Ui, area: Rect, title: &str, subtitle: &str, tab: bool, highlight: bool) {
  let colors = palette(ui);
  let theme = Theme::get(ui.ctx());
  let painter = ui.painter();
  let title = painter.layout_no_wrap(title.to_string(), FontId::proportional(TITLE_SIZE), colors.text_strong);
  let subtitle = painter.layout_no_wrap(subtitle.to_string(), FontId::proportional(SUBTITLE_SIZE), colors.text_weak);

  let radius = CornerRadius { nw: 0, ne: 0, sw: theme.radius, se: theme.radius };
  if tab {
    paint_tab(ui, area, radius);
  }
  if highlight {
    painter.rect_filled(area, radius, tint(colors.accent, theme.accent_tint * 2.0));
  }

  // Both lines centred, stacked in the middle of the area.
  let text_height = title.size().y + subtitle.size().y;
  let title_top = area.center().y - (text_height / 2.0);
  let title_pos = Pos2::new(area.center().x - (title.size().x / 2.0), title_top);
  let subtitle_pos = Pos2::new(area.center().x - (subtitle.size().x / 2.0), title_top + title.size().y);
  painter.galley(title_pos, title, colors.text_strong);
  painter.galley(subtitle_pos, subtitle, colors.text_weak);
}


/// Area of a window button that reacts to the mouse \[px\].
fn button_hit_rect(center: Pos2) -> Rect {
  Rect::from_center_size(center, Vec2::splat((2.0 * BUTTON_RADIUS) + 4.0))
}


/// Draws one round window button like WhiteSur (colour with a darker ring, grey while the window is not focused) and returns whether it was clicked. It turns darker on hover, from egui or from `os_hovered` (the maximise button on Windows, see [`snap_layout`]).
fn window_button(ui: &mut egui::Ui, center: Pos2, button: WindowButton, os_hovered: bool) -> bool {
  let colors = palette(ui);
  let rect = button_hit_rect(center);
  let response = ui.interact(rect, ui.scope_id().with(("window_button", button as u8)), Sense::click());
  let hovered = response.hovered() || os_hovered;
  let focused = ui.input(|input| input.viewport().focused).unwrap_or(true);

  let color = match button {
    _ if !(focused || hovered) => colors.window_inactive,
    WindowButton::Minimize => colors.window_minimize,
    WindowButton::Maximize => colors.window_maximize,
    WindowButton::Close => colors.window_close,
  };
  let ring = darken(color, HOVER_DARKEN);
  let fill = if hovered {
    ring
  } else {
    color
  };
  ui.painter().circle_filled(center, BUTTON_RADIUS, ring);
  ui.painter().circle_filled(center, BUTTON_RADIUS - BUTTON_RING, fill);

  response.clicked()
}


/// Window controls (minimise, maximise / restore, close) in the top-right corner of `window`, in a tab (`tab` true) or bare on the bar.
fn window_controls(ui: &mut egui::Ui, window: Rect, state: &mut WindowState, tab: bool) {
  let count = WINDOW_BUTTONS.len() as f32;
  let width = (2.0 * CONTROLS_PADDING) + (2.0 * BUTTON_RADIUS) + ((count - 1.0) * BUTTON_SPACING);
  let height = if tab {
    CONTROLS_HEIGHT
  } else {
    TITLE_HEIGHT
  };
  let area = Rect::from_min_size(Pos2::new(window.right() - width, window.top()), Vec2::new(width, height));
  if tab {
    let radius = Theme::get(ui.ctx()).radius;
    paint_tab(ui, area, CornerRadius { nw: 0, ne: 0, sw: radius, se: 0 });
  }

  // On Windows the maximise button belongs to the system (snap layouts), which reports its hover and clicks here.
  let os_events = snap_layout::events();

  let first = Pos2::new(area.left() + CONTROLS_PADDING + BUTTON_RADIUS, area.center().y);
  for (index, button) in WINDOW_BUTTONS.into_iter().enumerate() {
    let center = first + Vec2::new(index as f32 * BUTTON_SPACING, 0.0);
    let is_maximize = button == WindowButton::Maximize;
    if is_maximize {
      snap_layout::set_button_rect(ui.ctx(), button_hit_rect(center));
    }

    let clicked = window_button(ui, center, button, is_maximize && os_events.hovered);
    if !clicked && !(is_maximize && os_events.clicked) {
      continue;
    }

    match button {
      WindowButton::Minimize => state.minimize(ui.ctx()),
      WindowButton::Maximize => state.toggle_maximized(ui.ctx()),
      WindowButton::Close => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
    }
  }
}


/// Icon button in the top-left corner of `window`, in a tab (`tab` true) or bare on the bar. Returns whether it was clicked.
fn corner_button(ui: &mut egui::Ui, window: Rect, icon: &str, tooltip: &str, tab: bool) -> bool {
  let area = Rect::from_min_size(window.min, CORNER_TAB_SIZE);
  if tab {
    let radius = Theme::get(ui.ctx()).radius;
    paint_tab(ui, area, CornerRadius { nw: 0, ne: 0, sw: 0, se: radius });
  }

  let response = ui.interact(area, ui.scope_id().with("corner_button"), Sense::click()).on_hover_text(tooltip);
  let colors = palette(ui);
  let color = if response.hovered() {
    colors.text_strong
  } else {
    colors.text
  };
  icons::paint(ui.painter(), area.center(), icon, Theme::get(ui.ctx()).icon_size, color);

  response.clicked()
}


/// Lets the user resize the window by dragging its edges and corners (the system frame is off).
fn resize_edges(ui: &mut egui::Ui) {
  let maximized = ui.input(|input| input.viewport().maximized.unwrap_or(false));
  let Some(pointer) = ui.input(|input| input.pointer.hover_pos()) else {
    return;
  };
  if maximized {
    return;
  }

  let rect = ui.max_rect();
  let left = pointer.x - rect.left() < RESIZE_MARGIN;
  let right = rect.right() - pointer.x < RESIZE_MARGIN;
  let top = pointer.y - rect.top() < RESIZE_MARGIN;
  let bottom = rect.bottom() - pointer.y < RESIZE_MARGIN;

  let direction = match (left, right, top, bottom) {
    (true, _, true, _) => ResizeDirection::NorthWest,
    (_, true, true, _) => ResizeDirection::NorthEast,
    (true, _, _, true) => ResizeDirection::SouthWest,
    (_, true, _, true) => ResizeDirection::SouthEast,
    (true, _, _, _) => ResizeDirection::West,
    (_, true, _, _) => ResizeDirection::East,
    (_, _, true, _) => ResizeDirection::North,
    (_, _, _, true) => ResizeDirection::South,
    _ => return,
  };

  let cursor = match direction {
    ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
    ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
    ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
    ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
  };
  ui.ctx().set_cursor_icon(cursor);

  if ui.input(|input| input.pointer.primary_pressed()) {
    ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(direction));
  }
}


/// Thin border around the whole window, so its edge is visible without the system frame.
fn border(ui: &mut egui::Ui) {
  let stroke = Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
  ui.painter().rect_stroke(ui.max_rect(), 0.0, stroke, StrokeKind::Inside);
}





// ==================== STRUCTS ====================
/// What a window button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowButton {
  Minimize,
  Maximize,
  Close,
}


/// What happens when an animation ends.
#[derive(Debug, Clone, Copy, PartialEq)]
enum AnimationEnd {
  /// Nothing: the window stays at the end rectangle (restore from maximised).
  Stay,
  /// Hand over to the system maximise, which also respects the taskbar.
  Maximize,
  /// Put the window back to `restore` and minimise it, so it comes back at its old size.
  Minimize { restore: Rect },
}


/// Window moving from one rectangle to another \[px\].
#[derive(Debug, Clone, Copy, PartialEq)]
struct WindowAnimation {
  from: Rect,
  to: Rect,
  /// Time the animation started, from `egui::InputState::time` \[s\].
  start_time: f64,
  end: AnimationEnd,
}


/// Window state the frame needs between frames: the running animation and the size to restore after maximising.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WindowState {
  animation: Option<WindowAnimation>,
  /// Window rectangle before it was maximised \[px\].
  normal_rect: Option<Rect>,
  /// Minimum window size, lifted while the window shrinks before minimising \[px\]. Not known: it is minimised without that animation, because the limit could not be put back.
  min_size: Option<Vec2>,
}


impl WindowState {
  pub fn new(min_size: Vec2) -> Self {
    WindowState {
      animation: None,
      normal_rect: None,
      min_size: Some(min_size),
    }
  }


  /// Starts an animation, or applies its end at once when animations are off.
  fn start(&mut self, ctx: &egui::Context, from: Rect, to: Rect, end: AnimationEnd) {
    let start_time = ctx.input(|input| input.time);
    self.animation = Some(WindowAnimation { from, to, start_time, end });

    if ANIMATION_DURATION <= 0.0 {
      self.finish(ctx);
    }
  }


  /// Moves the window one frame along the running animation.
  fn do_animation(&mut self, ctx: &egui::Context) {
    let Some(animation) = self.animation else {
      return;
    };

    let elapsed = ctx.input(|input| input.time) - animation.start_time;
    if elapsed >= ANIMATION_DURATION {
      self.finish(ctx);
      return;
    }

    let progress = ease((elapsed / ANIMATION_DURATION) as f32);
    let rect = animation.from.lerp_towards(&animation.to, progress);
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(rect.min));
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(rect.size()));
    ctx.request_repaint();
  }


  /// Ends the running animation: places the window at its end rectangle and runs its end action.
  fn finish(&mut self, ctx: &egui::Context) {
    let Some(animation) = self.animation.take() else {
      return;
    };

    match animation.end {
      AnimationEnd::Stay => {
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(animation.to.min));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(animation.to.size()));
      }
      AnimationEnd::Maximize => {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
      }
      AnimationEnd::Minimize { restore } => {
        // Back to the old size first: the system remembers the size a window had when it was minimised.
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(restore.min));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(restore.size()));
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(self.min_size.unwrap_or_default()));
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
      }
    }
  }


  /// Maximises the window, or restores it when it is maximised, with an animation between the two sizes.
  pub fn toggle_maximized(&mut self, ctx: &egui::Context) {
    // A click during an animation jumps to its end before starting the next one.
    self.finish(ctx);

    let (maximized, window, monitor_size) = ctx.input(|input| {
      let viewport = input.viewport();
      (viewport.maximized.unwrap_or(false), viewport.outer_rect, viewport.monitor_size)
    });

    // Without the window position (e.g. Wayland) there is nothing to animate.
    let (Some(window), Some(monitor_size)) = (window, monitor_size) else {
      ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
      return;
    };

    if maximized {
      ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
      if let Some(normal_rect) = self.normal_rect {
        self.start(ctx, window, normal_rect, AnimationEnd::Stay);
      }
    } else {
      self.normal_rect = Some(window);
      self.start(ctx, window, monitor_rect(window, monitor_size), AnimationEnd::Maximize);
    }
  }


  /// Minimises the window after shrinking it towards the bottom of the screen.
  pub fn minimize(&mut self, ctx: &egui::Context) {
    self.finish(ctx);

    let (maximized, window) = ctx.input(|input| {
      let viewport = input.viewport();
      (viewport.maximized.unwrap_or(false), viewport.outer_rect)
    });

    // A maximised window is minimised directly: resizing it would un-maximise it.
    let Some(window) = window else {
      ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
      return;
    };
    if maximized || self.min_size.is_none() {
      ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
      return;
    }

    let size = window.size() * MINIMIZE_SCALE;
    let center = Pos2::new(window.center().x, window.bottom() - (size.y / 2.0));
    let to = Rect::from_center_size(center, size);

    // The minimum size would stop the window from shrinking; it is put back when the animation ends.
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::ZERO));
    self.start(ctx, window, to, AnimationEnd::Minimize { restore: window });
  }
}



/// What the user did with the [`Decorations`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecorationsResponse {
  /// The corner button was clicked.
  pub corner_clicked: bool,
}


/// Content of the title menu, added when it is open.
type MenuContents<'a> = Box<dyn FnOnce(&mut egui::Ui) + 'a>;


/// The window's own frame, drawn over the content. Configure it with the builder methods, then call [`Decorations::show`] every frame after the panels.
#[must_use = "call `.show(ui, frame, &mut state)`"]
pub struct Decorations<'a> {
  title: &'a str,
  subtitle: &'a str,
  corner: Option<(&'a str, &'a str)>,
  bar: bool,
  title_menu: Option<MenuContents<'a>>,
  title_menu_duration: f64,
}


impl<'a> Decorations<'a> {
  /// Space the content must leave free at the top for the title and the window controls \[px\].
  pub const TOP_INSET: f32 = TITLE_HEIGHT + 10.0;
  /// Height of the title tab, whose middle line other components (e.g. the [`Sidebar`](crate::Sidebar) logo) line up with \[px\].
  pub const TITLE_HEIGHT: f32 = TITLE_HEIGHT;


  pub fn new(title: &'a str) -> Self {
    Decorations {
      title,
      subtitle: "",
      corner: None,
      bar: false,
      title_menu: None,
      title_menu_duration: TITLE_MENU_DURATION,
    }
  }


  /// Small line under the title, e.g. the current mode.
  pub fn subtitle(mut self, subtitle: &'a str) -> Self {
    self.subtitle = subtitle;
    self
  }


  /// Icon button in the top-left corner for the app to use (e.g. hide a panel). See [`DecorationsResponse::corner_clicked`].
  pub fn corner_button(mut self, icon: &'a str, tooltip: &'a str) -> Self {
    self.corner = Some((icon, tooltip));
    self
  }


  /// Makes the title clickable: a click opens a small menu under it with what `add_contents` adds (e.g. version, status, frame rate). It closes by itself after 5 s (see [`Decorations::title_menu_duration`]) or on a click outside it.
  pub fn title_menu(mut self, add_contents: impl FnOnce(&mut egui::Ui) + 'a) -> Self {
    self.title_menu = Some(Box::new(add_contents));
    self
  }


  /// How long the title menu stays open \[s\].
  pub fn title_menu_duration(mut self, seconds: f64) -> Self {
    self.title_menu_duration = seconds.max(TITLE_MENU_FADE);
    self
  }


  /// Full-width title bar in the chrome colour instead of floating tabs.
  pub fn bar(mut self, bar: bool) -> Self {
    self.bar = bar;
    self
  }


  /// Draws the page of the app and the decorations over it: `add_contents` fills the space that the bars and the sidebar (added before) leave, with the background colour, margins and room for the title. The state of the window is kept by egui, so the app has none to hold; the smallest window size comes from [`AppWindow`](crate::AppWindow).
  pub fn show_around<R>(self, ui: &mut egui::Ui, frame: &eframe::Frame, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> (R, DecorationsResponse) {
    let page = egui::Frame::new().fill(palette(ui).background).inner_margin(PAGE_MARGIN);
    let contents = egui::CentralPanel::default().frame(page).show(ui, add_contents).inner;

    let id = Id::unique("airframe_window_state");
    let mut state: WindowState = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    state.min_size = ui.data(|data| data.get_temp(crate::app_window::min_size_id()));
    let response = self.show(ui, frame, &mut state);
    ui.data_mut(|data| data.insert_temp(id, state));
    (contents, response)
  }


  /// Draws the decorations. Call it after the panels, so it is drawn on top of them and its buttons get the clicks. The strip along the top (`TOP_INSET` high) moves the window when dragged and maximises or restores it when double-clicked.
  pub fn show(self, ui: &mut egui::Ui, frame: &eframe::Frame, state: &mut WindowState) -> DecorationsResponse {
    snap_layout::install(frame, ui.ctx());
    state.do_animation(ui.ctx());
    let window = ui.max_rect();
    let tab = !self.bar;

    // ---------- DRAG STRIP ----------
    // Registered before the buttons: they take priority where they overlap.
    let strip = Rect::from_min_size(window.min, Vec2::new(window.width(), Self::TOP_INSET));
    if self.bar {
      ui.painter().rect_filled(Rect::from_min_size(window.min, Vec2::new(window.width(), TITLE_HEIGHT)), 0.0, palette(ui).chrome);
    }
    let drag = ui.interact(strip, ui.scope_id().with("drag_strip"), Sense::click_and_drag());
    if drag.double_clicked() {
      state.toggle_maximized(ui.ctx());
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
      ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }

    // ---------- TITLE AND BUTTONS ----------
    let corner_clicked = match self.corner {
      Some((icon, tooltip)) => corner_button(ui, window, icon, tooltip, tab),
      None => false,
    };
    let area = title_area(ui, window, self.title, self.subtitle);
    let has_menu = self.title_menu.is_some();
    let on_title = drag.hover_pos().is_some_and(|position| area.contains(position));
    if has_menu && on_title {
      ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    paint_title(ui, area, self.title, self.subtitle, tab, has_menu && on_title);
    window_controls(ui, window, state, tab);

    // ---------- TITLE MENU ----------
    if let Some(add_contents) = self.title_menu {
      let menu_id = Id::unique("airframe_title_menu");
      let now = ui.input(|input| input.time);
      let mut opened_at: Option<f64> = ui.data(|data| data.get_temp(menu_id)).flatten();
      if drag.double_clicked() {
        opened_at = None;    // The first click of a double-click opened it.
      } else if drag.clicked() && on_title {
        opened_at = match opened_at {
          Some(_) => None,
          None => Some(now),
        };
      }
      opened_at = opened_at.filter(|opened| (now - opened) < self.title_menu_duration);

      if let Some(opened) = opened_at {
        let remaining = self.title_menu_duration - (now - opened);
        let shown = egui::Area::new(menu_id.with("area"))
          .order(egui::Order::Foreground)
          .pivot(egui::Align2::CENTER_TOP)
          .fixed_pos(Pos2::new(area.center().x, area.bottom() + TITLE_MENU_GAP))
          .show(ui.ctx(), |ui| {
            ui.multiply_opacity((remaining / TITLE_MENU_FADE).clamp(0.0, 1.0) as f32);
            egui::Frame::popup(ui.style()).show(ui, add_contents);
          });

        // A click anywhere else closes it.
        let pressed = ui.input(|input| input.pointer.press_origin().filter(|_| input.pointer.any_pressed()));
        if pressed.is_some_and(|position| !shown.response.rect.contains(position) && !area.contains(position)) {
          opened_at = None;
        }

        // Wake up for the fade and the closing, even if nothing else happens.
        if remaining <= TITLE_MENU_FADE {
          ui.ctx().request_repaint();
        } else {
          ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(remaining - TITLE_MENU_FADE));
        }
      }
      ui.data_mut(|data| data.insert_temp(menu_id, opened_at));
    }

    // ---------- EDGES ----------
    // Last, so the resize cursor wins over everything under it.
    border(ui);
    resize_edges(ui);

    DecorationsResponse { corner_clicked }
  }
}
