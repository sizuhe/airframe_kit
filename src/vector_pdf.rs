//! Vector PDF of recorded egui shapes: what the PDF export of [`Chart2D`](crate::Chart2D) writes. Lines, paths, rectangles, circles and plain meshes become PDF paths, and text stays text in the app's own fonts, embedded as subsets (only the glyphs used), so the page stays sharp at any zoom and its text can be selected and searched.
//!
//! Left out: shapes drawn by the GPU (paint callbacks) and colour emoji. Images are not detected: a rectangle that carries one is written as its plain fill.



use std::collections::{BTreeMap, HashMap};
use std::io::Write;

use eframe::egui;
use egui::epaint::{ClippedShape, ColorMode, CubicBezierShape, Mesh, PathShape, PathStroke, QuadraticBezierShape, RectShape, TextShape};
use egui::epaint::text::ByteIndex;
use egui::{Color32, FontDefinitions, FontFamily, Pos2, Rect, Shape, Stroke, StrokeKind, TextureId, Vec2};
use pdf_writer::types::{CidFontType, FontFlags, LineCapStyle, LineJoinStyle, SystemInfo, UnicodeCmap};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Ref, Str};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider, Tag};

use crate::utils::constants::{PDF_CIRCLE_CONTROL, PDF_FONT_STEM_V, PDF_GLYPH_UNITS};





// ==================== FUNCTIONS ====================
/// One-page PDF of `shapes`, recorded in egui points: the page shows `area`, `points_per_point` pt per egui point (1 pt = 1/72 in). `fonts` are the app's font definitions, where the glyphs of the text come from.
pub(crate) fn pdf_from_shapes(shapes: &[ClippedShape], area: Rect, points_per_point: f32, fonts: &FontDefinitions) -> std::io::Result<Vec<u8>> {
  let mut page = PageWriter::new(fonts);
  // egui's coordinates: y grows downwards from the top-left corner of `area`. PDF's grow upwards from the bottom-left corner of the page.
  page
    .content
    .transform([points_per_point, 0.0, 0.0, -points_per_point, -area.min.x * points_per_point, area.max.y * points_per_point]);
  page.content.set_line_cap(LineCapStyle::ButtCap);
  page.content.set_line_join(LineJoinStyle::RoundJoin);

  // Consecutive shapes share a clip rectangle, so it is set again only when it changes.
  let mut clip: Option<Rect> = None;
  for clipped in shapes {
    let clip_rect = clipped.clip_rect.intersect(area);
    if !clip_rect.is_positive() {
      continue;
    }
    if clip != Some(clip_rect) {
      if clip.is_some() {
        page.content.restore_state();
      }
      page.content.save_state();
      page.content.rect(clip_rect.min.x, clip_rect.min.y, clip_rect.width(), clip_rect.height());
      page.content.clip_nonzero();
      page.content.end_path();
      clip = Some(clip_rect);
    }
    page.write_shape(&clipped.shape);
  }
  if clip.is_some() {
    page.content.restore_state();
  }

  page.finish(area.size() * points_per_point)
}


/// Compressed copy of `data` (FlateDecode).
fn compress(data: &[u8]) -> std::io::Result<Vec<u8>> {
  let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
  encoder.write_all(data)?;
  encoder.finish()
}


/// Colour without its alpha, as PDF wants it (0 to 1 per channel), and its opacity (0 to 255).
fn split_color(color: Color32) -> ([f32; 3], u8) {
  let [red, green, blue, alpha] = color.to_srgba_unmultiplied();
  ([red as f32 / 255.0, green as f32 / 255.0, blue as f32 / 255.0], alpha)
}


/// Solid colour of a path stroke; a gradient (UV) stroke takes its colour at the centre of `bounds`.
fn stroke_color(stroke: &PathStroke, bounds: Rect) -> Color32 {
  match &stroke.color {
    ColorMode::Solid(color) => *color,
    ColorMode::UV(color_at) => color_at(bounds, bounds.center()),
  }
}


