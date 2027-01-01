//! Navigation: [`Tabs`] (underlined), [`Segmented`] (pill group), [`Accordion`] (collapsible section), [`DropdownMenu`] with [`MenuItem`]s, and [`Sidebar`] with a [`Logo`] and [`SidebarItem`]s.
//!
//! ```ignore
//! ui.add(Tabs::new(&mut page, &[(Page::Specs, "Specs"), (Page::Field, "Field")]));
//! DropdownMenu::icon(icons::GEAR_SIX).tooltip("Settings").show(ui, |ui| {
//!   if ui.add(MenuItem::new("Export…").icon(icons::FILE_ARROW_DOWN).shortcut("Ctrl+E")).clicked() { ... }
//! });
//! ```



use std::borrow::Cow;

use eframe::egui;
use egui::{Align, InnerResponse, RectAlign, Response, Sense, Stroke, Ui, Vec2, Widget};

use crate::buttons::{IconButton, Size};
use crate::choice::{self, Choice};
use crate::icons::{self, CARET_DOWN, CARET_RIGHT, SIDEBAR, SIDEBAR_SIMPLE};
use crate::layout::{fills_width, share_width};
use crate::theme::{Theme, palette};
use crate::utils::constants::{
  ACCORDION_BODY_MARGIN, ACCORDION_BUTTON_GAP, ACCORDION_BUTTON_ICON, ACCORDION_BUTTON_MARGIN, ACCORDION_HEADER_HEIGHT, ACCORDION_TITLE_MARGIN, BAR_MARGIN, BORDER_WIDTH, LIST_ROW_HEIGHT,
  LIST_ROW_PADDING, LOGO_RADIUS_EXTRA, LOGO_SIZE, LOGO_TEXT_SIZE, MENU_ITEM_GAP, MENU_ITEM_SHORTCUT_GAP, SEGMENTED_GAP, SEGMENTED_MARGIN, SEGMENTED_PADDING,
  SIDEBAR_COLLAPSED_WIDTH, SIDEBAR_ITEM_GAP, SIDEBAR_ITEM_HEIGHT, SIDEBAR_ITEM_ICON_COLUMN, SIDEBAR_ITEM_ICON_ONLY_WIDTH, SIDEBAR_ITEM_ICON_SCALE, SIDEBAR_MARGIN, SIDEBAR_MARGIN_VERTICAL,
  SIDEBAR_TOGGLE_GAP, SIDEBAR_WIDTH, TAB_PADDING, TAB_UNDERLINE, TAB_VERTICAL_PADDING, TEXT_SIZE_LABEL, WINDOW_TOP_INSET,
};
use crate::utils::style::{hover_wash, icon_button_size, item_colors};





// ==================== STRUCTS ====================
/// Row of tabs with the selected one underlined in the accent colour.
#[must_use = "add it with `ui.add(tabs)`"]
pub struct Tabs<'a, T: PartialEq + Clone> {
  value: &'a mut T,
  options: Cow<'a, [(T, &'a str)]>,
  full_width: bool,
}


impl<'a, T: PartialEq + Clone> Tabs<'a, T> {
  /// `options` pairs each value with its label; a label may start with an icon.
  pub fn new(value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
    Tabs {
      value,
      options: options.into(),
      full_width: false,
    }
  }


  /// Every value of a [`Choice`].
  pub fn of(value: &'a mut T) -> Self
  where
    T: Choice,
  {
    Tabs {
      value,
      options: choice::options(),
      full_width: false,
    }
  }


  /// Takes the whole available width, in equal parts; a column of [`fill_width`](crate::layout::fill_width) does not, because the line under the tabs already does.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }
}


impl<T: PartialEq + Clone> Widget for Tabs<'_, T> {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let font = egui::FontId::proportional(TEXT_SIZE_LABEL);

    let mut widths: Vec<f32> = self.options.iter().map(|(_, label)| ui.painter().layout_no_wrap(label.to_string(), font.clone(), colors.text).size().x + (2.0 * TAB_PADDING)).collect();
    if self.full_width {
      widths = share_width(&widths, ui.available_width());
    }

