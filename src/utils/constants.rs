//! Every constant of Airframe in one place, so that sizes, colours, timings and tuning values are easy to find and change. Each section belongs to a module and its names start with that module's prefix; `SHARED` holds the values that several modules use.
//!
//! Left in the code on purpose: 0 and 1, halves and doubles, π, and the fixed coefficients of the sRGB, WCAG and Oklab formulas and of the PDF and Win32 formats, which those standards define and nobody should change.



use std::ops::RangeInclusive;
use std::time::Duration;

use eframe::egui::{Color32, Margin, Shadow, Vec2};

use crate::theme::{ThemeColors, hex};





// ==================== SHARED ====================
/// Width of borders, outlines and divider lines \[px\].
pub const BORDER_WIDTH: f32 = 1.0;
/// Width of strong outlines: focused inputs and cards with a tone \[px\].
pub const OUTLINE_WIDTH_STRONG: f32 = 1.5;

/// Opacity of the accent wash on hovered tabs, accordion headers and the clickable title, as a multiple of the theme's `accent_tint`.
pub const HOVER_TINT_FACTOR: f32 = 2.0;

/// Font sizes shared by several components \[px\]: small print (units, shortcuts, subtitles), captions, and labels of tabs, accordions, sidebar items and the window title.
pub const TEXT_SIZE_SMALL: f32 = 11.0;
pub const TEXT_SIZE_CAPTION: f32 = 12.0;
pub const TEXT_SIZE_LABEL: f32 = 14.0;

/// Space an icon button adds around its icon, in width and height \[px\].
pub const ICON_BUTTON_PADDING: Vec2 = Vec2::new(12.0, 8.0);

/// Darkest flat shading of a triangle seen edge-on, in both 3D renderers (1 = facing the camera).
pub const SCENE_AMBIENT_LIGHT: f32 = 0.35;

/// Arrow heads of 3D scenes, in both renderers: length as a fraction of the arrow, longest head \[px\] plus this many line widths, and half the head's width in head lengths.
pub const SCENE_ARROW_HEAD_FRACTION: f32 = 0.35;
pub const SCENE_ARROW_HEAD_BASE: f32 = 6.0;
pub const SCENE_ARROW_HEAD_WIDTHS: f32 = 2.5;
pub const SCENE_ARROW_HEAD_HALF_WIDTH: f32 = 0.45;



// ==================== UNIT CONVERSIONS ====================
/// Seconds to milliseconds.
pub const S_TO_MS: f64 = 1e3;
/// Fraction (0 to 1) to percent.
pub const FRACTION_TO_PERCENT: f32 = 100.0;
/// Bytes in one binary unit step (B → KiB → MiB → GiB).
pub const BYTES_PER_BINARY_UNIT: f64 = 1024.0;



// ==================== COLOR ====================
/// Contrast ratio WCAG 2 asks for normal text (level AA).
pub const COLOR_CONTRAST_TEXT: f32 = 4.5;
/// Contrast ratio WCAG 2 asks for large text, icons, outlines and other graphical objects (level AA).
pub const COLOR_CONTRAST_GRAPHICS: f32 = 3.0;

/// Steps of the bisections in `with_contrast` and the gamut mapping.
pub const COLOR_SEARCH_STEPS: u8 = 24;
/// Tolerance on linear RGB channels when checking that a colour fits in sRGB.
pub const COLOR_GAMUT_TOLERANCE: f32 = 1e-4;



// ==================== THEME ====================
/// Key under which the installed theme is stored in egui's memory.
pub const THEME_ID: &str = "airframe_theme";

/// Hover colours of the window buttons are this fraction of the normal brightness.
pub const THEME_HOVER_DARKEN: f32 = 0.8;

/// Backgrounds with a lower relative luminance than this are dark mode (0 black, 1 white).
pub const THEME_DARK_LUMINANCE: f32 = 0.18;

/// How far cards and panels go from the background towards the secondary background (0 to 1).
pub const THEME_SURFACE_MIX: f32 = 0.4;
/// How far borders go from the secondary background towards the text (0 to 1).
pub const THEME_BORDER_MIX: f32 = 0.16;
/// How far the borders of hovered and pressed egui widgets go from the border towards the text (0 to 1).
pub const THEME_BORDER_HOVER_MIX: f32 = 0.3;
pub const THEME_BORDER_ACTIVE_MIX: f32 = 0.5;
/// How far normal and weak text go from the main text towards the background (0 to 1), before the contrast check.
pub const THEME_TEXT_MIX: f32 = 0.15;
pub const THEME_TEXT_WEAK_MIX: f32 = 0.45;
/// How far button fills go from the card colour towards the text: normal, hovered, pressed (0 to 1).
pub const THEME_CONTROL_MIX: [f32; 3] = [0.08, 0.16, 0.24];
/// How far table stripes go from the card colour towards the text (0 to 1).
pub const THEME_STRIPE_MIX: f32 = 0.04;
/// How far the 3D floor grid and axes go from the background towards the text (0 to 1).
pub const THEME_SCENE_GRID_MIX: f32 = 0.13;
pub const THEME_SCENE_AXIS_MIX: f32 = 0.35;

