//! Theme: colour palettes for light and dark mode, fonts, corner radii and sizes. Every Airframe component reads its colours from here.
//!
//! A theme is made from four colours per mode ([`ThemeColors`]: background, secondary background, accent, text). The rest of the [`Palette`] (cards, borders, weak text, hover fills, status and chart colours) is derived from those four with [`crate::color`], so it stays in the same family, and derived text colours are pushed until they meet the WCAG contrast ratios.
//!
//! ```ignore
//! // Once, when the app starts (e.g. in the eframe creation closure):
//! airframe_kit::Theme::default().install(&creation.egui_ctx);
//! // Own colours, and a custom font (any TTF / OTF file):
//! airframe_kit::Theme::from_colors(light, dark).font("Inter", include_bytes!("../assets/Inter-Regular.ttf")).install(&ctx);
//! // In a component:
//! let colors = airframe_kit::palette(ui);
//! ```



use std::sync::{Arc, OnceLock};

use eframe::egui;
use egui::{Color32, Context, Id};

use crate::color::{contrast_ratio, mix, oklch, relative_luminance, to_oklch, with_contrast, with_contrast_towards};
use crate::utils::constants::{
  COLOR_CONTRAST_GRAPHICS, COLOR_CONTRAST_TEXT, THEME_ACCENT_TINT, THEME_BORDER_ACTIVE_MIX, THEME_BORDER_HOVER_MIX, THEME_BORDER_MIX, THEME_CARD_MARGIN, THEME_CLASSIC_DARK,
  THEME_CLASSIC_LIGHT, THEME_CONTROL_MIX, THEME_DARK_LUMINANCE, THEME_GROUP_SIZE, THEME_HEADING_SIZE, THEME_HUE_ERROR, THEME_HUE_INFO, THEME_HUE_SERIES, THEME_HUE_SUCCESS,
  THEME_HUE_WARNING, THEME_ICON_SIZE, THEME_ID, THEME_MENU_MARGIN, THEME_ON_ACCENT_CONTRAST, THEME_RADIUS, THEME_RADIUS_SMALL, THEME_SCENE_AXIS_MIX, THEME_SCENE_GRID_MIX,
  THEME_SERIES_CHROMA_EXTRA, THEME_SERIES_LIGHTNESS, THEME_STATUS_CHROMA_OFFSET, THEME_STATUS_CHROMA_RANGE, THEME_STATUS_LIGHTNESS, THEME_STRIPE_MIX, THEME_SURFACE_MIX,
  THEME_TEXT_MIX, THEME_TEXT_WEAK_MIX, THEME_TITLE_SIZE, THEME_WARM_DARK, THEME_WARM_LIGHT, THEME_WINDOW_CLOSE, THEME_WINDOW_INACTIVE, THEME_WINDOW_MAXIMIZE,
  THEME_WINDOW_MINIMIZE,
};
#[cfg(target_os = "linux")]
use crate::utils::constants::{
  THEME_PORTAL_DARK, THEME_PORTAL_DESTINATION, THEME_PORTAL_KEY, THEME_PORTAL_LIGHT, THEME_PORTAL_METHODS, THEME_PORTAL_NAMESPACE, THEME_PORTAL_PATH, THEME_PORTAL_TIMEOUT_MS,
};
// Public name of the hover darkening of the window buttons, kept for apps that use it.
pub use crate::utils::constants::THEME_HOVER_DARKEN as HOVER_DARKEN;





// ==================== FUNCTIONS ====================
/// Colour from a hex value written as `0xRRGGBB`.
pub const fn hex(value: u32) -> Color32 {
  Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}


/// Colour scaled towards black: `factor` 1 keeps it, 0 gives black. Alpha is kept.
pub fn darken(color: Color32, factor: f32) -> Color32 {
  let scale = |channel: u8| ((channel as f32) * factor).round().clamp(0.0, 255.0) as u8;

  Color32::from_rgba_premultiplied(scale(color.r()), scale(color.g()), scale(color.b()), color.a())
}


/// Translucent version of `color`: `alpha` 0 is invisible, 1 is the colour itself. Used for tinted backgrounds.
pub fn tint(color: Color32, alpha: f32) -> Color32 {
  color.gamma_multiply(alpha)
}