    let row = ui.horizontal(|ui| {
      ui.spacing_mut().item_spacing.x = 0.0;
      let mut changed = false;

      for ((option, label), width) in self.options.iter().zip(widths) {
        let selected = option == self.value;
        let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), colors.text);
        let size = Vec2::new(width, galley.size().y + TAB_VERTICAL_PADDING);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());

        // Hovered tabs get a light accent wash, so the one under the mouse stands out.
        if response.hovered() && !selected {
          let theme = Theme::get(ui.ctx());
          let hover = egui::CornerRadius { nw: theme.radius_small, ne: theme.radius_small, sw: 0, se: 0 };
          ui.painter().rect_filled(rect, hover, hover_wash(&colors, &theme));
        }
        let color = if selected || response.hovered() {
          colors.text_strong
        } else {
          colors.text
        };
        let text_pos = rect.center() - (galley.size() / 2.0) - Vec2::new(0.0, TAB_UNDERLINE / 2.0);
        ui.painter().galley(text_pos, galley, color);

        if selected {
          let line = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.bottom() - TAB_UNDERLINE), rect.max);
          ui.painter().rect_filled(line, 0.0, colors.accent);
        }
        if response.clicked() && !selected {
          *self.value = option.clone();
          changed = true;
        }
      }

      changed
    });

    // Thin line under the whole row, so the tabs sit on a baseline.
    let rect = row.response.rect;
    ui.painter().hline(rect.left()..=ui.max_rect().right(), rect.bottom(), Stroke::new(BORDER_WIDTH, colors.border));

    let mut response = row.response;
    if row.inner {
      response.mark_changed();
    }
    response
  }
}


/// Group of options shown as one pill, the selected one filled. For a few mutually exclusive choices.
#[must_use = "add it with `ui.add(segmented)`"]
pub struct Segmented<'a, T: PartialEq + Clone> {
  value: &'a mut T,
  options: Cow<'a, [(T, &'a str)]>,
  size: Size,
  full_width: bool,
  icons_only: bool,
  // Icon of each option, in the order of `options`, when it is not in its label (see `Segmented::of_icons`).
  icons: Vec<Option<&'static str>>,
}