/// Hues of the status colours in Oklch \[°\]: red, amber, green, blue.
pub const THEME_HUE_ERROR: f32 = 27.0;
pub const THEME_HUE_WARNING: f32 = 70.0;
pub const THEME_HUE_SUCCESS: f32 = 150.0;
pub const THEME_HUE_INFO: f32 = 245.0;
/// Hues of the data series in Oklch \[°\]; the first three are the X, Y, Z axis colours (red, green, blue).
pub const THEME_HUE_SERIES: [f32; 8] = [27.0, 150.0, 250.0, 60.0, 305.0, 95.0, 350.0, 200.0];
/// Oklch lightness of status and series colours in dark and light mode, before the contrast check.
pub const THEME_STATUS_LIGHTNESS: [f32; 2] = [0.74, 0.55];
pub const THEME_SERIES_LIGHTNESS: [f32; 2] = [0.70, 0.60];
/// Chroma of status colours: this plus the accent's chroma, within the range, so muted themes get muted status colours.
pub const THEME_STATUS_CHROMA_OFFSET: f32 = 0.06;
pub const THEME_STATUS_CHROMA_RANGE: (f32, f32) = (0.07, 0.12);
/// Data series are this much more saturated than status colours, so lines and points stay easy to tell apart.
pub const THEME_SERIES_CHROMA_EXTRA: f32 = 0.01;
/// Contrast of the text on accent fills: a shade of the accent itself, towards the background's side (white on blue in light mode) when that is readable, otherwise towards the other side.
pub const THEME_ON_ACCENT_CONTRAST: f32 = 5.0;

/// Space between the edges of popups and menus and their contents \[px\].
pub const THEME_MENU_MARGIN: i8 = 8;

/// Corner radius of cards and floating tabs, and of buttons and inputs \[px\].
pub const THEME_RADIUS: u8 = 6;
pub const THEME_RADIUS_SMALL: u8 = 3;
/// Inner margin of cards \[px\].
pub const THEME_CARD_MARGIN: i8 = 14;
/// Size of icons in bars and icon buttons \[px\].
pub const THEME_ICON_SIZE: f32 = 16.0;
/// Font sizes of card titles, section headings and group labels \[px\].
pub const THEME_TITLE_SIZE: f32 = 17.0;
pub const THEME_HEADING_SIZE: f32 = 15.0;
pub const THEME_GROUP_SIZE: f32 = 11.5;
/// Opacity of accent tints (hovered tabs, the highlighted title, cards with an accent tone) (0 to 1).
pub const THEME_ACCENT_TINT: f32 = 0.10;

/// Longest wait for the desktop portal to answer which colour scheme the system prefers \[ms\]. Without an answer, "System" stays light.
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_TIMEOUT_MS: u32 = 500;
/// D-Bus service and object of the desktop portal.
/// See `XDGPORTAL` in `docs/references.md`.
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_DESTINATION: &str = "org.freedesktop.portal.Desktop";
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
/// Methods that read one setting: `ReadOne` (portal version 2 and newer) first, then the deprecated `Read` for older portals.
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_METHODS: [&str; 2] = ["org.freedesktop.portal.Settings.ReadOne", "org.freedesktop.portal.Settings.Read"];
/// Namespace and key of the preferred colour scheme.
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_NAMESPACE: &str = "org.freedesktop.appearance";
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_KEY: &str = "color-scheme";
/// Values of `color-scheme`: 1 prefers dark, 2 prefers light; 0 and unknown values mean no preference.
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_DARK: u32 = 1;
#[cfg(target_os = "linux")]
pub const THEME_PORTAL_LIGHT: u32 = 2;

/// Window buttons as in the WhiteSur GTK theme, for dark and light mode: close, minimise, maximise, and all three while the window is not focused.
/// See <https://github.com/vinceliuice/WhiteSur-gtk-theme> (`src/sass/_colors.scss`, `$wm_button_*_bg`).
pub const THEME_WINDOW_CLOSE: [Color32; 2] = [hex(0xE9524A), hex(0xFE6254)];
pub const THEME_WINDOW_MINIMIZE: [Color32; 2] = [hex(0xF1AE1B), hex(0xFDC92D)];
pub const THEME_WINDOW_MAXIMIZE: [Color32; 2] = [hex(0x59C837), hex(0x28D33F)];
pub const THEME_WINDOW_INACTIVE: [Color32; 2] = [hex(0x5D5D5D), hex(0xCECECE)];

/// Warm, dark: slate, grey, sand and parchment. The sand is `#948979` made a little lighter and more saturated, so it stands out.
pub const THEME_WARM_DARK: ThemeColors = ThemeColors {
  background: hex(0x222831),
  secondary: hex(0x393E46),
  accent: hex(0xB29973),
  text: hex(0xDFD0B8),
};

/// Warm, light: cream, warm grey, blue and slate (the dark background).
pub const THEME_WARM_LIGHT: ThemeColors = ThemeColors {
  background: hex(0xF5EDE3),
  secondary: hex(0xDED6C9),
  accent: hex(0x3A6EA5),
  text: hex(0x222831),
};

/// Classic, dark: near black, dark grey, deep blue, white (Airframe's first look).
pub const THEME_CLASSIC_DARK: ThemeColors = ThemeColors {
  background: hex(0x0A0A0A),
  secondary: hex(0x282828),
  accent: hex(0x1A6A94),
  text: hex(0xFFFFFF),
};