/// Colours of the current light / dark mode of `ui`.
pub fn palette(ui: &egui::Ui) -> Palette {
  Theme::get(ui.ctx()).palette(ui.visuals().dark_mode)
}


/// Makes "System" follow the light / dark mode of the operating system where egui cannot see it.
///
/// Windows and macOS: winit reports the system theme and its changes to egui, so nothing is needed.
///
/// Linux: winit 0.30 never reports it (neither X11 nor Wayland), so egui uses its fallback theme. The desktop portal is asked on a background thread, so a slow portal does not delay the app, and its answer becomes the fallback theme. Without an answer the fallback stays as it is (light). A change in the system is seen the next time this runs, not live.
#[cfg(target_os = "linux")]
fn update_system_theme(ctx: &Context) {
  let ctx = ctx.clone();
  std::thread::spawn(move || {
    if let Some(theme) = read_portal_color_scheme() {
      ctx.options_mut(|options| options.fallback_theme = theme);
      ctx.request_repaint();
    }
  });
}


/// Does nothing: winit already reports the system theme on this platform (see the Linux version).
#[cfg(not(target_os = "linux"))]
fn update_system_theme(_ctx: &Context) {}


/// Colour scheme the Linux desktop prefers, read from the desktop portal with `dbus-send` (from the `dbus` package, present on nearly every desktop). `None` when the desktop has no preference, or when the portal or `dbus-send` is missing.
#[cfg(target_os = "linux")]
fn read_portal_color_scheme() -> Option<egui::Theme> {
  for method in THEME_PORTAL_METHODS {
    let arguments = [
      "--session".to_owned(),
      "--print-reply=literal".to_owned(),
      format!("--reply-timeout={THEME_PORTAL_TIMEOUT_MS}"),
      format!("--dest={THEME_PORTAL_DESTINATION}"),
      THEME_PORTAL_PATH.to_owned(),
      method.to_owned(),
      format!("string:{THEME_PORTAL_NAMESPACE}"),
      format!("string:{THEME_PORTAL_KEY}"),
    ];

    // `dbus-send` is not installed: nothing else to try.
    let Ok(output) = std::process::Command::new("dbus-send").args(arguments).output() else {
      return None;
    };

    // No portal, or a portal older than this method: try the next one.
    if !output.status.success() {
      continue;
    }

    return parse_color_scheme(&String::from_utf8_lossy(&output.stdout));
  }

  None
}


/// Theme from the reply of `dbus-send --print-reply=literal`, which ends with the value: `variant uint32 1` (`ReadOne`) or `variant variant uint32 1` (`Read`).
/// See `XDGPORTAL` in `docs/references.md`.
#[cfg(target_os = "linux")]
fn parse_color_scheme(reply: &str) -> Option<egui::Theme> {
  let value: u32 = reply.split_whitespace().last()?.parse().ok()?;

  match value {
    THEME_PORTAL_DARK => Some(egui::Theme::Dark),
    THEME_PORTAL_LIGHT => Some(egui::Theme::Light),
    _ => None,
  }
}



// ==================== STRUCTS ====================
/// Meaning of a component, which picks its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
  #[default]
  Neutral,
  Accent,
  Success,
  Warning,
  Error,
  Info,
}


/// The four colours a theme is made from, for one mode. Every other colour of the [`Palette`] is derived from them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeColors {
  /// Content background.
  pub background: Color32,
  /// Secondary background: bars, sidebar and floating tabs. Cards and panels sit between it and the background.
  pub secondary: Color32,
  /// Primary buttons, selection, focus outlines. Text on it is a light or dark shade of it, on the background's side when readable.
  pub accent: Color32,
  /// Main text: titles and values. Normal and weak text are shades of it.
  pub text: Color32,
}


impl ThemeColors {
  /// Warm, dark: slate, grey, sand and parchment.
  pub const WARM_DARK: ThemeColors = THEME_WARM_DARK;
  /// Warm, light: cream, warm grey, blue and slate.
  pub const WARM_LIGHT: ThemeColors = THEME_WARM_LIGHT;
  /// Classic, dark: near black, dark grey, deep blue, white (Airframe's first look).
  pub const CLASSIC_DARK: ThemeColors = THEME_CLASSIC_DARK;
  /// Classic, light: white, light grey, blue, dark blue-grey.
  pub const CLASSIC_LIGHT: ThemeColors = THEME_CLASSIC_LIGHT;
}