impl<'a, T: PartialEq + Clone> Segmented<'a, T> {
  pub fn new(value: &'a mut T, options: &'a [(T, &'a str)]) -> Self {
    Segmented {
      value,
      options: options.into(),
      size: Size::default(),
      full_width: false,
      icons_only: false,
      icons: Vec::new(),
    }
  }


  /// Every value of a [`Choice`].
  pub fn of(value: &'a mut T) -> Self
  where
    T: Choice,
  {
    Segmented {
      value,
      options: choice::options(),
      size: Size::default(),
      full_width: false,
      icons_only: false,
      icons: Vec::new(),
    }
  }


  /// Every value of a [`Choice`], shown as their [`Choice::icon`]s with [`Segmented::icons_only`] on: the labels become the tooltips. A value without an icon shows its label.
  pub fn of_icons(value: &'a mut T) -> Self
  where
    T: Choice,
  {
    Segmented {
      value,
      options: choice::options(),
      size: Size::default(),
      full_width: false,
      icons_only: true,
      icons: T::ALL.iter().map(|option| option.icon()).collect(),
    }
  }


  /// Outer height of the pill and text size, on the same scale as [`Button`](crate::Button); [`Size::Medium`] by default.
  pub fn size(mut self, size: Size) -> Self {
    self.size = size;
    self
  }


  /// Takes the whole available width, in equal parts.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }


  /// Shows only the icon of each option whose label starts with one (e.g. `format!("{SUN} Light")`), and its text as the segment's tooltip: a compact control for icons that are clear enough. Labels without an icon keep their text.
  pub fn icons_only(mut self, icons_only: bool) -> Self {
    self.icons_only = icons_only;
    self
  }


  /// What a segment shows for `label`: its icon, its text, and the tooltip that replaces the text with [`Segmented::icons_only`].
  /// `own_icon` is an icon kept apart from the label (see [`Segmented::of_icons`]); without one, the icon is read from the start of the label.
  fn split_label<'l>(label: &'l str, own_icon: Option<&'l str>, icons_only: bool) -> (Option<&'l str>, &'l str, Option<&'l str>) {
    let (icon, text) = match own_icon {
      Some(icon) => (Some(icon), label),
      None => icons::split_icon(label),
    };
    if icons_only && icon.is_some() {
      return (icon, "", (!text.is_empty()).then_some(text));
    }
    (icon, text, None)
  }
}


impl<T: PartialEq + Clone> Widget for Segmented<'_, T> {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let mut changed = false;
    let fill = fills_width(ui, self.full_width);
    // The pill's margin and border are inside the outer height, so it lines up with a button of the same size.
    let segment_height = self.size.height() - (2.0 * (f32::from(SEGMENTED_MARGIN) + BORDER_WIDTH));

    let mut response = egui::Frame::new()
      .fill(colors.surface)
      .stroke(Stroke::new(BORDER_WIDTH, colors.border))
      .corner_radius(theme.radius_small)
      .inner_margin(egui::Margin::same(SEGMENTED_MARGIN))
      .show(ui, |ui| {
        ui.horizontal(|ui| {
          ui.spacing_mut().item_spacing.x = SEGMENTED_GAP;
          let font = egui::FontId::proportional(self.size.text_size());
          let mut widths = Vec::with_capacity(self.options.len());
          for (index, (_, label)) in self.options.iter().enumerate() {
            let (icon, text, _) = Self::split_label(label, self.icons.get(index).copied().flatten(), self.icons_only);
            let (_, width) = icons::label_layout(ui.painter(), icon.map(|icon| (icon, font.size)), text, &font, colors.text_strong);
            widths.push(width + (2.0 * SEGMENTED_PADDING));
          }
          if fill {
            let gaps = SEGMENTED_GAP * self.options.len().saturating_sub(1) as f32;
            widths = share_width(&widths, ui.available_width() - gaps);
          }
          for (index, ((option, label), width)) in self.options.iter().zip(widths).enumerate() {
            let selected = option == self.value;
            let color = if selected {
              colors.on_accent
            } else {
              colors.text_strong
            };
            // A leading icon is centred by its shape and the text by its capitals (see icons::paint_label).
            let (icon, text, tooltip) = Self::split_label(label, self.icons.get(index).copied().flatten(), self.icons_only);
            let icon = icon.map(|icon| (icon, font.size));
            let mut button = egui::Button::new("").min_size(Vec2::new(width, segment_height)).frame_when_inactive(selected);
            if selected {
              button = button.fill(colors.accent);
            }
            let mut response = ui.add(button);
            if let Some(tooltip) = tooltip {
              response = response.on_hover_text(tooltip);
            }
            icons::paint_label(ui.painter(), response.rect, Align::Center, icon, text, &font, color);
            if response.clicked() && !selected {
              *self.value = option.clone();
              changed = true;
            }
          }
        });
      })
      .response;

    if changed {
      response.mark_changed();
    }
    response
  }
}


/// Collapsible section with a full-width header (caret, optional icon, title, optional buttons on the right). Remembers whether it is open.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct Accordion<'a> {
  title: String,
  icon: Option<&'static str>,
  default_open: bool,
  id_salt: Option<egui::IdSalt>,
  title_buttons: Vec<(IconButton, &'a mut bool)>,
}


impl<'a> Accordion<'a> {
  pub fn new(title: impl Into<String>) -> Self {
    Accordion {
      title: title.into(),
      icon: None,
      default_open: false,
      id_salt: None,
      title_buttons: Vec::new(),
    }
  }


  pub fn icon(mut self, icon: &'static str) -> Self {
    self.icon = Some(icon);
    self
  }


  /// Open the first time it is shown.
  pub fn default_open(mut self, open: bool) -> Self {
    self.default_open = open;
    self
  }