/// Classic, light: white, light grey, blue (the lightest that keeps white text on it readable), dark blue-grey.
pub const THEME_CLASSIC_LIGHT: ThemeColors = ThemeColors {
  background: hex(0xFFFFFF),
  secondary: hex(0xE8E8E8),
  accent: hex(0x2A7CB7),
  text: hex(0x1E2A36),
};



// ==================== ICONS ====================
/// Space between an icon and its text in `icons::paint_label` \[px\].
pub const ICON_LABEL_GAP: f32 = 7.0;
/// Unicode private-use area, where icon fonts put their icons.
pub const ICON_PRIVATE_USE: RangeInclusive<char> = '\u{E000}'..='\u{F8FF}';



// ==================== BUTTONS ====================
/// Heights of buttons, toggles and segmented controls for `Size::Small`, `Size::Medium` and `Size::Large` \[px\].
pub const BUTTON_HEIGHT_SMALL: f32 = 22.0;
pub const BUTTON_HEIGHT_MEDIUM: f32 = 28.0;
pub const BUTTON_HEIGHT_LARGE: f32 = 34.0;
/// Text sizes of buttons, toggles and segmented controls for `Size::Small`, `Size::Medium` and `Size::Large` \[px\].
pub const BUTTON_TEXT_SMALL: f32 = 12.0;
pub const BUTTON_TEXT_MEDIUM: f32 = 13.5;
pub const BUTTON_TEXT_LARGE: f32 = 15.0;
/// Space between a button's edges and its icon or text \[px\].
pub const BUTTON_PADDING: f32 = 10.0;

/// Width and height of a `Switch` track, and space between its edge and the knob \[px\].
pub const SWITCH_TRACK: Vec2 = Vec2::new(34.0, 18.0);
pub const SWITCH_KNOB_INSET: f32 = 3.0;



// ==================== INPUTS ====================
/// Rows of drop-down lists and menus: height, space between the row edges and its text, and gap between rows \[px\].
pub const LIST_ROW_HEIGHT: f32 = 26.0;
pub const LIST_ROW_PADDING: f32 = 10.0;
pub const LIST_ROW_GAP: f32 = 2.0;

/// Height of the button that opens a `Select` or `Combobox` \[px\], and size of its caret relative to the theme's icon size.
pub const PICKER_HEIGHT: f32 = 24.0;
pub const PICKER_CARET_SCALE: f32 = 0.85;

/// Change in the width of a slider's value that is worth laying it out again \[px\].
pub const SLIDER_VALUE_TOLERANCE: f32 = 0.5;

/// `TextInput`: height of the field, space between its edges and the icon or text \[px\], and icon size relative to the theme's icon size.
pub const TEXT_INPUT_HEIGHT: f32 = 28.0;
pub const TEXT_INPUT_PADDING: f32 = 8.0;
pub const TEXT_INPUT_ICON_SCALE: f32 = 0.9;

/// `NumberInput`: side of the − / + buttons and gap between them and the value \[px\].
pub const NUMBER_STEPPER_SIZE: f32 = 20.0;
pub const NUMBER_STEPPER_GAP: f32 = 2.0;
/// Dragging a `NumberInput` changes it by its step divided by this, per pixel.
pub const NUMBER_DRAG_DIVISOR: f64 = 10.0;

/// `Combobox`: most height of the option list before it scrolls, and width unless given \[px\].
pub const COMBOBOX_LIST_HEIGHT: f32 = 220.0;
pub const COMBOBOX_WIDTH: f32 = 200.0;



// ==================== LAYOUT ====================
/// Space above and below section headings and group headings \[px\].
pub const LAYOUT_SECTION_SPACE_ABOVE: f32 = 12.0;
pub const LAYOUT_SECTION_SPACE_BELOW: f32 = 4.0;
pub const LAYOUT_GROUP_SPACE_ABOVE: f32 = 8.0;
pub const LAYOUT_GROUP_SPACE_BELOW: f32 = 2.0;

/// `Card` header: icon size relative to the theme's icon size, gap between the icon and the title, and space under the separator \[px\].
pub const CARD_ICON_SCALE: f32 = 1.4;
pub const CARD_ICON_GAP: f32 = 4.0;
pub const CARD_HEADER_SPACE: f32 = 4.0;

/// `SplitView` defaults: width of the left column and gap between the columns \[px\].
pub const SPLIT_LEFT_WIDTH: f32 = 330.0;
pub const SPLIT_GAP: f32 = 14.0;

/// `GridLayout` defaults: most columns, narrowest column \[px\] and gap between cells \[px\].
pub const GRID_COLUMNS: usize = 3;
pub const GRID_MIN_COLUMN_WIDTH: f32 = 220.0;
pub const GRID_GAP: f32 = 12.0;

/// `Form`: smallest width of the label and value columns, and space between columns and rows \[px\].
pub const FORM_LABEL_WIDTH: f32 = 130.0;
pub const FORM_SPACING: [f32; 2] = [12.0, 6.0];



// ==================== NAVIGATION ====================
/// `Tabs`: thickness of the underline, horizontal space around each label and vertical space added to the text height \[px\].
pub const TAB_UNDERLINE: f32 = 2.0;
pub const TAB_PADDING: f32 = 10.0;
pub const TAB_VERTICAL_PADDING: f32 = 12.0;