/// `rect` moved so that a stroke of `width` drawn on its edge ends up inside, centred on or outside it, as egui draws it.
fn stroke_rect(rect: Rect, width: f32, kind: StrokeKind) -> Rect {
  match kind {
    StrokeKind::Inside => rect.shrink(width / 2.0),
    StrokeKind::Middle => rect,
    StrokeKind::Outside => rect.expand(width / 2.0),
  }
}


/// Subset tag of the `index`-th embedded font: six capital letters, as the PDF standard asks for fonts embedded as subsets.
fn subset_tag(index: usize) -> String {
  let mut tag = String::with_capacity(6);
  let mut rest = index;
  for _ in 0..6 {
    tag.push(char::from(b'A' + (rest % 26) as u8));
    rest /= 26;
  }
  tag
}



// ==================== STRUCTS ====================
/// One font face embedded in the PDF: the glyphs used, renumbered from 0 for the subset, with the character and the advance width of each.
struct EmbeddedFont {
  /// Key of the face in the app's [`FontDefinitions`].
  name: String,
  resource: String,
  remapper: subsetter::GlyphRemapper,
  /// Character and advance width \[1/1000 em\] of each new glyph id.
  glyphs: BTreeMap<u16, (char, f32)>,
}


/// Writes the content stream of the page and collects what it uses: fonts and opacities.
struct PageWriter<'a> {
  content: Content,
  fonts: &'a FontDefinitions,
  embedded: Vec<EmbeddedFont>,
  /// Index in `embedded` of each face already used.
  embedded_index: HashMap<String, usize>,
  /// Face (key in `fonts`) and glyph id of each character already looked up, per family.
  glyph_cache: HashMap<(FontFamily, char), Option<(String, u16)>>,
  /// Opacity (0 to 255) of fills (`false`) and strokes (`true`) used, with the name of their graphics state.
  opacities: BTreeMap<(bool, u8), String>,
}


impl<'a> PageWriter<'a> {
  fn new(fonts: &'a FontDefinitions) -> Self {
    PageWriter {
      content: Content::new(),
      fonts,
      embedded: Vec::new(),
      embedded_index: HashMap::new(),
      glyph_cache: HashMap::new(),
      opacities: BTreeMap::new(),
    }
  }


  // ---------- COLOURS ----------
  /// Sets the fill colour and its opacity. Returns `false` for a fully transparent colour: nothing to fill.
  fn set_fill(&mut self, color: Color32) -> bool {
    let ([red, green, blue], alpha) = split_color(color);
    if alpha == 0 {
      return false;
    }
    self.content.set_fill_rgb(red, green, blue);
    self.set_opacity(false, alpha);
    true
  }


  /// Sets the stroke colour, width and opacity. Returns `false` when there is nothing to stroke.
  fn set_stroke(&mut self, color: Color32, width: f32) -> bool {
    let ([red, green, blue], alpha) = split_color(color);
    if (alpha == 0) || (width <= 0.0) {
      return false;
    }
    self.content.set_stroke_rgb(red, green, blue);
    self.content.set_line_width(width);
    self.set_opacity(true, alpha);
    true
  }


  fn set_opacity(&mut self, stroke: bool, alpha: u8) {
    let count = self.opacities.len();
    let name = self.opacities.entry((stroke, alpha)).or_insert_with(|| format!("G{count}")).clone();
    self.content.set_parameters(Name(name.as_bytes()));
  }