  /// Identity of the section; the title is used by default. Needed when two accordions share a title.
  pub fn id_salt(mut self, id_salt: impl egui::AsIdSalt) -> Self {
    self.id_salt = Some(egui::IdSalt::new(id_salt));
    self
  }


  /// Adds a small icon button at the right end of the header, after the ones added before, shown whether the section is open or closed. `clicked` is set to whether it was clicked in this frame; clicking it does not open or close the section. Act on it after [`Accordion::show`], so the button can change what the body shows:
  ///
  /// ```ignore
  /// let mut reset = false;
  /// Accordion::new("Wire").title_button(IconButton::new(icons::ARROW_COUNTER_CLOCKWISE).tooltip("Reset"), &mut reset).show(ui, |ui| ...);
  /// if reset { ... }
  /// ```
  ///
  /// The icon size is always the one that fits the header.
  pub fn title_button(mut self, button: IconButton, clicked: &'a mut bool) -> Self {
    self.title_buttons.push((button, clicked));
    self
  }


  /// Draws the header and, when open, the body. Returns the body's result if it was shown.
  pub fn show<R>(self, ui: &mut Ui, add_body: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let id = ui.make_persistent_id(self.id_salt.unwrap_or(egui::IdSalt::new(&self.title)));
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, self.default_open);

    // ---------- HEADER ----------
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ACCORDION_HEADER_HEIGHT), Sense::click());
    if response.clicked() {
      state.toggle(ui);
    }
    let fill = if response.hovered() {
      hover_wash(&colors, &theme)
    } else {
      colors.surface
    };
    ui.painter().rect(rect, theme.radius_small, fill, Stroke::new(BORDER_WIDTH, colors.border), egui::StrokeKind::Inside);

    // On top of the header, so a click on a button does not reach it. From right to left, so the last button added is at the edge.
    let mut title_end = rect.right() - ACCORDION_TITLE_MARGIN;
    if !self.title_buttons.is_empty() {
      let area = rect.shrink2(Vec2::new(ACCORDION_BUTTON_MARGIN, 0.0));
      let mut buttons = ui.new_child(egui::UiBuilder::new().id_salt(id.with("title_buttons")).max_rect(area).layout(egui::Layout::right_to_left(Align::Center)));
      buttons.spacing_mut().item_spacing.x = ACCORDION_BUTTON_GAP;
      for (button, clicked) in self.title_buttons.into_iter().rev() {
        *clicked = buttons.add(button.size(ACCORDION_BUTTON_ICON)).clicked();
      }
      title_end = buttons.min_rect().left() - ACCORDION_BUTTON_MARGIN;
    }

    let caret = if state.is_open() {
      CARET_DOWN
    } else {
      CARET_RIGHT
    };
    let text = match self.icon {
      Some(icon) => format!("{caret}   {icon}  {}", self.title),
      None => format!("{caret}   {}", self.title),
    };
    // A title without enough room ends in "…".
    let title_start = rect.left() + ACCORDION_TITLE_MARGIN;
    let mut title = egui::text::LayoutJob::simple_singleline(text, egui::FontId::proportional(TEXT_SIZE_LABEL), colors.text_strong);
    title.wrap = egui::text::TextWrapping::truncate_at_width((title_end - title_start).max(0.0));
    let title = ui.painter().layout_job(title);
    let title_rect = egui::Align2::LEFT_CENTER.anchor_size(egui::pos2(title_start, rect.center().y), title.size());
    ui.painter().galley(title_rect.min, title, colors.text_strong);

    // ---------- BODY ----------
    // No margin on the right: what fills the width ends in line with the header.
    let body = state.show_body_unindented(ui, |ui| {
      egui::Frame::new()
        .inner_margin(ACCORDION_BODY_MARGIN)
        .show(ui, add_body)
        .inner
    });
    state.store(ui.ctx());

    body.map(|inner| inner.inner)
  }
}


/// What opens a [`DropdownMenu`].
enum MenuTrigger {
  Icon(&'static str),
  Text(String),
}


/// Button that opens a menu (popup) under or above it.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct DropdownMenu {
  trigger: MenuTrigger,
  tooltip: Option<String>,
  align: RectAlign,
  keep_open: bool,
  full_width: bool,
}