/// `Segmented`: space between a segment's edges and its label, gap between segments and margin inside the pill \[px\]. Its height comes from its `Size`.
pub const SEGMENTED_PADDING: f32 = 12.0;
pub const SEGMENTED_GAP: f32 = 2.0;
pub const SEGMENTED_MARGIN: i8 = 2;

/// `Accordion`: header height, space on each side of the title, and margin of the body \[px\].
pub const ACCORDION_HEADER_HEIGHT: f32 = 30.0;
pub const ACCORDION_TITLE_MARGIN: f32 = 10.0;
pub const ACCORDION_BODY_MARGIN: Margin = Margin {
  left: 12,
  right: 0,
  top: 6,
  bottom: 8,
};
/// Title buttons of an `Accordion`: icon size, space between buttons, and between the last one and the edge of the header \[px\].
pub const ACCORDION_BUTTON_ICON: f32 = 14.0;
pub const ACCORDION_BUTTON_GAP: f32 = 2.0;
pub const ACCORDION_BUTTON_MARGIN: f32 = 4.0;

/// `MenuItem`: space between the icon column and the text, and between the text and the shortcut \[px\].
pub const MENU_ITEM_GAP: f32 = 8.0;
pub const MENU_ITEM_SHORTCUT_GAP: f32 = 24.0;

/// `Logo`: side of the square, extra corner radius over the theme's small radius, and text size of the placeholder \[px\].
pub const LOGO_SIZE: f32 = 28.0;
pub const LOGO_RADIUS_EXTRA: u8 = 2;
pub const LOGO_TEXT_SIZE: f32 = 15.0;

/// `Sidebar`: width expanded and collapsed (icons only), space between its edges and the items, above the first item and below the last one, between items, and after the toggle's divider \[px\].
pub const SIDEBAR_WIDTH: f32 = 200.0;
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 52.0;
pub const SIDEBAR_MARGIN: i8 = 6;
pub const SIDEBAR_MARGIN_VERTICAL: i8 = 8;
pub const SIDEBAR_ITEM_GAP: f32 = 2.0;
pub const SIDEBAR_TOGGLE_GAP: f32 = 8.0;

/// `SidebarItem`: available width below which the label is hidden, and item height \[px\]; icon size relative to the theme's icon size.
pub const SIDEBAR_ITEM_ICON_ONLY_WIDTH: f32 = 80.0;
pub const SIDEBAR_ITEM_HEIGHT: f32 = 34.0;
pub const SIDEBAR_ITEM_ICON_SCALE: f32 = 1.2;
/// Width of the icon column: the inside of a collapsed sidebar, so the icon does not move when it opens \[px\].
pub const SIDEBAR_ITEM_ICON_COLUMN: f32 = SIDEBAR_COLLAPSED_WIDTH - (2.0 * SIDEBAR_MARGIN as f32);



// ==================== FEEDBACK ====================
/// `Alert`: width of the coloured edge, inner margin, and gap after the icon \[px\].
pub const ALERT_EDGE: f32 = 3.0;
pub const ALERT_MARGIN: Margin = Margin {
  left: 12,
  right: 10,
  top: 8,
  bottom: 8,
};
pub const ALERT_ICON_GAP: f32 = 2.0;

/// `Marker`: text size, room for the dot, space around the text, distance of the dot's centre from the left edge and its radius \[px\].
pub const MARKER_TEXT_SIZE: f32 = 11.5;
pub const MARKER_DOT_SPACE: f32 = 12.0;
pub const MARKER_PADDING: Vec2 = Vec2::new(8.0, 3.0);
pub const MARKER_DOT_X: f32 = 11.0;
pub const MARKER_DOT_RADIUS: f32 = 3.5;
/// Opacity of a marker's fill and outline in its tone's colour (0 to 1).
pub const MARKER_FILL_ALPHA: f32 = 0.15;
pub const MARKER_STROKE_ALPHA: f32 = 0.6;

/// `Progress`: default bar height \[px\], opacity of the track (0 to 1), width of the indeterminate block as a fraction of the bar, and time it takes to sweep across \[s\].
pub const PROGRESS_HEIGHT: f32 = 8.0;
pub const PROGRESS_TRACK_ALPHA: f32 = 0.5;
pub const PROGRESS_BLOCK_FRACTION: f32 = 1.0 / 3.0;
pub const PROGRESS_SWEEP_PERIOD: f64 = 1.0;

/// Default diameter of a `Spinner` \[px\].
pub const SPINNER_SIZE: f32 = 16.0;



// ==================== DATA ====================
/// `DataTable`: space between columns and between rows \[px\].
pub const DATA_TABLE_SPACING: [f32; 2] = [24.0, 4.0];

/// `Attachment`: icon size relative to the theme's icon size, size of the name and the × \[px\], space around the contents, gap after the icon, room for the remove button, distance of the × from the inner right edge and its clickable size \[px\].
pub const ATTACHMENT_ICON_SCALE: f32 = 1.3;
pub const ATTACHMENT_TEXT_SIZE: f32 = 13.0;
pub const ATTACHMENT_PADDING: Vec2 = Vec2::new(8.0, 5.0);
pub const ATTACHMENT_ICON_GAP: f32 = 8.0;
pub const ATTACHMENT_REMOVE_WIDTH: f32 = 22.0;
pub const ATTACHMENT_REMOVE_OFFSET: f32 = 8.0;
pub const ATTACHMENT_REMOVE_SIZE: f32 = 18.0;