/// Colours of one mode (light or dark). Usually derived from [`ThemeColors`] with [`Palette::from_colors`]; any field can be changed afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Hash)]
pub struct Palette {
  /// Main accent: primary buttons, selection, focus outlines.
  pub accent: Color32,
  /// Text and icons drawn on an accent fill.
  pub on_accent: Color32,
  /// Background of the content area.
  pub background: Color32,
  /// Neutral cards and panels.
  pub surface: Color32,
  /// Window chrome: bars, sidebar and floating tabs (the secondary background).
  pub chrome: Color32,
  /// Lines around cards, inputs and tables.
  pub border: Color32,
  pub text: Color32,
  pub text_strong: Color32,
  pub text_weak: Color32,
  /// Fills of plain buttons and other controls: normal, hovered, pressed.
  pub control: Color32,
  pub control_hover: Color32,
  pub control_active: Color32,
  pub success: Color32,
  pub warning: Color32,
  pub error: Color32,
  pub info: Color32,
  /// Window buttons (close, minimise, maximise), and all three while the window is not focused. Their ring and hover colour is the same colour at 80 % brightness.
  pub window_close: Color32,
  pub window_minimize: Color32,
  pub window_maximize: Color32,
  pub window_inactive: Color32,
  /// Colours of data series in charts and 3D scenes, in order (the first three are also the X, Y, Z axis colours).
  pub series: [Color32; 8],
  /// Floor grid and axis lines of 3D scenes.
  pub scene_grid: Color32,
  pub scene_axis: Color32,
}


impl Palette {
  /// Derives a full palette from four colours. Dark or light mode follows the background. Derived colours are mixes and lightness changes of the four (status and series colours keep their usual hues so red still means error, but take the theme's saturation), and text colours are pushed until they reach WCAG AA contrast on cards and bars. The window buttons always use the WhiteSur colours.
  pub fn from_colors(colors: ThemeColors) -> Palette {
    let ThemeColors { background, secondary, accent, text } = colors;
    let dark = relative_luminance(background) < THEME_DARK_LUMINANCE;
    let mode = if dark {
      0
    } else {
      1
    };

    let surface = mix(background, secondary, THEME_SURFACE_MIX);
    // Secondary text must also be readable on whichever of cards and bars is closer to the text colour.
    let closest = if contrast_ratio(text, surface) < contrast_ratio(text, secondary) {
      surface
    } else {
      secondary
    };
    let text_normal = with_contrast(mix(text, background, THEME_TEXT_MIX), closest, COLOR_CONTRAST_TEXT);
    let text_weak = with_contrast(mix(text, background, THEME_TEXT_WEAK_MIX), closest, COLOR_CONTRAST_TEXT);

    let chroma = (THEME_STATUS_CHROMA_OFFSET + to_oklch(accent)[1]).clamp(THEME_STATUS_CHROMA_RANGE.0, THEME_STATUS_CHROMA_RANGE.1);
    let status = |hue: f32| with_contrast(oklch(THEME_STATUS_LIGHTNESS[mode], chroma, hue), surface, COLOR_CONTRAST_TEXT);
    let success = status(THEME_HUE_SUCCESS);
    let warning = status(THEME_HUE_WARNING);
    let error = status(THEME_HUE_ERROR);
    let info = status(THEME_HUE_INFO);
    let series = THEME_HUE_SERIES.map(|hue| with_contrast(oklch(THEME_SERIES_LIGHTNESS[mode], chroma + THEME_SERIES_CHROMA_EXTRA, hue), background, COLOR_CONTRAST_GRAPHICS));

    Palette {
      accent,
      on_accent: {
        let (extreme, lighter) = if dark {
          (Color32::BLACK, false)
        } else {
          (Color32::WHITE, true)
        };
        let towards_background = contrast_ratio(accent, extreme) >= COLOR_CONTRAST_TEXT;
        with_contrast_towards(accent, accent, THEME_ON_ACCENT_CONTRAST, lighter == towards_background)
      },
      background,
      surface,
      chrome: secondary,
      border: mix(secondary, text, THEME_BORDER_MIX),
      text: text_normal,
      text_strong: text,
      text_weak,
      control: mix(surface, text, THEME_CONTROL_MIX[0]),
      control_hover: mix(surface, text, THEME_CONTROL_MIX[1]),
      control_active: mix(surface, text, THEME_CONTROL_MIX[2]),
      success,
      warning,
      error,
      info,
      window_close: THEME_WINDOW_CLOSE[mode],
      window_minimize: THEME_WINDOW_MINIMIZE[mode],
      window_maximize: THEME_WINDOW_MAXIMIZE[mode],
      window_inactive: THEME_WINDOW_INACTIVE[mode],
      series,
      scene_grid: mix(background, text, THEME_SCENE_GRID_MIX),
      scene_axis: mix(background, text, THEME_SCENE_AXIS_MIX),
    }
  }