impl DropdownMenu {
  fn new(trigger: MenuTrigger) -> Self {
    DropdownMenu {
      trigger,
      tooltip: None,
      align: RectAlign::BOTTOM_START,
      keep_open: false,
      full_width: false,
    }
  }


  /// Opened by a frameless icon button (for bars).
  pub fn icon(icon: &'static str) -> Self {
    Self::new(MenuTrigger::Icon(icon))
  }


  /// Opened by a text button with a caret.
  pub fn text(text: impl Into<String>) -> Self {
    Self::new(MenuTrigger::Text(text.into()))
  }


  /// Takes the whole available width.
  pub fn full_width(mut self) -> Self {
    self.full_width = true;
    self
  }


  pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
    self.tooltip = Some(tooltip.into());
    self
  }


  /// Where the menu opens relative to the button; it moves to the other side when there is no room. Use `RectAlign::TOP_END` for menus in a bottom bar.
  pub fn align(mut self, align: RectAlign) -> Self {
    self.align = align;
    self
  }


  /// Stays open when clicking inside it (for settings with several controls).
  pub fn keep_open(mut self) -> Self {
    self.keep_open = true;
    self
  }


  /// Draws the button and, while open, the menu. Returns the menu's result while it is open.
  pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<R>> {
    let mut response = match self.trigger {
      MenuTrigger::Icon(icon) => {
        let mut button = IconButton::new(icon);
        if self.full_width {
          button = button.full_width();
        }
        ui.add(button)
      }
      MenuTrigger::Text(text) => {
        if fills_width(ui, self.full_width) {
          // Text on the left and caret on the right, like a `Select`.
          ui.add(egui::Button::new(text).right_text(egui::RichText::new(CARET_DOWN).color(palette(ui).text)).min_size(Vec2::new(ui.available_width(), 0.0)))
        } else {
          ui.button(format!("{text}  {CARET_DOWN}"))
        }
      }
    };
    if let Some(tooltip) = self.tooltip {
      response = response.on_hover_text(tooltip);
    }

    let close_behavior = if self.keep_open {
      egui::PopupCloseBehavior::CloseOnClickOutside
    } else {
      egui::PopupCloseBehavior::CloseOnClick
    };
    egui::Popup::menu(&response).align(self.align).close_behavior(close_behavior).show(add_contents)
  }
}


/// Full-width menu entry with an optional icon and a keyboard shortcut on the right.
#[must_use = "add it with `ui.add(menu_item)`"]
pub struct MenuItem {
  text: String,
  icon: Option<&'static str>,
  shortcut: Option<String>,
  enabled: bool,
}


impl MenuItem {
  pub fn new(text: impl Into<String>) -> Self {
    MenuItem {
      text: text.into(),
      icon: None,
      shortcut: None,
      enabled: true,
    }
  }


  pub fn icon(mut self, icon: &'static str) -> Self {
    self.icon = Some(icon);
    self
  }


  /// Shortcut text shown on the right, e.g. `"Ctrl+S"`. Only a label: the app handles the keys.
  pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
    self.shortcut = Some(shortcut.into());
    self
  }


  pub fn enabled(mut self, enabled: bool) -> Self {
    self.enabled = enabled;
    self
  }


  /// Width the item needs \[px\]. Setting a menu to the widest of its items keeps it as narrow as its content.
  pub(crate) fn needed_width(&self, ui: &Ui) -> f32 {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(self.text.clone(), font.clone(), colors.text_strong);
    let shortcut = self
      .shortcut
      .as_ref()
      .map(|shortcut| ui.painter().layout_no_wrap(shortcut.clone(), font.clone(), colors.text_weak).size().x);
    Self::calculate_width(theme.icon_size, text.size().x, shortcut)
  }


  /// Distance from the left of the row to its text: padding, icon column and gap \[px\].
  fn calculate_text_left(icon_size: f32) -> f32 {
    LIST_ROW_PADDING + icon_size + MENU_ITEM_GAP
  }


  /// Width of a row with a text and an optional shortcut of these widths \[px\]: text start, text, gap and shortcut, padding.
  fn calculate_width(icon_size: f32, text_width: f32, shortcut_width: Option<f32>) -> f32 {
    let shortcut = shortcut_width.map_or(0.0, |width| MENU_ITEM_SHORTCUT_GAP + width);
    Self::calculate_text_left(icon_size) + text_width + shortcut + LIST_ROW_PADDING
  }
}