/// Units of file sizes, each [`BYTES_PER_BINARY_UNIT`] times the one before.
pub const FILE_SIZE_UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];



// ==================== BARS ====================
/// Default heights of the `TopBar` and the `StatusBar` \[px\].
pub const TOP_BAR_HEIGHT: f32 = 36.0;
pub const STATUS_BAR_HEIGHT: f32 = 32.0;
/// Space between the ends of a top or status bar and its content \[px\].
pub const BAR_MARGIN: i8 = 8;

/// `Toolbar`: space around a separator, margin inside the frame and gap between tools \[px\].
pub const TOOLBAR_SEPARATOR_SPACING: f32 = 8.0;
pub const TOOLBAR_MARGIN: Margin = Margin {
  left: 4,
  right: 4,
  top: 3,
  bottom: 3,
};
pub const TOOLBAR_ITEM_GAP: f32 = 2.0;



// ==================== DOCK ====================
/// Height of the tab bar on top of each panel \[px\].
pub const DOCK_TAB_BAR_HEIGHT: f32 = 32.0;
/// Gap between panels, which is also the handle that resizes them \[px\].
pub const DOCK_GAP: f32 = 10.0;
/// Opacity of the accent over the area a dragged panel will take (0 to 1).
pub const DOCK_DROP_HIGHLIGHT: f32 = 0.35;
/// `DockGroup`: space between the pop-out button and the edges of the tab bar \[px\].
pub const DOCK_POP_OUT_INSET: f32 = 4.0;
/// `DockGroup`: smallest inner size of a panel's own window \[px\].
pub const DOCK_WINDOW_MIN_SIZE: Vec2 = Vec2::new(240.0, 160.0);
/// `DockGroup` texts: the right-click menu of a tab (heading, note when there is nowhere to go, start of the reset item), the pop-out button's tooltip, the start of a window's name in the menu, and what an empty dock says.
pub const DOCK_MENU_MOVE_TO: &str = "Move to";
pub const DOCK_MENU_NO_TARGET: &str = "No other dock";
pub const DOCK_MENU_RESET: &str = "Reset to";
pub const DOCK_POP_OUT_TOOLTIP: &str = "Pop out to its own window";
pub const DOCK_WINDOW_PREFIX: &str = "Window:";
/// Shown instead of a dock whose key was not added to the group; `{key}` is replaced by the key.
pub const DOCK_MISSING_NOTE: &str = "No dock \"{key}\" in this group: add it with `.dock(...)`";
pub const DOCK_EMPTY_NOTE: &str = "Empty: right-click the tab of a panel to move it here";



// ==================== OVERLAY ====================
/// Size of the corner buttons of charts and 3D views, the gap between them and their distance from the view's corners \[px\].
pub const OVERLAY_CORNER_BUTTON: Vec2 = Vec2::new(28.0, 24.0);
pub const OVERLAY_CORNER_GAP: f32 = 2.0;
pub const OVERLAY_CORNER_MARGIN: f32 = 6.0;

/// Inner padding of the hover and help boxes, and distance of the hover box from the pointer \[px\].
pub const OVERLAY_BOX_PADDING: f32 = 8.0;
pub const OVERLAY_HOVER_OFFSET: f32 = 14.0;
/// Shift of the second copy of a bold title (egui's font has no bold weight) \[px\].
pub const OVERLAY_BOLD_OFFSET: f32 = 0.5;

/// Size of a view on the PDF page per screen point: 0.75 pt, so it prints at the size it has on a 96 DPI screen.
pub const OVERLAY_PDF_POINTS_PER_POINT: f32 = 0.75;
/// How long the "saved" note stays after a PDF export \[s\].
pub const OVERLAY_EXPORT_NOTE_DURATION: f64 = 3.0;
/// Line the help box adds for the PDF button.
pub const OVERLAY_HELP_EXPORT: (&str, &str) = ("PDF", "save the view as it is now");

/// Values in labels: digits after the first significant one, and most decimals.
pub const VALUE_DIGITS_AFTER_FIRST: f64 = 3.0;
pub const VALUE_MAX_DECIMALS: f64 = 6.0;



// ==================== VECTOR PDF ====================
/// Distance of the control points of a cubic curve that draws a quarter circle, per unit of radius: 4/3 · (√2 − 1), which puts the middle of the curve on the circle (own calculation; the largest error elsewhere is below 0.03 % of the radius).
pub const PDF_CIRCLE_CONTROL: f32 = 0.552_284_8;
/// Units per em of PDF glyph space, in which font widths and bounding boxes are given.
/// See `ISO32000` in `docs/references.md`.
pub const PDF_GLYPH_UNITS: f32 = 1000.0;
/// Vertical stem width written in font descriptors: a required entry that viewers only use for fonts that are not embedded, so any typical value works (assumption).
pub const PDF_FONT_STEM_V: f32 = 80.0;