  // ---------- SHAPES ----------
  fn write_shape(&mut self, shape: &Shape) {
    match shape {
      Shape::Vec(shapes) => {
        for shape in shapes {
          self.write_shape(shape);
        }
      }
      Shape::Circle(circle) => {
        self.write_ellipse(circle.center, Vec2::splat(circle.radius), circle.fill, circle.stroke);
      }
      Shape::Ellipse(ellipse) => {
        self.write_ellipse(ellipse.center, ellipse.radius, ellipse.fill, ellipse.stroke);
      }
      Shape::LineSegment { points, stroke } => {
        if self.set_stroke(stroke.color, stroke.width) {
          self.content.move_to(points[0].x, points[0].y);
          self.content.line_to(points[1].x, points[1].y);
          self.content.stroke();
        }
      }
      Shape::Path(path) => self.write_path(path),
      Shape::Rect(rect) => self.write_rect(rect),
      Shape::Text(text) => self.write_text(text),
      Shape::Mesh(mesh) => self.write_mesh(mesh),
      Shape::QuadraticBezier(curve) => self.write_quadratic(curve),
      Shape::CubicBezier(curve) => self.write_cubic(curve),
      // Nothing to draw, or nothing a PDF can hold: bands are not used by the charts, callbacks draw on the GPU, and a page cannot be cleared back to transparent.
      Shape::Noop | Shape::Band(_) | Shape::Callback(_) | Shape::Clear(_) => {}
    }
  }


  fn write_path(&mut self, path: &PathShape) {
    let Some((first, rest)) = path.points.split_first() else {
      return;
    };
    let add_outline = |content: &mut Content| {
      content.move_to(first.x, first.y);
      for point in rest {
        content.line_to(point.x, point.y);
      }
      if path.closed {
        content.close_path();
      }
    };
    // egui fills only closed paths.
    if path.closed && self.set_fill(path.fill) {
      add_outline(&mut self.content);
      self.content.fill_nonzero();
    }
    let bounds = Rect::from_points(&path.points);
    if self.set_stroke(stroke_color(&path.stroke, bounds), path.stroke.width) {
      add_outline(&mut self.content);
      self.content.stroke();
    }
  }


  fn write_rect(&mut self, shape: &RectShape) {
    let radius = shape.corner_radius;
    if self.set_fill(shape.fill) {
      self.add_rounded_rect(shape.rect, [radius.nw, radius.ne, radius.se, radius.sw].map(f32::from));
      self.content.fill_nonzero();
    }
    if self.set_stroke(shape.stroke.color, shape.stroke.width) {
      // The stroke's corners follow the moved edge, so their radius changes by the same amount.
      let rect = stroke_rect(shape.rect, shape.stroke.width, shape.stroke_kind);
      let change = (rect.width() - shape.rect.width()) / 2.0;
      self.add_rounded_rect(rect, [radius.nw, radius.ne, radius.se, radius.sw].map(|corner| (f32::from(corner) + change).max(0.0)));
      self.content.stroke();
    }
  }


  /// Adds the outline of `rect` with its corners rounded by `radii` ([top left, top right, bottom right, bottom left]), each at most half the shorter side.
  fn add_rounded_rect(&mut self, rect: Rect, radii: [f32; 4]) {
    let limit = rect.width().min(rect.height()) / 2.0;
    let [nw, ne, se, sw] = radii.map(|radius| radius.clamp(0.0, limit));
    let control = |radius: f32| radius * (1.0 - PDF_CIRCLE_CONTROL);
    let content = &mut self.content;
    // Clockwise on screen from the end of the top-left corner; each corner is a quarter circle.
    content.move_to(rect.left() + nw, rect.top());
    content.line_to(rect.right() - ne, rect.top());
    content.cubic_to(
      rect.right() - control(ne),
      rect.top(),
      rect.right(),
      rect.top() + control(ne),
      rect.right(),
      rect.top() + ne,
    );
    content.line_to(rect.right(), rect.bottom() - se);
    content.cubic_to(
      rect.right(),
      rect.bottom() - control(se),
      rect.right() - control(se),
      rect.bottom(),
      rect.right() - se,
      rect.bottom(),
    );
    content.line_to(rect.left() + sw, rect.bottom());
    content.cubic_to(
      rect.left() + control(sw),
      rect.bottom(),
      rect.left(),
      rect.bottom() - control(sw),
      rect.left(),
      rect.bottom() - sw,
    );
    content.line_to(rect.left(), rect.top() + nw);
    content.cubic_to(rect.left(), rect.top() + control(nw), rect.left() + control(nw), rect.top(), rect.left() + nw, rect.top());
    content.close_path();
  }