impl Widget for MenuItem {
  /// Same row as the drop-down lists: padded, centred vertically, with an icon column kept even without an icon so texts line up.
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let color = if self.enabled {
      colors.text_strong
    } else {
      colors.text_weak
    };
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(self.text, font.clone(), color);
    let shortcut = self.shortcut.map(|shortcut| ui.painter().layout_no_wrap(shortcut, font, colors.text_weak));

    let text_left = Self::calculate_text_left(theme.icon_size);
    let width = ui
      .available_width()
      .max(Self::calculate_width(theme.icon_size, text.size().x, shortcut.as_ref().map(|galley| galley.size().x)));
    let sense = if self.enabled {
      Sense::click()
    } else {
      Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, LIST_ROW_HEIGHT), sense);

    let painter = ui.painter();
    if self.enabled && response.hovered() {
      painter.rect_filled(rect, theme.radius_small, colors.control_hover);
    }
    // Texts centred by their capitals, the icon by its shape, so all three sit level on the middle line.
    let middle = rect.center().y;
    let text_top = middle - icons::cap_middle(painter, &egui::TextStyle::Button.resolve(ui.style()));
    if let Some(icon) = self.icon {
      icons::paint(painter, egui::pos2(rect.left() + LIST_ROW_PADDING + (theme.icon_size / 2.0), middle), icon, theme.icon_size, color);
    }
    painter.galley(egui::pos2(rect.left() + text_left, text_top), text, color);
    if let Some(galley) = shortcut {
      painter.galley(egui::pos2(rect.right() - LIST_ROW_PADDING - galley.size().x, text_top), galley, colors.text_weak);
    }
    response
  }
}