// ==================== CHARTS ====================
/// Line series are reduced when they have more than this many points per pixel column in view.
pub const CHART_DECIMATION_FACTOR: usize = 4;

/// Width of lines and of the mean line, and radius of scatter points \[px\].
pub const CHART_LINE_WIDTH: f32 = 2.0;
pub const CHART_MEAN_WIDTH: f32 = 1.5;
pub const CHART_POINT_RADIUS: f32 = 3.0;
/// Width of the cursor line \[px\].
pub const CHART_CURSOR_WIDTH: f32 = 1.5;

/// Opacity of the ±1σ band and of bar fills (0 to 1, the bars' as egui_plot draws them).
pub const CHART_STD_BAND_ALPHA: f32 = 0.14;
pub const CHART_BAR_FILL_ALPHA: f32 = 0.2;
/// Opacity of the fill of marked spans (0 to 1), light enough for the data over it to stay readable.
pub const CHART_SPAN_ALPHA: f32 = 0.12;

/// Dashes of the mean line \[px\] (egui_plot's `dashed_dense`: 5 px dashes, gaps 0.618 of that).
pub const CHART_DASH_LENGTH: f32 = 5.0;
pub const CHART_DASH_GAP: f32 = 3.1;

/// Legend: distance from the plot's top-right corner, inner padding, width of the symbols, height of the bar and band symbols and gap to the text \[px\]; opacity of its background and of the symbols of hidden entries (0 to 1).
pub const CHART_LEGEND_MARGIN: f32 = 6.0;
pub const CHART_LEGEND_PADDING: Vec2 = Vec2::new(8.0, 4.0);
pub const CHART_LEGEND_SYMBOL: f32 = 18.0;
pub const CHART_LEGEND_SYMBOL_HEIGHT: f32 = 10.0;
pub const CHART_LEGEND_GAP: f32 = 6.0;
pub const CHART_LEGEND_ALPHA: f32 = 0.85;
pub const CHART_HIDDEN_ALPHA: f32 = 0.3;

/// Labels of the statistics buttons: the usual symbols of the mean and the standard deviation.
pub const CHART_MEAN_SYMBOL: &str = "μ";
pub const CHART_STD_SYMBOL: &str = "σ";

/// Controls listed by the help button: for charts that can move, for the legend, and for the statistics buttons when shown (the PDF line is added with the button).
pub const CHART_HELP_MOVING: [(&str, &str); 9] = [
  ("Left drag", "move the view"),
  ("Scroll", "move up and down"),
  ("Shift + scroll", "move sideways"),
  ("Ctrl + scroll", "zoom"),
  ("Ctrl + Shift + scroll", "zoom the x axis only"),
  ("Ctrl + Alt + scroll", "zoom the y axis only"),
  ("Left drag on an axis", "zoom that axis"),
  ("Right drag", "zoom into a box"),
  ("Double click", "fit the data again"),
];
pub const CHART_HELP_LEGEND: [(&str, &str); 2] = [("Click a legend entry", "hide or show it"), ("Alt + click an entry", "show only it (again: all)")];
pub const CHART_HELP_STATISTICS: (&str, &str) = ("μ / σ", "show the mean / the ±1 std band");

/// Series with fewer points than this are drawn by egui_plot instead of the GPU.
pub const CHART_GPU_MIN_POINTS: usize = 2_000;
/// Largest scale \[px per half of the data range\] at which the GPU's 32-bit positions are still exact to about a quarter of a pixel.
pub const CHART_GPU_MAX_SCALE: f64 = 4e6;
/// How much bigger GPU dots and lines are while highlighted, as egui_plot does it.
pub const CHART_GPU_HIGHLIGHT_DOT: f32 = std::f32::consts::SQRT_2;
pub const CHART_GPU_HIGHLIGHT_LINE: f32 = 2.0;



// ==================== SAMPLES ====================
/// Points per block at each level: the first level is short enough to scan its points one by one, and each next one has 8 blocks of the level before.
pub const SAMPLES_BLOCK_SIZES: [usize; 6] = [32, 256, 2_048, 16_384, 131_072, 1_048_576];
/// Values compared at once when scanning points for their extremes.
pub const SAMPLES_SCAN_LANES: usize = 4;
/// Limits (\[lowest x, y\], \[highest x, y\]) that every finite value extends.
pub const SAMPLES_NO_LIMITS: [[f64; 2]; 2] = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];



// ==================== PERF ====================
/// Weight of the newest frame in the smoothed frame statistics (0 to 1).
pub const PERF_SMOOTHING: f64 = 0.1;
/// Environment variable that turns on the frame statistics log.
pub const PERF_LOG_VARIABLE: &str = "AIRFRAME_FRAME_LOG";
/// Time between two lines of the frame statistics log \[s\].
pub const PERF_LOG_INTERVAL: f64 = 1.0;



// ==================== WINDOW ====================
/// Initial and smallest window size unless given \[px\]. The smallest one lets Windows 11 snap the window into a third or a quarter of the screen.
pub const WINDOW_SIZE_DEFAULT: [f32; 2] = [1100.0, 720.0];
pub const WINDOW_MIN_SIZE_DEFAULT: [f32; 2] = [500.0, 400.0];

