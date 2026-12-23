//! Colour maths for themes: perceptual mixing (Oklab), lightness changes that keep the hue, and WCAG contrast ratios.
//!
//! A [`Theme`](crate::Theme) is made from four colours per mode ([`ThemeColors`](crate::ThemeColors)); every other colour of its [`Palette`](crate::Palette) is derived from them with these functions, so derived colours are shades of the main ones rather than new colours. Apps can use them too, e.g. to check their own colours with [`contrast_ratio`].



use eframe::egui::Color32;





// ==================== CONSTANTS ====================
/// Contrast ratio WCAG 2 asks for normal text (level AA).
pub const CONTRAST_TEXT: f32 = 4.5;
/// Contrast ratio WCAG 2 asks for large text, icons, outlines and other graphical objects (level AA).
pub const CONTRAST_GRAPHICS: f32 = 3.0;

/// Steps of the bisections in [`with_contrast`] and the gamut mapping.
const SEARCH_STEPS: u8 = 24;
/// Tolerance on linear RGB channels when checking that a colour fits in sRGB.
const GAMUT_TOLERANCE: f32 = 1e-4;



// ==================== FUNCTIONS ====================
/// sRGB channel (0 to 255) to linear light (0 to 1).
fn to_linear(channel: u8) -> f32 {
  let value = channel as f32 / 255.0;
  if value <= 0.04045 {
    value / 12.92
  } else {
    ((value + 0.055) / 1.055).powf(2.4)
  }
}


/// Linear light (0 to 1) to sRGB channel (0 to 255).
fn to_srgb(value: f32) -> u8 {
  let value = value.clamp(0.0, 1.0);
  let encoded = if value <= 0.003_130_8 {
    12.92 * value
  } else {
    (1.055 * value.powf(1.0 / 2.4)) - 0.055
  };
  (encoded * 255.0).round() as u8
}


/// Oklab \[L, a, b\] to linear RGB.
fn oklab_to_linear(lab: [f32; 3]) -> [f32; 3] {
  let [lightness, a, b] = lab;
  let l = (lightness + (0.396_337_78 * a) + (0.215_803_76 * b)).powf(3.0);
  let m = (lightness - (0.105_561_346 * a) - (0.063_854_17 * b)).powf(3.0);
  let s = (lightness - (0.089_484_18 * a) - (1.291_485_5 * b)).powf(3.0);

  [
    (4.076_741_7 * l) - (3.307_711_6 * m) + (0.230_969_94 * s),
    (-1.268_438 * l) + (2.609_757_4 * m) - (0.341_319_38 * s),
    (-0.004_196_086_3 * l) - (0.703_418_6 * m) + (1.707_614_7 * s),
  ]
}


/// Whether linear RGB channels fit in sRGB.
fn in_gamut(linear: [f32; 3]) -> bool {
  linear.iter().all(|channel| (-GAMUT_TOLERANCE..=(1.0 + GAMUT_TOLERANCE)).contains(channel))
}


/// Relative luminance of `color` as WCAG defines it: 0 for black, 1 for white.
pub fn relative_luminance(color: Color32) -> f32 {
  (0.2126 * to_linear(color.r())) + (0.7152 * to_linear(color.g())) + (0.0722 * to_linear(color.b()))
}


/// WCAG contrast ratio between two colours, from 1 (same luminance) to 21 (black on white). Text needs [`CONTRAST_TEXT`], icons and outlines [`CONTRAST_GRAPHICS`].
pub fn contrast_ratio(first: Color32, second: Color32) -> f32 {
  let (first, second) = (relative_luminance(first), relative_luminance(second));
  (first.max(second) + 0.05) / (first.min(second) + 0.05)
}


/// Colour in Oklab: \[lightness 0 to 1, a (green–red), b (blue–yellow)\].
pub fn to_oklab(color: Color32) -> [f32; 3] {
  let [r, g, b] = [color.r(), color.g(), color.b()].map(to_linear);
  let l = ((0.412_221_46 * r) + (0.536_332_55 * g) + (0.051_445_995 * b)).cbrt();
  let m = ((0.211_903_5 * r) + (0.680_699_5 * g) + (0.107_396_96 * b)).cbrt();
  let s = ((0.088_302_46 * r) + (0.281_718_85 * g) + (0.629_978_7 * b)).cbrt();

  [
    (0.210_454_26 * l) + (0.793_617_8 * m) - (0.004_072_047 * s),
    (1.977_998_5 * l) - (2.428_592_2 * m) + (0.450_593_7 * s),
    (0.025_904_037 * l) + (0.782_771_77 * m) - (0.808_675_77 * s),
  ]
}