  /// Colour of a [`Tone`]. Neutral is the normal text colour.
  pub fn tone(&self, tone: Tone) -> Color32 {
    match tone {
      Tone::Neutral => self.text,
      Tone::Accent => self.accent,
      Tone::Success => self.success,
      Tone::Warning => self.warning,
      Tone::Error => self.error,
      Tone::Info => self.info,
    }
  }


  /// Colour of data series `index`; wraps around after the last one.
  pub fn series(&self, index: usize) -> Color32 {
    self.series[index % self.series.len()]
  }
}


/// Font file used instead of one of egui's default fonts: a name for it and the bytes of a TTF / OTF file (e.g. from `include_bytes!`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CustomFont {
  pub name: &'static str,
  pub bytes: &'static [u8],
}


impl std::fmt::Debug for CustomFont {
  fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(formatter, "CustomFont({}, {} bytes)", self.name, self.bytes.len())
  }
}


/// Complete theme: both palettes, fonts, shapes and sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
  pub light: Palette,
  pub dark: Palette,
  /// Font for all normal text; `None` keeps egui's default (Ubuntu Light).
  pub font: Option<CustomFont>,
  /// Font for code and monospace text; `None` keeps egui's default (Hack).
  pub monospace_font: Option<CustomFont>,
  /// Corner radius of cards and floating tabs \[px\].
  pub radius: u8,
  /// Corner radius of buttons and inputs \[px\].
  pub radius_small: u8,
  /// Inner margin of cards \[px\].
  pub card_margin: i8,
  /// Size of icons in bars and icon buttons \[px\].
  pub icon_size: f32,
  /// Font sizes of card titles, section headings and group labels \[px\].
  pub title_size: f32,
  pub heading_size: f32,
  pub group_size: f32,
  /// Opacity of accent tints (hovered tabs, the highlighted title, cards with an accent tone) (0 to 1).
  pub accent_tint: f32,
}


impl Default for Theme {
  /// The classic theme.
  fn default() -> Self {
    Theme::classic()
  }
}


impl Theme {
  /// Theme made from four colours for light mode and four for dark mode, with Airframe's default fonts, shapes and sizes.
  pub fn from_colors(light: ThemeColors, dark: ThemeColors) -> Theme {
    Theme {
      light: Palette::from_colors(light),
      dark: Palette::from_colors(dark),
      font: None,
      monospace_font: None,
      radius: THEME_RADIUS,
      radius_small: THEME_RADIUS_SMALL,
      card_margin: THEME_CARD_MARGIN,
      icon_size: THEME_ICON_SIZE,
      title_size: THEME_TITLE_SIZE,
      heading_size: THEME_HEADING_SIZE,
      group_size: THEME_GROUP_SIZE,
      accent_tint: THEME_ACCENT_TINT,
    }
  }


  /// Slate and taupe in dark mode, cream and blue in light mode.
  pub fn warm() -> Theme {
    Theme::from_colors(ThemeColors::WARM_LIGHT, ThemeColors::WARM_DARK)
  }


  /// White and grey with a blue accent: Airframe's first look, and the default theme.
  pub fn classic() -> Theme {
    Theme::from_colors(ThemeColors::CLASSIC_LIGHT, ThemeColors::CLASSIC_DARK)
  }


  /// Uses a TTF / OTF font for all normal text, e.g. `.font("Inter", include_bytes!("../assets/Inter-Regular.ttf"))`. egui's default font stays as a fallback for characters the font lacks.
  pub fn font(mut self, name: &'static str, bytes: &'static [u8]) -> Self {
    self.font = Some(CustomFont { name, bytes });
    self
  }


  /// Uses a TTF / OTF font for code and other monospace text.
  pub fn monospace_font(mut self, name: &'static str, bytes: &'static [u8]) -> Self {
    self.monospace_font = Some(CustomFont { name, bytes });
    self
  }