/// Height of the title tab or bar, space on each side of the text in the title tab, and gap between the title and its menu \[px\].
pub const WINDOW_TITLE_HEIGHT: f32 = 40.0;
pub const WINDOW_TITLE_TAB_PADDING: f32 = 22.0;
pub const WINDOW_TITLE_MENU_GAP: f32 = 6.0;
/// Space the content leaves free at the top for the title and the window controls: the title plus this gap \[px\].
pub const WINDOW_TOP_GAP: f32 = 10.0;
pub const WINDOW_TOP_INSET: f32 = WINDOW_TITLE_HEIGHT + WINDOW_TOP_GAP;

/// Shadow under the floating tabs.
pub const WINDOW_TAB_SHADOW: Shadow = Shadow {
  offset: [0, 2],
  blur: 8,
  spread: 0,
  color: Color32::from_black_alpha(45),
};

/// Size of the corner button tab in the top-left corner \[px\].
pub const WINDOW_CORNER_TAB_SIZE: Vec2 = Vec2::new(40.0, 30.0);

/// Height of the window controls tab and space between its edge and the first / last button \[px\].
pub const WINDOW_CONTROLS_HEIGHT: f32 = 30.0;
pub const WINDOW_CONTROLS_PADDING: f32 = 10.0;

/// Window buttons: radius and darker ring as WhiteSur draws them, distance between their centres (8 px gaps, a little wider than WhiteSur's 4 px), and extra size of the area that reacts to the mouse \[px\].
pub const WINDOW_BUTTON_RADIUS: f32 = 7.0;
pub const WINDOW_BUTTON_RING: f32 = 0.5;
pub const WINDOW_BUTTON_SPACING: f32 = 22.0;
pub const WINDOW_BUTTON_HIT_MARGIN: f32 = 4.0;

/// Width of the band along the window edges that resizes the window \[px\].
pub const WINDOW_RESIZE_MARGIN: f32 = 6.0;

/// How long the title menu stays open \[s\], and the fade-out at its end \[s\].
pub const WINDOW_TITLE_MENU_DURATION: f64 = 5.0;
pub const WINDOW_TITLE_MENU_FADE: f64 = 0.4;

/// Space around the page in `Decorations::show_around`; at the top it includes the title and the window controls \[px\].
pub const WINDOW_PAGE_MARGIN: Margin = Margin {
  left: 16,
  right: 16,
  top: WINDOW_TOP_INSET as i8,
  bottom: 12,
};

/// Depth buffer precision requested for the window \[bits\]; the GPU scene renderer needs one.
pub const WINDOW_DEPTH_BUFFER_BITS: u8 = 24;

/// Duration of the minimise / maximise animation \[s\]. 0 turns the animation off.
pub const WINDOW_ANIMATION_DURATION: f64 = 0.18;
/// Size the window shrinks to before it is minimised, as a fraction of its size.
pub const WINDOW_MINIMIZE_SCALE: f32 = 0.3;

/// Identifier of the Windows 11 snap layout subclass on the window (any number unique to the app).
#[cfg(windows)]
pub const WINDOW_SNAP_SUBCLASS_ID: usize = 0x4843_4200;



// ==================== CAMERA ====================
/// Points closer to the camera than this fraction of the scene's half-size are not drawn.
pub const CAMERA_NEAREST_GAP: f64 = 1e-3;
/// Largest elevation, just short of straight up or down \[rad\].
pub const CAMERA_PITCH_LIMIT: f64 = 1.5;
/// Allowed zoom range.
pub const CAMERA_ZOOM_RANGE: (f64, f64) = (0.2, 20.0);
/// Camera distance of a new camera \[scene extents\].
pub const CAMERA_DISTANCE: f64 = 6.0;
/// Yaw and pitch of the default camera \[rad\].
pub const CAMERA_YAW_DEFAULT: f64 = 2.2;
pub const CAMERA_PITCH_DEFAULT: f64 = 0.45;



// ==================== COLORMAP ====================
/// Colour stops at 0, 0.25, 0.5, 0.75 and 1: piecewise-linear approximations of the matplotlib maps of the same name.
pub const COLORMAP_VIRIDIS: [[u8; 3]; 5] = [[68, 1, 84], [59, 82, 139], [33, 145, 140], [94, 201, 98], [253, 231, 37]];
pub const COLORMAP_PLASMA: [[u8; 3]; 5] = [[13, 8, 135], [126, 3, 168], [204, 71, 120], [248, 149, 64], [240, 249, 33]];
pub const COLORMAP_INFERNO: [[u8; 3]; 5] = [[0, 0, 4], [87, 16, 110], [188, 55, 84], [249, 142, 9], [252, 255, 164]];
pub const COLORMAP_COOLWARM: [[u8; 3]; 5] = [[59, 76, 192], [141, 176, 254], [221, 221, 221], [244, 154, 123], [180, 4, 38]];
pub const COLORMAP_GRAYSCALE: [[u8; 3]; 5] = [[0, 0, 0], [64, 64, 64], [128, 128, 128], [191, 191, 191], [255, 255, 255]];