/// Logo at the top of a [`Sidebar`], in the icon column and in line with the window title.
#[derive(Debug, Clone)]
pub enum Logo {
  /// Rounded square in the accent colour with one or two letters: a stand-in until the app has its logo.
  Placeholder(String),
  /// Image, drawn with the placeholder's rounded corners. A texture loaded once needs nothing else: `Logo::Image(egui::ImageSource::Texture(egui::load::SizedTexture::from_handle(&texture)))`. For a PNG file, [`Logo::png`] needs nothing else either. Other files (`egui::include_image!("../assets/logo.png")`, paths, URIs) need egui's image loaders: add `egui_extras` with its `image` feature (`svg` for SVG files) and call `egui_extras::install_image_loaders(&ctx)` once.
  Image(egui::ImageSource<'static>),
  /// Bytes of a PNG file, e.g. from `include_bytes!`: see [`Logo::png`].
  Png(&'static [u8]),
}


impl Logo {
  /// Side of the logo square \[px\].
  pub const SIZE: f32 = LOGO_SIZE;


  /// Placeholder with `letters` (keep it to one or two).
  pub fn placeholder(letters: impl Into<String>) -> Self {
    Logo::Placeholder(letters.into())
  }


  /// Logo from the bytes of a PNG file, e.g. `Logo::png(include_bytes!("../assets/logo.png"))`. It is read once and stays smooth when drawn smaller; an unreadable file shows nothing.
  pub fn png(bytes: &'static [u8]) -> Self {
    Logo::Png(bytes)
  }


  /// Texture of a PNG file, made the first time and then kept by egui.
  fn texture(ctx: &egui::Context, bytes: &'static [u8]) -> Option<egui::TextureHandle> {
    // The bytes are part of the program, so where they are identifies them.
    let id = egui::Id::unique("airframe_logo").with(bytes.as_ptr() as usize);
    if let Some(texture) = ctx.data(|data| data.get_temp::<Option<egui::TextureHandle>>(id)) {
      return texture;
    }
    let texture = eframe::icon_data::from_png_bytes(bytes).ok().map(|icon| {
      let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
      let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
      ctx.load_texture("airframe_logo", image, options)
    });
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
  }


  /// Draws the logo centred on `center`.
  fn paint(&self, ui: &Ui, center: egui::Pos2) {
    let colors = palette(ui);
    let rect = egui::Rect::from_center_size(center, Vec2::splat(Self::SIZE));
    let radius = Theme::get(ui.ctx()).radius_small + LOGO_RADIUS_EXTRA;

    match self {
      Logo::Placeholder(letters) => {
        ui.painter().rect_filled(rect, radius, colors.accent);
        ui.painter().text(center, egui::Align2::CENTER_CENTER, letters, egui::FontId::proportional(LOGO_TEXT_SIZE), colors.on_accent);
      }
      Logo::Image(source) => {
        egui::Image::new(source.clone()).fit_to_exact_size(rect.size()).corner_radius(radius).paint_at(ui, rect);
      }
      Logo::Png(bytes) => {
        if let Some(texture) = Self::texture(ui.ctx(), bytes) {
          egui::Image::new(&texture).fit_to_exact_size(rect.size()).corner_radius(radius).paint_at(ui, rect);
        }
      }
    }
  }
}


/// Side panel in the chrome colour. Collapsed it shows its items as icons only; put [`Sidebar::toggle`] in the status bar to open and close it.
#[must_use = "call `.show(ui, |ui| ...)`"]
pub struct Sidebar {
  id: egui::IdSalt,
  width: f32,
  collapsed: bool,
  logo: Option<Logo>,
}


impl Sidebar {
  /// Width of a collapsed (icons only) sidebar \[px\].
  pub const COLLAPSED_WIDTH: f32 = SIDEBAR_COLLAPSED_WIDTH;


  pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
    Sidebar {
      id: egui::IdSalt::new(id_salt),
      width: SIDEBAR_WIDTH,
      collapsed: false,
      logo: None,
    }
  }


  /// Logo in the top-left corner, in line with the window title. The sidebar then also keeps the title row ([`Decorations::TOP_INSET`](crate::Decorations::TOP_INSET)) free, so the items start below it.
  pub fn logo(mut self, logo: Logo) -> Self {
    self.logo = Some(logo);
    self
  }


  /// Width when expanded \[px\].
  pub fn width(mut self, width: f32) -> Self {
    self.width = width;
    self
  }


  /// Icons only, at [`Sidebar::COLLAPSED_WIDTH`].
  pub fn collapsed(mut self, collapsed: bool) -> Self {
    self.collapsed = collapsed;
    self
  }


  /// Adds the sidebar on the left of `ui`. Call it before the central panel.
  pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    let width = if self.collapsed {
      Self::COLLAPSED_WIDTH
    } else {
      self.width
    };

    egui::Panel::left(self.id)
      .exact_size(width)
      .resizable(false)
      .frame(egui::Frame::new().fill(palette(ui).chrome).inner_margin(egui::Margin::symmetric(SIDEBAR_MARGIN, SIDEBAR_MARGIN_VERTICAL)))
      .show(ui, |ui| {
        if let Some(logo) = &self.logo {
          let row_height = WINDOW_TOP_INSET - SIDEBAR_MARGIN_VERTICAL as f32;
          let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::hover());
          // Same column as the item icons, and as far from the top edge as from the left edge.
          let side_gap = SIDEBAR_MARGIN as f32 + ((SIDEBAR_ITEM_ICON_COLUMN - LOGO_SIZE) / 2.0);
          let center = egui::pos2(row.left() + (SIDEBAR_ITEM_ICON_COLUMN / 2.0), (row.top() - SIDEBAR_MARGIN_VERTICAL as f32) + side_gap + (LOGO_SIZE / 2.0));
          logo.paint(ui, center);
        }

        ui.spacing_mut().item_spacing.y = SIDEBAR_ITEM_GAP;
        add_contents(ui)
      })
  }


  /// One item per page in `pages`, with its label and icon; clicking one makes it the current `page`. For the contents of [`Sidebar::show`].
  pub fn pages<Page: Choice>(ui: &mut Ui, page: &mut Page, pages: &[Page]) {
    for option in pages {
      if ui.add(SidebarItem::new(option.icon().unwrap_or_default(), option.label()).selected(page == option)).clicked() {
        *page = *option;
      }
    }
  }


  /// Button that opens and closes the sidebar, for the left end of a [`StatusBar`](crate::StatusBar). It sits in a cell exactly as wide as the collapsed sidebar, under its icons, followed by a vertical divider. Returns the button's response; `collapsed` is flipped on click.
  pub fn toggle(ui: &mut Ui, collapsed: &mut bool) -> Response {
    let colors = palette(ui);
    let bar = ui.max_rect();
    let left = bar.left() - BAR_MARGIN as f32;
    let cell = egui::Rect::from_min_max(egui::pos2(left, bar.top()), egui::pos2(left + Self::COLLAPSED_WIDTH, bar.bottom()));

    let (icon, tooltip) = if *collapsed {
      (SIDEBAR_SIMPLE, "Expand the sidebar")
    } else {
      (SIDEBAR, "Collapse the sidebar")
    };
    let size = icon_button_size(Theme::get(ui.ctx()).icon_size);
    let response = ui.put(egui::Rect::from_center_size(cell.center(), size), IconButton::new(icon).tooltip(tooltip));
    if response.clicked() {
      *collapsed = !*collapsed;
    }

    // Divider in line with the sidebar's right edge, the full height of the bar.
    ui.painter().vline(cell.right(), bar.y_range(), Stroke::new(BORDER_WIDTH, colors.border));
    let gap = (cell.right() + SIDEBAR_TOGGLE_GAP) - ui.cursor().left();
    if gap > 0.0 {
      ui.add_space(gap);
    }

    response
  }
}