/// Oklab colour to sRGB. Colours outside sRGB keep their lightness and hue and lose chroma until they fit.
pub fn from_oklab(lab: [f32; 3]) -> Color32 {
  let [lightness, a, b] = lab;
  let mut linear = oklab_to_linear(lab);

  if !in_gamut(linear) {
    // Bisection on the chroma scale: the largest one that still fits.
    let (mut fits, mut outside) = (0.0, 1.0);
    for _ in 0..SEARCH_STEPS {
      let scale = (fits + outside) / 2.0;
      if in_gamut(oklab_to_linear([lightness, a * scale, b * scale])) {
        fits = scale;
      } else {
        outside = scale;
      }
    }
    linear = oklab_to_linear([lightness, a * fits, b * fits]);
  }

  Color32::from_rgb(to_srgb(linear[0]), to_srgb(linear[1]), to_srgb(linear[2]))
}


/// Colour in Oklch: \[lightness 0 to 1, chroma (0 is grey, about 0.37 at most), hue \[°\]\].
pub fn to_oklch(color: Color32) -> [f32; 3] {
  let [lightness, a, b] = to_oklab(color);
  [lightness, (a.powf(2.0) + b.powf(2.0)).sqrt(), b.atan2(a).to_degrees().rem_euclid(360.0)]
}


/// Colour from Oklch: `lightness` 0 to 1, `chroma` 0 (grey) upwards, `hue` \[°\]. Out-of-gamut colours lose chroma until they fit.
pub fn oklch(lightness: f32, chroma: f32, hue: f32) -> Color32 {
  let hue = hue.to_radians();
  from_oklab([lightness.clamp(0.0, 1.0), chroma * hue.cos(), chroma * hue.sin()])
}


/// Perceptual mix of two colours: `amount` 0 gives `from`, 1 gives `to`. Alpha is not mixed (the result is opaque).
pub fn mix(from: Color32, to: Color32, amount: f32) -> Color32 {
  let (from, to) = (to_oklab(from), to_oklab(to));
  let amount = amount.clamp(0.0, 1.0);
  from_oklab([0, 1, 2].map(|i| from[i] + ((to[i] - from[i]) * amount)))
}


/// Same hue and chroma as `color`, with Oklab `lightness` (0 black, 1 white).
pub fn with_lightness(color: Color32, lightness: f32) -> Color32 {
  let [_, chroma, hue] = to_oklch(color);
  oklch(lightness, chroma, hue)
}


/// `color` made lighter or darker (same hue and chroma) just enough to reach a contrast ratio of `target` against `against`. It moves away from `against`: lighter on dark backgrounds, darker on light ones. Unchanged when it already has enough contrast; white or black when the target cannot be reached.
pub fn with_contrast(color: Color32, against: Color32, target: f32) -> Color32 {
  let lighter = contrast_ratio(against, Color32::WHITE) > contrast_ratio(against, Color32::BLACK);
  with_contrast_towards(color, against, target, lighter)
}


/// Like [`with_contrast`], in a chosen direction: lighter (`lighter` true) or darker. Gives white or black when the target cannot be reached that way.
pub fn with_contrast_towards(color: Color32, against: Color32, target: f32, lighter: bool) -> Color32 {
  if contrast_ratio(color, against) >= target {
    return color;
  }

  let [start, chroma, hue] = to_oklch(color);
  let end = if lighter {
    1.0
  } else {
    0.0
  };

  // Bisection between the original lightness (not enough) and the end (enough, or the best possible).
  let (mut low, mut high) = (start, end);
  for _ in 0..SEARCH_STEPS {
    let middle = (low + high) / 2.0;
    if contrast_ratio(oklch(middle, chroma, hue), against) >= target {
      high = middle;
    } else {
      low = middle;
    }
  }
  oklch(high, chroma, hue)
}
