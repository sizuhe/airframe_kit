//! Theme: colour palettes for light and dark mode, fonts, corner radii and sizes. Every Airframe component reads its colours from here.
//!
//! A theme is made from four colours per mode ([`ThemeColors`]: background, secondary background, accent, text). The rest of the [`Palette`] (cards, borders, weak text, hover fills, status and chart colours) is derived from those four with [`crate::color`], so it stays in the same family, and derived text colours are pushed until they meet the WCAG contrast ratios.
//!
//! ```ignore
//! // Once, when the app starts (e.g. in the eframe creation closure):
//! airframe::Theme::default().install(&creation.egui_ctx);
//! // Own colours, and a custom font (any TTF / OTF file):
//! airframe::Theme::from_colors(light, dark).font("Inter", include_bytes!("../assets/Inter-Regular.ttf")).install(&ctx);
//! // In a component:
//! let colors = airframe::palette(ui);
//! ```



use std::sync::{Arc, OnceLock};

use eframe::egui;
use egui::{Color32, Context, Id};

use crate::color::{CONTRAST_GRAPHICS, CONTRAST_TEXT, contrast_ratio, mix, oklch, relative_luminance, to_oklch, with_contrast, with_contrast_towards};





// ==================== CONSTANTS ====================
/// Key under which the installed theme is stored in egui's memory.
const THEME_ID: &str = "airframe_theme";

/// Hover colours of the window buttons are this fraction of the normal brightness.
pub const HOVER_DARKEN: f32 = 0.8;

/// Backgrounds with a lower relative luminance than this are dark mode (0 black, 1 white).
const DARK_LUMINANCE: f32 = 0.18;

/// How far cards and panels go from the background towards the secondary background (0 to 1).
const SURFACE_MIX: f32 = 0.4;
/// How far borders go from the secondary background towards the text (0 to 1).
const BORDER_MIX: f32 = 0.16;
/// How far normal and weak text go from the main text towards the background (0 to 1), before the contrast check.
const TEXT_MIX: f32 = 0.15;
const TEXT_WEAK_MIX: f32 = 0.45;
/// How far button fills go from the card colour towards the text: normal, hovered, pressed (0 to 1).
const CONTROL_MIX: [f32; 3] = [0.08, 0.16, 0.24];
/// How far table stripes go from the card colour towards the text (0 to 1).
const STRIPE_MIX: f32 = 0.04;
/// How far the 3D floor grid and axes go from the background towards the text (0 to 1).
const SCENE_GRID_MIX: f32 = 0.13;
const SCENE_AXIS_MIX: f32 = 0.35;

/// Hues of the status colours in Oklch \[°\]: red, amber, green, blue.
const HUE_ERROR: f32 = 27.0;
const HUE_WARNING: f32 = 70.0;
const HUE_SUCCESS: f32 = 150.0;
const HUE_INFO: f32 = 245.0;
/// Hues of the data series in Oklch \[°\]; the first three are the X, Y, Z axis colours (red, green, blue).
const HUE_SERIES: [f32; 8] = [27.0, 150.0, 250.0, 60.0, 305.0, 95.0, 350.0, 200.0];
/// Oklch lightness of status and series colours in dark and light mode, before the contrast check.
const STATUS_LIGHTNESS: [f32; 2] = [0.74, 0.55];
const SERIES_LIGHTNESS: [f32; 2] = [0.70, 0.60];
/// Chroma of status colours: this plus the accent's chroma, within the range, so muted themes get muted status colours.
const STATUS_CHROMA_OFFSET: f32 = 0.06;
const STATUS_CHROMA_RANGE: (f32, f32) = (0.07, 0.12);
/// Data series are this much more saturated than status colours, so lines and points stay easy to tell apart.
const SERIES_CHROMA_EXTRA: f32 = 0.01;
/// Space between the edges of popups and menus and their contents \[px\].
const MENU_MARGIN: i8 = 8;