  fn write_ellipse(&mut self, center: Pos2, radius: Vec2, fill: Color32, stroke: Stroke) {
    if self.set_fill(fill) {
      self.add_ellipse(center, radius);
      self.content.fill_nonzero();
    }
    // egui centres the stroke on the outline.
    if self.set_stroke(stroke.color, stroke.width) {
      self.add_ellipse(center, radius);
      self.content.stroke();
    }
  }


  /// Adds an ellipse as four cubic curves, one per quarter.
  fn add_ellipse(&mut self, center: Pos2, radius: Vec2) {
    let [x, y] = [center.x, center.y];
    let [rx, ry] = [radius.x, radius.y];
    let [kx, ky] = [rx * PDF_CIRCLE_CONTROL, ry * PDF_CIRCLE_CONTROL];
    let content = &mut self.content;
    content.move_to(x + rx, y);
    content.cubic_to(x + rx, y + ky, x + kx, y + ry, x, y + ry);
    content.cubic_to(x - kx, y + ry, x - rx, y + ky, x - rx, y);
    content.cubic_to(x - rx, y - ky, x - kx, y - ry, x, y - ry);
    content.cubic_to(x + kx, y - ry, x + rx, y - ky, x + rx, y);
    content.close_path();
  }


  fn write_quadratic(&mut self, curve: &QuadraticBezierShape) {
    // The same curve as a cubic one: each control point 2/3 of the way from an end to the quadratic control point.
    let [start, control, end] = curve.points;
    let first = start + ((control - start) * (2.0 / 3.0));
    let second = end + ((control - end) * (2.0 / 3.0));
    let cubic = CubicBezierShape {
      points: [start, first, second, end],
      closed: curve.closed,
      fill: curve.fill,
      stroke: curve.stroke.clone(),
    };
    self.write_cubic(&cubic);
  }


  fn write_cubic(&mut self, curve: &CubicBezierShape) {
    let [start, first, second, end] = curve.points;
    let add_curve = |content: &mut Content| {
      content.move_to(start.x, start.y);
      content.cubic_to(first.x, first.y, second.x, second.y, end.x, end.y);
      if curve.closed {
        content.close_path();
      }
    };
    if curve.closed && self.set_fill(curve.fill) {
      add_curve(&mut self.content);
      self.content.fill_nonzero();
    }
    if self.set_stroke(stroke_color(&curve.stroke, Rect::from_points(&curve.points)), curve.stroke.width) {
      add_curve(&mut self.content);
      self.content.stroke();
    }
  }


  /// Plain (untextured) meshes, such as the fill under a line: one filled triangle per triangle, in the mean colour of its corners. Meshes with a texture (images) are left out.
  fn write_mesh(&mut self, mesh: &Mesh) {
    if mesh.texture_id != TextureId::default() {
      return;
    }
    for triangle in mesh.indices.chunks_exact(3) {
      let corners: Vec<_> = triangle.iter().filter_map(|&index| mesh.vertices.get(index as usize)).collect();
      if corners.len() != 3 {
        continue;
      }
      let mean = |channel: fn(&Color32) -> u8| ((corners.iter().map(|vertex| u32::from(channel(&vertex.color))).sum::<u32>() + 1) / 3) as u8;
      let color = Color32::from_rgba_premultiplied(mean(Color32::r), mean(Color32::g), mean(Color32::b), mean(Color32::a));
      if self.set_fill(color) {
        self.content.move_to(corners[0].pos.x, corners[0].pos.y);
        self.content.line_to(corners[1].pos.x, corners[1].pos.y);
        self.content.line_to(corners[2].pos.x, corners[2].pos.y);
        self.content.close_path();
        self.content.fill_nonzero();
      }
    }
  }