/// `ColorBar`: pieces the gradient is drawn with, and decimals of the range unless given.
pub const COLORBAR_STEPS: usize = 48;
pub const COLORBAR_DECIMALS: usize = 1;
/// `ColorBar`: thickness of the bar, length of a vertical one unless given, gap between the bar and its numbers on the side and below, room under a horizontal bar for its numbers, and overlap of the gradient pieces so no seams show \[px\].
pub const COLORBAR_THICKNESS: f32 = 12.0;
pub const COLORBAR_VERTICAL_LENGTH: f32 = 180.0;
pub const COLORBAR_TEXT_GAP: f32 = 4.0;
pub const COLORBAR_TEXT_GAP_BELOW: f32 = 2.0;
pub const COLORBAR_NUMBER_ROOM: f32 = 14.0;
pub const COLORBAR_PIECE_OVERLAP: f32 = 0.5;



// ==================== PLAYBACK ====================
/// Default identity of `PlaybackControls`, when the app gives no `id_salt`.
pub const PLAYBACK_ID: &str = "airframe_playback";
/// Longest frame step taken into account \[s\]: after a pause or a slow frame the time does not jump.
pub const PLAYBACK_MAX_STEP: f64 = 0.1;
/// Speeds offered by the controls \[simulation seconds per real second\].
pub const PLAYBACK_SPEEDS: [f64; 6] = [0.1, 0.25, 0.5, 1.0, 2.0, 4.0];
/// Width of the speed picker \[px\].
pub const PLAYBACK_SPEED_WIDTH: f32 = 56.0;



// ==================== SCENE ====================
/// Elements (triangles, arrows or points) per block of the search for what is under the pointer.
pub const SCENE_BLOCK_ELEMENTS: usize = 256;
/// Layer id of what is not in a layer.
pub const SCENE_DYNAMIC_LAYER: u64 = 0;

/// `Scene::axes`: label distance as a fraction of the axis length, and label size \[px\].
pub const SCENE_AXIS_LABEL_OFFSET: f64 = 1.08;
pub const SCENE_AXIS_LABEL_SIZE: f32 = 18.0;
/// Width of the grid and axis lines, and of vector field arrows \[px\].
pub const SCENE_GRID_WIDTH: f32 = 1.0;
pub const SCENE_AXIS_WIDTH: f32 = 1.0;
pub const SCENE_FIELD_ARROW_WIDTH: f32 = 1.5;
/// Round grid spacings of `Scene::auto_grid`, times a power of ten.
pub const SCENE_GRID_ROUND_STEPS: [f64; 4] = [1.0, 2.0, 5.0, 10.0];

/// Camera rotation per pixel of mouse drag \[rad/px\], and zoom change per pixel of scroll \[1/px\].
pub const SCENE_ROTATE_SPEED: f64 = 0.008;
pub const SCENE_ZOOM_SPEED: f64 = 0.0015;

/// Axis gizmo: length of the arms, distance of its centre from the corner, line width \[px\], and distance of the letters past the arm ends as a fraction of the arm.
pub const SCENE_GIZMO_LENGTH: f32 = 22.0;
pub const SCENE_GIZMO_OFFSET: f32 = 36.0;
pub const SCENE_GIZMO_WIDTH: f32 = 2.0;
pub const SCENE_GIZMO_LABEL_OFFSET: f32 = 0.25;

/// How far from a point or an arrow the pointer may be for the hover box to show it, radius and width of the ring that marks it, and margin of the search for triangles under the pointer, only for rounding \[px\].
pub const SCENE_PICK_DISTANCE: f32 = 6.0;
pub const SCENE_PICK_RING: f32 = 4.0;
pub const SCENE_PICK_RING_WIDTH: f32 = 1.5;
pub const SCENE_ROUNDING_MARGIN: f32 = 0.5;

/// Arrows shorter than this on screen are not drawn by the CPU renderer \[px\].
pub const SCENE_ARROW_MIN_LENGTH: f32 = 0.5;

/// Controls listed by the help button of a 3D view.
pub const SCENE_HELP: [(&str, &str); 5] = [
  ("Left drag", "turn the view"),
  ("Right or middle drag", "move the view"),
  ("Shift + left drag", "move the view"),
  ("Scroll", "zoom"),
  ("Double click", "reset the view"),
];



// ==================== GPU ====================
/// Frames a view waits for its first GPU callback before falling back to the CPU renderer (the callback never runs on a non-OpenGL backend).
pub const GPU_MAX_PENDING_FRAMES: u64 = 3;

/// How long the buffers of a view that is not drawn are kept. Checked while another view is drawn.
pub const GPU_IDLE_TIME: Duration = Duration::from_secs(10);

/// Depth range: closest visible point as a fraction of the camera distance, and how far behind the target depth is still told apart \[scene extents\].
pub const GPU_NEAR_FRACTION: f64 = 0.01;
pub const GPU_DEPTH_RANGE: f64 = 8.0;

/// Shapes of the sprite program (`u_shape`, also defined in the shaders), and the corners of each one.
pub const GPU_SHAPE_LINE: i32 = 0;
pub const GPU_SHAPE_DOT: i32 = 1;
pub const GPU_SHAPE_HEAD: i32 = 2;
pub const GPU_QUAD_CORNERS: i32 = 6;
pub const GPU_HEAD_CORNERS: i32 = 3;

/// Pixels covered less than this (0 to 1) by a line or dot are not drawn.
pub const GPU_COVERAGE_MIN: f32 = 0.02;