/// Contrast of the text on accent fills: a shade of the accent itself, towards the background's side (white on blue in light mode) when that is readable, otherwise towards the other side.
const ON_ACCENT_CONTRAST: f32 = 5.0;
/// Window buttons as in the WhiteSur GTK theme, for dark and light mode: close, minimise, maximise, and all three while the window is not focused.
/// See <https://github.com/vinceliuice/WhiteSur-gtk-theme> (`src/sass/_colors.scss`, `$wm_button_*_bg`).
const WINDOW_CLOSE: [Color32; 2] = [hex(0xE9524A), hex(0xFE6254)];
const WINDOW_MINIMIZE: [Color32; 2] = [hex(0xF1AE1B), hex(0xFDC92D)];
const WINDOW_MAXIMIZE: [Color32; 2] = [hex(0x59C837), hex(0x28D33F)];
const WINDOW_INACTIVE: [Color32; 2] = [hex(0x5D5D5D), hex(0xCECECE)];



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
  /// Warm, dark: slate, grey, sand and parchment. The sand is `#948979` made a little lighter and more saturated, so it stands out.
  pub const WARM_DARK: ThemeColors = ThemeColors {
    background: hex(0x222831),
    secondary: hex(0x393E46),
    accent: hex(0xB29973),
    text: hex(0xDFD0B8),
  };

  /// Warm, light: cream, warm grey, blue and slate (the dark background).
  pub const WARM_LIGHT: ThemeColors = ThemeColors {
    background: hex(0xF5EDE3),
    secondary: hex(0xDED6C9),
    accent: hex(0x3A6EA5),
    text: hex(0x222831),
  };

  /// Classic, dark: near black, dark grey, deep blue, white (Airframe's first look).
  pub const CLASSIC_DARK: ThemeColors = ThemeColors {
    background: hex(0x0A0A0A),
    secondary: hex(0x282828),
    accent: hex(0x1A6A94),
    text: hex(0xFFFFFF),
  };

  /// Classic, light: white, light grey, blue (the lightest that keeps white text on it readable), dark blue-grey.
  pub const CLASSIC_LIGHT: ThemeColors = ThemeColors {
    background: hex(0xFFFFFF),
    secondary: hex(0xE8E8E8),
    accent: hex(0x2A7CB7),
    text: hex(0x1E2A36),
  };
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
    let dark = relative_luminance(background) < DARK_LUMINANCE;
    let mode = if dark {
      0
    } else {
      1
    };

    let surface = mix(background, secondary, SURFACE_MIX);
    // Secondary text must also be readable on whichever of cards and bars is closer to the text colour.
    let closest = if contrast_ratio(text, surface) < contrast_ratio(text, secondary) {
      surface
    } else {
      secondary
    };
    let text_normal = with_contrast(mix(text, background, TEXT_MIX), closest, CONTRAST_TEXT);
    let text_weak = with_contrast(mix(text, background, TEXT_WEAK_MIX), closest, CONTRAST_TEXT);

    let chroma = (STATUS_CHROMA_OFFSET + to_oklch(accent)[1]).clamp(STATUS_CHROMA_RANGE.0, STATUS_CHROMA_RANGE.1);
    let status = |hue: f32| with_contrast(oklch(STATUS_LIGHTNESS[mode], chroma, hue), surface, CONTRAST_TEXT);
    let (success, warning, error, info) = (status(HUE_SUCCESS), status(HUE_WARNING), status(HUE_ERROR), status(HUE_INFO));
    let series = HUE_SERIES.map(|hue| with_contrast(oklch(SERIES_LIGHTNESS[mode], chroma + SERIES_CHROMA_EXTRA, hue), background, CONTRAST_GRAPHICS));

    Palette {
      accent,
      on_accent: {
        let (extreme, lighter) = if dark {
          (Color32::BLACK, false)
        } else {
          (Color32::WHITE, true)
        };
        let towards_background = contrast_ratio(accent, extreme) >= CONTRAST_TEXT;
        with_contrast_towards(accent, accent, ON_ACCENT_CONTRAST, lighter == towards_background)
      },
      background,
      surface,
      chrome: secondary,
      border: mix(secondary, text, BORDER_MIX),
      text: text_normal,
      text_strong: text,
      text_weak,
      control: mix(surface, text, CONTROL_MIX[0]),
      control_hover: mix(surface, text, CONTROL_MIX[1]),
      control_active: mix(surface, text, CONTROL_MIX[2]),
      success,
      warning,
      error,
      info,
      window_close: WINDOW_CLOSE[mode],
      window_minimize: WINDOW_MINIMIZE[mode],
      window_maximize: WINDOW_MAXIMIZE[mode],
      window_inactive: WINDOW_INACTIVE[mode],
      series,
      scene_grid: mix(background, text, SCENE_GRID_MIX),
      scene_axis: mix(background, text, SCENE_AXIS_MIX),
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
  /// The warm theme.
  fn default() -> Self {
    Theme::warm()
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
      radius: 6,
      radius_small: 3,
      card_margin: 14,
      icon_size: 16.0,
      title_size: 17.0,
      heading_size: 15.0,
      group_size: 11.5,
      accent_tint: 0.10,
    }
  }


  /// Slate and taupe in dark mode, cream and blue in light mode. The default theme.
  pub fn warm() -> Theme {
    Theme::from_colors(ThemeColors::WARM_LIGHT, ThemeColors::WARM_DARK)
  }


  /// White and grey with a blue accent: Airframe's first look.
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


  /// Makes this the theme of `ctx`: stores it, sets the fonts (custom ones first, then egui's and the icon font) and applies the palettes to egui's own widgets, so plain egui widgets match Airframe ones. Call it once at start-up; calling it again (e.g. from a theme picker) replaces the theme. It does not change the light / dark / system choice, which starts at system.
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
    visuals.faint_bg_color = mix(palette.surface, palette.text_strong, STRIPE_MIX);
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
    style.spacing.menu_margin = egui::Margin::same(MENU_MARGIN);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = palette.surface;
    widgets.noninteractive.weak_bg_fill = palette.surface;
    widgets.noninteractive.bg_stroke.color = palette.border;
    widgets.noninteractive.fg_stroke.color = palette.text;

    let radius = egui::CornerRadius::same(self.radius_small);
    let states = [
      (&mut widgets.inactive, palette.control, palette.border),
      (&mut widgets.hovered, palette.control_hover, mix(palette.border, palette.text_strong, 0.3)),
      (&mut widgets.active, palette.control_active, mix(palette.border, palette.text_strong, 0.5)),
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


/// Light / dark / system switch: a [`Segmented`](crate::Segmented) control bound to egui's theme preference, so it changes the theme of the whole app.
#[must_use = "add it with `ui.add(theme_switch)`"]
#[derive(Debug, Clone, Copy, Default)]
pub struct ThemeSwitch;


impl ThemeSwitch {
  pub fn new() -> Self {
    ThemeSwitch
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
    let response = ui.add(crate::Segmented::new(&mut preference, &labels));
    if response.changed() {
      ui.ctx().set_theme(preference);
    }
    response
  }
}