  // ---------- TEXT ----------
  /// Text as PDF text: each glyph placed where egui placed it, in the face egui took it from (the first of its family that has the character).
  fn write_text(&mut self, text: &TextShape) {
    let galley = &text.galley;
    let job = &galley.job;
    let rotation = egui::emath::Rot2::from_angle(text.angle);
    // Glyphs come one per character of the text, without the line breaks: walking the text along gives each glyph's section (font and colour).
    let mut characters = job.text.char_indices().filter(|(_, character)| *character != '\n');
    let mut section = 0;

    self.content.begin_text();
    for placed in &galley.rows {
      for glyph in &placed.row.glyphs {
        if let Some((byte, character)) = characters.next()
          && character == glyph.chr
          && let Some(index) = job.sections.iter().position(|section| section.byte_range.contains(&ByteIndex(byte)))
        {
          section = index;
        }
        if glyph.chr.is_whitespace() {
          continue;
        }
        let Some(format) = job.sections.get(section).map(|section| &section.format) else {
          continue;
        };
        let Some((face, glyph_id)) = self.find_glyph(&format.font_id.family, glyph.chr) else {
          continue;
        };
        let Some(font) = self.fonts.font_data.get(&face) else {
          continue;
        };
        let (scale, y_offset_factor, y_offset) = (font.tweak.scale, font.tweak.y_offset_factor, font.tweak.y_offset);

        // Resolved as egui's tessellator does: the override first, then the section's colour unless it is the placeholder.
        let color = match text.override_text_color {
          Some(color) => color,
          None if format.color == Color32::PLACEHOLDER => text.fallback_color,
          None => format.color,
        };
        if !self.set_fill(color.gamma_multiply(text.opacity_factor)) {
          continue;
        }

        let size = format.font_id.size * scale;
        // Baseline point, with the face's own vertical shift, turned with the text around its position.
        let offset = placed.pos.to_vec2() + glyph.pos.to_vec2() + Vec2::new(0.0, (y_offset_factor * size) + y_offset);
        let origin = text.pos + (rotation * offset);
        let (sin, cos) = text.angle.sin_cos();
        let (resource, new_id) = self.embed_glyph(&face, glyph_id, glyph.chr);
        self.content.set_font(Name(resource.as_bytes()), 1.0);
        // Font space has y upwards and the page's user space has it downwards, so the text matrix flips it back.
        self.content.set_text_matrix([size * cos, size * sin, size * sin, -(size * cos), origin.x, origin.y]);
        self.content.show(Str(&new_id.to_be_bytes()));
      }
    }
    self.content.end_text();
  }


  /// Face and glyph id that egui draws `character` of `family` with: the first face of the family that has it (the proportional family when `family` is unknown).
  fn find_glyph(&mut self, family: &FontFamily, character: char) -> Option<(String, u16)> {
    let fonts = self.fonts;
    self
      .glyph_cache
      .entry((family.clone(), character))
      .or_insert_with(|| {
        let names = fonts.families.get(family).or_else(|| fonts.families.get(&FontFamily::Proportional))?;
        names.iter().find_map(|name| {
          let data = fonts.font_data.get(name)?;
          let font = FontRef::from_index(data.bytes(), data.index).ok()?;
          let glyph = font.charmap().map(character)?;
          let glyph = u16::try_from(glyph.to_u32()).ok().filter(|glyph| *glyph != 0)?;
          Some((name.clone(), glyph))
        })
      })
      .clone()
  }