  /// Makes this the theme of `ctx`: stores it, sets the fonts (custom ones first, then egui's and the icon font) and applies the palettes to egui's own widgets, so plain egui widgets match Airframe ones. Call it once at start-up; calling it again (e.g. from a theme picker) replaces the theme. It does not change the light / dark / system choice, which starts at system. On Linux, where winit does not report the system theme, it asks the desktop portal for it in the background; without an answer, "System" is light.
  pub fn install(self, ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (custom, family) in [(self.font, egui::FontFamily::Proportional), (self.monospace_font, egui::FontFamily::Monospace)] {
      if let Some(custom) = custom {
        fonts.font_data.insert(custom.name.to_owned(), Arc::new(egui::FontData::from_static(custom.bytes)));
        fonts.families.entry(family).or_default().insert(0, custom.name.to_owned());
      }
    }
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);

    ctx.data_mut(|data| data.insert_temp(Id::unique(THEME_ID), self));

    // "System" follows the operating system when it reports a theme; when it does not (e.g. under WSL), use light instead of egui's dark default.
    ctx.options_mut(|options| options.fallback_theme = egui::Theme::Light);
    update_system_theme(ctx);

    for (mode, palette) in [(egui::Theme::Light, self.light), (egui::Theme::Dark, self.dark)] {
      ctx.style_mut_of(mode, |style| self.apply(style, &palette));
    }
  }


  /// The theme installed in `ctx`, or the default one if none was installed.
  pub fn get(ctx: &Context) -> Theme {
    // Deriving a palette takes tens of microseconds and components call this many times per frame, so the fallback is derived once.
    static DEFAULT: OnceLock<Theme> = OnceLock::new();
    ctx.data(|data| data.get_temp(Id::unique(THEME_ID))).unwrap_or_else(|| *DEFAULT.get_or_init(Theme::default))
  }


  /// Palette for dark (`true`) or light mode.
  pub fn palette(&self, dark_mode: bool) -> Palette {
    if dark_mode {
      self.dark
    } else {
      self.light
    }
  }


  /// Copies the palette into an egui style: backgrounds, text, selection and the fills of egui's own buttons, sliders and combo boxes.
  fn apply(&self, style: &mut egui::Style, palette: &Palette) {
    let visuals = &mut style.visuals;
    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke.color = palette.on_accent;
    visuals.hyperlink_color = palette.info;
    visuals.weak_text_color = Some(palette.text_weak);
    visuals.faint_bg_color = mix(palette.surface, palette.text_strong, THEME_STRIPE_MIX);
    visuals.extreme_bg_color = palette.background;
    visuals.code.bg_color = palette.chrome;
    visuals.window_fill = palette.surface;
    visuals.window_stroke.color = palette.border;
    visuals.panel_fill = palette.surface;
    visuals.warn_fg_color = palette.warning;
    visuals.error_fg_color = palette.error;
    visuals.text_cursor.stroke.color = palette.text_strong;
    visuals.window_corner_radius = egui::CornerRadius::same(self.radius);
    visuals.menu_corner_radius = egui::CornerRadius::same(self.radius);
    // Popups and menus: a little more room between their edges and their contents.
    style.spacing.menu_margin = egui::Margin::same(THEME_MENU_MARGIN);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.surface;
    widgets.noninteractive.weak_bg_fill = palette.surface;
    widgets.noninteractive.bg_stroke.color = palette.border;
    widgets.noninteractive.fg_stroke.color = palette.text;

    let radius = egui::CornerRadius::same(self.radius_small);
    let states = [
      (&mut widgets.inactive, palette.control, palette.border),
      (&mut widgets.hovered, palette.control_hover, mix(palette.border, palette.text_strong, THEME_BORDER_HOVER_MIX)),
      (&mut widgets.active, palette.control_active, mix(palette.border, palette.text_strong, THEME_BORDER_ACTIVE_MIX)),
      (&mut widgets.open, palette.control_hover, palette.border),
    ];
    for (widget, fill, stroke) in states {
      widget.bg_fill = fill;
      widget.weak_bg_fill = fill;
      widget.bg_stroke.color = stroke;
      widget.fg_stroke.color = palette.text_strong;
      widget.corner_radius = radius;
    }
  }
}