/// Entry of a [`Sidebar`]: icon and label, highlighted while selected. The icon keeps the same size and place whether the sidebar is open or closed; when it is too narrow the label is hidden and shown as a tooltip instead.
#[must_use = "add it with `ui.add(sidebar_item)`"]
pub struct SidebarItem {
  icon: &'static str,
  text: String,
  selected: bool,
}


impl SidebarItem {
  pub fn new(icon: &'static str, text: impl Into<String>) -> Self {
    SidebarItem {
      icon,
      text: text.into(),
      selected: false,
    }
  }


  pub fn selected(mut self, selected: bool) -> Self {
    self.selected = selected;
    self
  }
}


impl Widget for SidebarItem {
  fn ui(self, ui: &mut Ui) -> Response {
    let colors = palette(ui);
    let theme = Theme::get(ui.ctx());
    let icon_only = ui.available_width() < SIDEBAR_ITEM_ICON_ONLY_WIDTH;

    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), SIDEBAR_ITEM_HEIGHT), Sense::click());
    let (fill, color) = item_colors(ui, &colors, self.selected, response.hovered());
    ui.painter().rect_filled(rect, theme.radius_small, fill);

    let icon_center = egui::pos2(rect.left() + (SIDEBAR_ITEM_ICON_COLUMN / 2.0), rect.center().y);
    crate::icons::paint(ui.painter(), icon_center, self.icon, theme.icon_size * SIDEBAR_ITEM_ICON_SCALE, color);

    if icon_only {
      return response.on_hover_text(self.text);
    }
    let label = ui.painter().layout_no_wrap(self.text, egui::FontId::proportional(TEXT_SIZE_LABEL), color);
    let label_pos = egui::pos2(rect.left() + SIDEBAR_ITEM_ICON_COLUMN, rect.center().y - (label.size().y / 2.0));
    ui.painter().with_clip_rect(rect).galley(label_pos, label, color);

    response
  }
}