  /// Adds a glyph to the subset of its face. Returns the face's resource name and the glyph's id in the subset.
  fn embed_glyph(&mut self, face: &str, glyph_id: u16, character: char) -> (String, u16) {
    let index = match self.embedded_index.get(face) {
      Some(&index) => index,
      None => {
        let index = self.embedded.len();
        self.embedded.push(EmbeddedFont {
          name: face.to_owned(),
          resource: format!("F{index}"),
          remapper: subsetter::GlyphRemapper::new(),
          glyphs: BTreeMap::new(),
        });
        self.embedded_index.insert(face.to_owned(), index);
        index
      }
    };
    let embedded = &mut self.embedded[index];
    let new_id = embedded.remapper.remap(glyph_id);
    if !embedded.glyphs.contains_key(&new_id) {
      let width = self.fonts.font_data.get(face).and_then(|data| {
        let font = FontRef::from_index(data.bytes(), data.index).ok()?;
        let units_per_em = f32::from(font.metrics(Size::unscaled(), LocationRef::default()).units_per_em);
        let advance = font
          .glyph_metrics(Size::unscaled(), LocationRef::default())
          .advance_width(skrifa::GlyphId::new(u32::from(glyph_id)))?;
        Some((advance * PDF_GLYPH_UNITS) / units_per_em)
      });
      embedded.glyphs.insert(new_id, (character, width.unwrap_or(0.0)));
    }
    (embedded.resource.clone(), new_id)
  }


  // ---------- DOCUMENT ----------
  /// The whole file: catalog, page, content, opacities and fonts. `page_size` \[pt\].
  fn finish(self, page_size: Vec2) -> std::io::Result<Vec<u8>> {
    let mut next_id = 1;
    let mut new_ref = || {
      let id = Ref::new(next_id);
      next_id += 1;
      id
    };
    let catalog_id = new_ref();
    let pages_id = new_ref();
    let page_id = new_ref();
    let content_id = new_ref();
    let opacity_ids: Vec<Ref> = self.opacities.iter().map(|_| new_ref()).collect();
    // Per font: Type 0 font, CID font, descriptor, font file and the map back to characters (so text can be copied and searched).
    let font_ids: Vec<[Ref; 5]> = self.embedded.iter().map(|_| [new_ref(), new_ref(), new_ref(), new_ref(), new_ref()]).collect();

    let mut pdf = Pdf::new();
    pdf.catalog(catalog_id).pages(pages_id);
    pdf.pages(pages_id).kids([page_id]).count(1);
    let mut page = pdf.page(page_id);
    page.parent(pages_id);
    page.media_box(pdf_writer::Rect::new(0.0, 0.0, page_size.x, page_size.y));
    page.contents(content_id);
    let mut resources = page.resources();
    let mut states = resources.ext_g_states();
    for ((_, name), id) in self.opacities.iter().zip(&opacity_ids) {
      states.pair(Name(name.as_bytes()), *id);
    }
    states.finish();
    let mut fonts = resources.fonts();
    for (embedded, ids) in self.embedded.iter().zip(&font_ids) {
      fonts.pair(Name(embedded.resource.as_bytes()), ids[0]);
    }
    fonts.finish();
    resources.finish();
    page.finish();

    let content = compress(&self.content.finish())?;
    pdf.stream(content_id, &content).filter(Filter::FlateDecode);

    for (((stroke, alpha), _), id) in self.opacities.iter().zip(&opacity_ids) {
      let opacity = f32::from(*alpha) / 255.0;
      let mut state = pdf.ext_graphics(*id);
      if *stroke {
        state.stroking_alpha(opacity);
      } else {
        state.non_stroking_alpha(opacity);
      }
    }

    for (index, (embedded, ids)) in self.embedded.iter().zip(&font_ids).enumerate() {
      write_font(&mut pdf, self.fonts, embedded, index, *ids)?;
    }
    Ok(pdf.finish())
  }
}