/// Classic light colours, put in place while a view is drawn for a PDF export, whatever the app's theme and mode: the app's fonts, shapes and sizes stay. `end` puts the app's theme and style back.
pub(crate) struct ExportTheme {
  style: Arc<egui::Style>,
  /// Theme stored in the context before, if one was installed.
  theme: Option<Theme>,
}


impl ExportTheme {
  pub(crate) fn begin(ui: &mut egui::Ui) -> ExportTheme {
    let ctx = ui.ctx().clone();
    let saved_theme = ctx.data(|data| data.get_temp::<Theme>(Id::unique(THEME_ID)));
    let classic = Palette::from_colors(ThemeColors::CLASSIC_LIGHT);
    // Both palettes, so components that read the dark one also get Classic light.
    let export = Theme {
      light: classic,
      dark: classic,
      ..Theme::get(&ctx)
    };
    ctx.data_mut(|data| data.insert_temp(Id::unique(THEME_ID), export));

    // The view's own style (spacing, text sizes), with egui's light visuals under Airframe's colours.
    let saved_style = ui.style().clone();
    let mut style = (*saved_style).clone();
    style.visuals = egui::Visuals::light();
    export.apply(&mut style, &classic);
    ui.set_style(style);
    ExportTheme {
      style: saved_style,
      theme: saved_theme,
    }
  }


  pub(crate) fn end(self, ui: &mut egui::Ui) {
    ui.set_style(self.style);
    ui.ctx().data_mut(|data| {
      if let Some(theme) = self.theme {
        data.insert_temp(Id::unique(THEME_ID), theme);
      } else {
        data.remove_temp::<Theme>(Id::unique(THEME_ID));
      }
    });
  }
}


/// Light / dark / system switch: a [`Segmented`](crate::Segmented) control bound to egui's theme preference, so it changes the theme of the whole app.
#[must_use = "add it with `ui.add(theme_switch)`"]
#[derive(Debug, Clone, Copy, Default)]
pub struct ThemeSwitch {
  icons_only: bool,
}


impl ThemeSwitch {
  pub fn new() -> Self {
    ThemeSwitch::default()
  }


  /// Shows only the desktop, sun and moon icons, with "System", "Light" and "Dark" as their tooltips (see [`Segmented::icons_only`](crate::Segmented::icons_only)).
  pub fn icons_only(mut self, icons_only: bool) -> Self {
    self.icons_only = icons_only;
    self
  }
}


impl egui::Widget for ThemeSwitch {
  fn ui(self, ui: &mut egui::Ui) -> egui::Response {
    use crate::icons::{DESKTOP, MOON, SUN};

    let options = [
      (egui::ThemePreference::System, format!("{DESKTOP} System")),
      (egui::ThemePreference::Light, format!("{SUN} Light")),
      (egui::ThemePreference::Dark, format!("{MOON} Dark")),
    ];
    let labels: Vec<(egui::ThemePreference, &str)> = options.iter().map(|(theme, label)| (*theme, label.as_str())).collect();

    let mut preference = ui.ctx().options(|options| options.theme_preference);
    let response = ui.add(crate::Segmented::new(&mut preference, &labels).icons_only(self.icons_only));
    if response.changed() {
      ui.ctx().set_theme(preference);

      // Read the system theme again, so a change made in the system since start-up is seen.
      if preference == egui::ThemePreference::System {
        update_system_theme(ui.ctx());
      }
    }
    response
  }
}



// ==================== TESTS ====================
#[cfg(all(test, target_os = "linux"))]
mod tests {
  use super::*;


  #[test]
  fn parse_color_scheme_reads_both_reply_forms() {
    // `ReadOne` wraps the value in one variant, the deprecated `Read` in two.
    assert_eq!(parse_color_scheme("   variant       uint32 1\n"), Some(egui::Theme::Dark));
    assert_eq!(parse_color_scheme("   variant       variant       uint32 2\n"), Some(egui::Theme::Light));
  }


  #[test]
  fn parse_color_scheme_without_preference_is_none() {
    assert_eq!(parse_color_scheme("   variant       uint32 0\n"), None);
    assert_eq!(parse_color_scheme("   variant       uint32 7\n"), None);
    assert_eq!(parse_color_scheme(""), None);
    assert_eq!(parse_color_scheme("garbage"), None);
  }
}