/// Writes one embedded face as a Type 0 font with Identity-H encoding, so each glyph is shown by its 2-byte id in the subset. `ids`: Type 0 font, CID font, descriptor, font file, character map.
fn write_font(pdf: &mut Pdf, fonts: &FontDefinitions, embedded: &EmbeddedFont, index: usize, ids: [Ref; 5]) -> std::io::Result<()> {
  let [type0_id, cid_id, descriptor_id, file_id, cmap_id] = ids;
  let data = fonts
    .font_data
    .get(&embedded.name)
    .ok_or_else(|| std::io::Error::other(format!("font {} not found", embedded.name)))?;
  let font = FontRef::from_index(data.bytes(), data.index).map_err(|error| std::io::Error::other(format!("font {}: {error}", embedded.name)))?;
  let subset =
    subsetter::subset(data.bytes(), data.index, &embedded.remapper).map_err(|error| std::io::Error::other(format!("font {} could not be embedded: {error}", embedded.name)))?;
  // TrueType outlines go in FontFile2; CFF outlines (most .otf fonts) in FontFile3 as OpenType.
  let cff = font.table_data(Tag::new(b"CFF ")).is_some();

  let metrics = font.metrics(Size::unscaled(), LocationRef::default());
  let scale = PDF_GLYPH_UNITS / f32::from(metrics.units_per_em);
  let bounds = metrics.bounds.map_or(pdf_writer::Rect::new(0.0, 0.0, PDF_GLYPH_UNITS, PDF_GLYPH_UNITS), |bounds| {
    pdf_writer::Rect::new(bounds.x_min * scale, bounds.y_min * scale, bounds.x_max * scale, bounds.y_max * scale)
  });
  // PostScript names allow letters, digits and a few signs only.
  let clean_name: String = embedded.name.chars().filter(|character| character.is_ascii_alphanumeric() || (*character == '-')).collect();
  let base_font = format!("{}+{}", subset_tag(index), clean_name);
  let system_info = SystemInfo {
    registry: Str(b"Adobe"),
    ordering: Str(b"Identity"),
    supplement: 0,
  };

  pdf
    .type0_font(type0_id)
    .base_font(Name(base_font.as_bytes()))
    .encoding_predefined(Name(b"Identity-H"))
    .descendant_font(cid_id)
    .to_unicode(cmap_id);

  let mut cid = pdf.cid_font(cid_id);
  let subtype = if cff {
    CidFontType::Type0
  } else {
    CidFontType::Type2
  };
  cid.subtype(subtype);
  cid.base_font(Name(base_font.as_bytes()));
  cid.system_info(system_info);
  cid.font_descriptor(descriptor_id);
  cid.default_width(0.0);
  if !cff {
    cid.cid_to_gid_map_predefined(Name(b"Identity"));
  }
  let mut widths = cid.widths();
  for (glyph, (_, width)) in &embedded.glyphs {
    widths.consecutive(*glyph, [*width]);
  }
  widths.finish();
  cid.finish();

  let mut descriptor = pdf.font_descriptor(descriptor_id);
  descriptor.name(Name(base_font.as_bytes()));
  descriptor.flags(FontFlags::SYMBOLIC);
  descriptor.bbox(bounds);
  descriptor.italic_angle(metrics.italic_angle);
  descriptor.ascent(metrics.ascent * scale);
  descriptor.descent(metrics.descent * scale);
  descriptor.cap_height(metrics.cap_height.unwrap_or(metrics.ascent) * scale);
  descriptor.stem_v(PDF_FONT_STEM_V);
  if cff {
    descriptor.font_file3(file_id);
  } else {
    descriptor.font_file2(file_id);
  }
  descriptor.finish();

  let compressed = compress(&subset)?;
  let mut file = pdf.stream(file_id, &compressed);
  file.filter(Filter::FlateDecode);
  if cff {
    file.pair(Name(b"Subtype"), Name(b"OpenType"));
  } else {
    file.pair(Name(b"Length1"), subset.len() as i32);
  }
  file.finish();

  let mut cmap = UnicodeCmap::<u16>::new(
    Name(b"Custom"),
    SystemInfo {
      registry: Str(b"Adobe"),
      ordering: Str(b"UCS"),
      supplement: 0,
    },
  );
  for (glyph, (character, _)) in &embedded.glyphs {
    cmap.pair(*glyph, *character);
  }
  let cmap = cmap.finish();
  pdf.cmap(cmap_id, &cmap);
  Ok(())
}
