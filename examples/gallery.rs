//! Airframe gallery: every component of the kit, in light and dark mode. Run with `cargo run --example gallery`.
//!
//! Each page is also an example of how to use the components: copy from here.



use std::f64::consts::TAU;

use eframe::egui;
use egui::{Margin, RectAlign, RichText, Stroke};

use airframe_kit::layout::right_aligned;
use airframe_kit::scene::Vec3;
use airframe_kit::buttons::Size;
use airframe_kit::*;





// ==================== CONSTANTS ====================
const APP_NAME: &str = "Airframe gallery";

/// Airframe logo (dark variation, 256 × 256 px), rendered from `assets/logo/airframe-dark.svg`: window icon and sidebar logo.
const LOGO_PNG: &[u8] = include_bytes!("../assets/logo/airframe-dark-256.png");

/// Initial and smallest window size \[px\].
const WINDOW_SIZE: [f32; 2] = [1280.0, 840.0];
const WINDOW_SIZE_MIN: [f32; 2] = [500.0, 400.0];

/// Duration of the demo simulation loop \[s\].
const SIMULATION_DURATION: f64 = 8.0;



// ==================== FUNCTIONS ====================
fn main() -> eframe::Result {
  let mut options = native_options(APP_NAME, WINDOW_SIZE, WINDOW_SIZE_MIN);
  // The Airframe logo as the window and taskbar icon (Wayland takes it from the app's .desktop file instead).
  if let Ok(icon) = eframe::icon_data::from_png_bytes(LOGO_PNG) {
    options.viewport = options.viewport.with_icon(icon);
  }

  eframe::run_native(APP_NAME, options, Box::new(|creation| {
    // Light / dark follows the system until changed in the settings menu.
    Theme::default().install(&creation.egui_ctx);
    Ok(Box::new(Gallery::new(&creation.egui_ctx)))
  }))
}


/// The Airframe logo as a texture for the sidebar, mipmapped so the 256 px image stays smooth at 28 px. `None` if the PNG cannot be read (the sidebar then shows the placeholder).
fn logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
  let icon = eframe::icon_data::from_png_bytes(LOGO_PNG).ok()?;
  let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
  let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
  Some(ctx.load_texture("airframe_logo", image, options))
}


/// Field of a magnetic dipole along `axis` at the origin, at `point` (arbitrary units, 1/r³).
fn dipole_field(point: Vec3, axis: Vec3) -> Vec3 {
  let r = (point[0].powf(2.0) + point[1].powf(2.0) + point[2].powf(2.0)).sqrt().max(0.15);
  let unit = [point[0] / r, point[1] / r, point[2] / r];
  let projection = (axis[0] * unit[0]) + (axis[1] * unit[1]) + (axis[2] * unit[2]);

  [0, 1, 2].map(|i| ((3.0 * projection * unit[i]) - axis[i]) / r.powf(3.0))
}



// ==================== STRUCTS ====================
/// Pages of the gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
  Buttons,
  Inputs,
  Feedback,
  Navigation,
  Layout,
  Dock,
  Charts,
  Simulation,
  Window,
}


impl Page {
  /// Pages reached from the status bar (only there).
  const STATUS_BAR: [Page; 2] = [Page::Simulation, Page::Charts];
  /// Pages reached from the sidebar (only there).
  const SIDEBAR: [Page; 7] = [Page::Buttons, Page::Inputs, Page::Feedback, Page::Navigation, Page::Layout, Page::Dock, Page::Window];


  fn name(self) -> &'static str {
    match self {
      Page::Buttons => "Buttons",
      Page::Inputs => "Inputs",
      Page::Feedback => "Feedback",
      Page::Navigation => "Navigation",
      Page::Layout => "Layout & data",
      Page::Dock => "Dock layout",
      Page::Charts => "2D charts",
      Page::Simulation => "3D & simulation",
      Page::Window => "Window & bars",
    }
  }


  fn icon(self) -> &'static str {
    match self {
      Page::Buttons => icons::CURSOR_CLICK,
      Page::Inputs => icons::TEXTBOX,
      Page::Feedback => icons::BELL,
      Page::Navigation => icons::COMPASS,
      Page::Layout => icons::LAYOUT,
      Page::Dock => icons::SQUARES_FOUR,
      Page::Charts => icons::CHART_LINE,
      Page::Simulation => icons::CUBE,
      Page::Window => icons::APP_WINDOW,
    }
  }
}


/// Example choices for selects, tabs and segmented controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
  Square,
  Circle,
  Hexagon,
}


/// Colour themes to pick from in the settings menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeChoice {
  Warm,
  Classic,
}


impl ThemeChoice {
  fn theme(self) -> Theme {
    match self {
      ThemeChoice::Warm => Theme::warm(),
      ThemeChoice::Classic => Theme::classic(),
    }
  }
}


/// What a native file dialog was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileAction {
  Open,
  Save,
  Export,
  Folder,
  Import,
}


/// Panels of the dock page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DockPanel {
  Parameters,
  Field,
  Results,
  Notes,
  Log,
}


impl DockPanel {
  fn title(self) -> &'static str {
    match self {
      DockPanel::Parameters => "Parameters",
      DockPanel::Field => "Field",
      DockPanel::Results => "Results",
      DockPanel::Notes => "Notes",
      DockPanel::Log => "Log",
    }
  }


  /// Starting layout: parameters on the left, the field plot top right, three tabs under it.
  fn layout() -> DockLayout<DockPanel> {
    let mut layout = DockLayout::new(vec![DockPanel::Parameters]);
    let [_, right] = layout.main_surface_mut().split_right(NodeIndex::root(), 0.32, vec![DockPanel::Field]);
    layout.main_surface_mut().split_below(right, 0.58, vec![DockPanel::Results, DockPanel::Notes, DockPanel::Log]);
    layout
  }
}


/// State of every demo widget.
struct Gallery {
  /// Sidebar logo; `None` shows the placeholder.
  logo: Option<egui::TextureHandle>,
  page: Page,
  theme: ThemeChoice,
  sidebar_collapsed: bool,
  free_grid: bool,
  window_state: WindowState,
  // Buttons
  bold: bool,
  live: bool,
  clicks: u32,
  // Inputs
  name: String,
  search: String,
  password: String,
  length: f64,
  voltage: f64,
  slider: f64,
  agree: bool,
  shape: Shape,
  material: usize,
  materials: Vec<String>,
  // Feedback
  alert_open: bool,
  progress: f64,
  // Navigation
  tab: Shape,
  segment: Shape,
  // Layout & data
  attachments: Vec<(String, u64)>,
  // 3D & simulation
  camera: OrbitCamera,
  playback: Playback,
  colormap: Colormap,
  show_surface: bool,
  show_field: bool,
  show_particles: bool,
  arrow_scale: f64,
  // Charts
  signal: Vec<[f64; 2]>,
  // Dock layout
  dock: DockLayout<DockPanel>,
  docking: bool,
  // Native file dialogs
  dialogs: FileDialogs<FileAction>,
  file_status: String,
}


impl Gallery {
  fn new(ctx: &egui::Context) -> Self {
    let mut playback = Playback::new(SIMULATION_DURATION);
    playback.playing = true;

    Gallery {
      logo: logo_texture(ctx),
      page: Page::Buttons,
      theme: ThemeChoice::Warm,
      sidebar_collapsed: false,
      free_grid: false,
      window_state: WindowState::new(egui::Vec2::from(WINDOW_SIZE_MIN)),
      bold: true,
      live: false,
      clicks: 0,
      name: String::new(),
      search: String::new(),
      password: String::new(),
      length: 1.2,
      voltage: 32.0,
      slider: 0.4,
      agree: true,
      shape: Shape::Square,
      material: 0,
      materials: ["Copper", "Aluminium", "Steel", "Titanium", "Brass", "Nickel", "Silver", "Gold"].map(String::from).to_vec(),
      alert_open: true,
      progress: 0.35,
      tab: Shape::Square,
      segment: Shape::Circle,
      attachments: vec![("cage_design.toml".into(), 412), ("field_map.csv".into(), 2_400_000), ("paper.pdf".into(), 490_400), ("render.png".into(), 81_000)],
      camera: OrbitCamera::new(2.3, 0.5),
      playback,
      colormap: Colormap::Viridis,
      show_surface: true,
      show_field: true,
      show_particles: true,
      arrow_scale: 0.12,
      // Long recording (100 000 samples) to show that big line series stay fast.
      signal: (0..100_000).map(|i| {
        let t = i as f64 * 1e-3;
        [t, (TAU * 0.2 * t).sin() + (0.3 * (TAU * 7.0 * t).sin()) + (0.05 * (i as f64 * 0.37).sin())]
      }).collect(),
      dock: DockPanel::layout(),
      docking: true,
      dialogs: FileDialogs::new(),
      file_status: "No file chosen yet.".into(),
    }
  }


  // ---------- PAGES ----------
  fn buttons(&mut self, ui: &mut egui::Ui) {
    GridLayout::new("buttons").columns(2).min_column_width(360.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Button").note("Primary, secondary, ghost and danger").show(ui, |ui| {
          ui.horizontal_wrapped(|ui| {
            if ui.add(Button::primary("Calculate").icon(icons::CALCULATOR)).clicked() {
              self.clicks += 1;
            }
            ui.add(Button::secondary("Export").icon(icons::FILE_ARROW_DOWN));
            ui.add(Button::ghost("Cancel"));
            ui.add(Button::danger("Delete").icon(icons::TRASH));
          });
          ui.add_space(6.0);
          ui.horizontal_wrapped(|ui| {
            ui.add(Button::primary("Small").size(Size::Small));
            ui.add(Button::primary("Medium"));
            ui.add(Button::primary("Large").size(Size::Large));
            ui.add(Button::secondary("Disabled").enabled(false));
          });
          ui.add_space(6.0);
          ui.add(Button::primary("Full width").icon(icons::PLAY).full_width());
          ui.weak(format!("Calculate clicked {} times", self.clicks));
        });
      });

      grid.cell(|ui| {
        Card::new().title("Icon button & toggle").note("For bars and tool groups").show(ui, |ui| {
          ui.horizontal(|ui| {
            ui.add(IconButton::new(icons::RULER).selected(true).tooltip("Selected"));
            ui.add(IconButton::new(icons::LIGHTNING).tooltip("Lightning"));
            ui.add(IconButton::new(icons::CUBE).tooltip("Cube"));
            ui.add(IconButton::new(icons::GEAR_SIX).size(20.0).tooltip("Bigger icon"));
          });
          ui.add_space(6.0);
          ui.horizontal(|ui| {
            ui.add(Toggle::new(&mut self.bold, "Bold").icon(icons::TEXT_B));
            ui.add(Toggle::new(&mut self.live, "Live").icon(icons::BROADCAST));
          });
        });
      });

      grid.cell(|ui| {
        Card::new().title("Switch").show(ui, |ui| {
          ui.add(Switch::new(&mut self.live).label("Live update"));
          ui.add(Switch::new(&mut self.bold).label(RichText::new("Coloured label").color(palette(ui).series(3))));
        });
      });
    });
  }


  fn inputs(&mut self, ui: &mut egui::Ui) {
    GridLayout::new("inputs").columns(2).min_column_width(360.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Text input").show(ui, |ui| {
          ui.add(TextInput::new(&mut self.name).placeholder("Project name"));
          ui.add_space(4.0);
          ui.add(TextInput::new(&mut self.search).placeholder("Search…").icon(icons::MAGNIFYING_GLASS));
          ui.add_space(4.0);
          ui.add(TextInput::new(&mut self.password).placeholder("Password").icon(icons::LOCK).password());
        });
      });

      grid.cell(|ui| {
        Card::new().title("Number input & form").note("Stored in metres, shown in millimetres").show(ui, |ui| {
          Form::new("numbers").show(ui, |ui| {
            ui.label("Side");
            ui.add(NumberInput::new(&mut self.length).scale(1e3).unit("mm").range(100.0..=5000.0).step(10.0).decimals(0));
            ui.end_row();
            ui.label("Voltage");
            ui.add(NumberInput::new(&mut self.voltage).unit("V").range(0.0..=60.0).decimals(1));
            ui.end_row();
          });
          ui.weak(format!("Stored value: {:.4} m", self.length));
        });
      });

      grid.cell(|ui| {
        Card::new().title("Slider & checkbox").show(ui, |ui| {
          ui.add(Slider::new(&mut self.slider, 0.0..=1.0).label("Opacity").decimals(2));
          ui.add_space(6.0);
          ui.add(Checkbox::new(&mut self.agree, "Remember choice").description("Applies to every new project."));
        });
      });

      grid.cell(|ui| {
        Card::new().title("Select & combobox").note("Fixed options / searchable options").show(ui, |ui| {
          ui.horizontal(|ui| {
            ui.label("Shape");
            ui.add(Select::new("shape", &mut self.shape, &[(Shape::Square, "Square"), (Shape::Circle, "Circle"), (Shape::Hexagon, "Hexagon")]).width(120.0));
          });
          ui.horizontal(|ui| {
            ui.label("Material");
            ui.add(Combobox::new("material", &mut self.material, &self.materials).width(160.0));
          });
        });
      });
    });
  }


  fn feedback(&mut self, ui: &mut egui::Ui) {
    GridLayout::new("feedback").columns(2).min_column_width(360.0).masonry(true).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Alert").show(ui, |ui| {
          Alert::new(Tone::Info, "Results update when you press Calculate.").show(ui);
          ui.add_space(4.0);
          Alert::new(Tone::Success, "Design exported to cage_design.toml").title("Saved").show(ui);
          ui.add_space(4.0);
          if self.alert_open {
            if Alert::new(Tone::Warning, "The interior pair cannot reach 4.20 A above 27 °C.").title("Supply limit").dismissible().show(ui) {
              self.alert_open = false;
            }
          } else if ui.add(Button::ghost("Show the dismissed alert")).clicked() {
            self.alert_open = true;
          }
          ui.add_space(4.0);
          Alert::new(Tone::Error, "Import failed: unknown field `wire_awgg`.").show(ui);
        });
      });

      grid.cell(|ui| {
        Card::new().title("Marker").note("Status badges").show(ui, |ui| {
          ui.horizontal_wrapped(|ui| {
            ui.add(Marker::new("Calculated").tone(Tone::Success));
            ui.add(Marker::new("Out of date").tone(Tone::Warning));
            ui.add(Marker::new("Over limit").tone(Tone::Error));
            ui.add(Marker::new("Beta").tone(Tone::Info));
            ui.add(Marker::new("Draft"));
            ui.add(Marker::new("No dot").tone(Tone::Accent).without_dot());
          });
        });
      });

      grid.cell(|ui| {
        Card::new().title("Progress & spinner").show(ui, |ui| {
          ui.add(Slider::new(&mut self.progress, 0.0..=1.0).label("Set the progress").decimals(2));
          ui.add(Progress::new(self.progress as f32).label("Uniform region search"));
          ui.add_space(6.0);
          ui.add(Progress::new(self.progress as f32).tone(Tone::Success).height(4.0));
          ui.add_space(6.0);
          ui.add(Progress::indeterminate().label("Waiting for the power supply"));
          ui.add_space(6.0);
          ui.add(Spinner::new().label("Connecting…"));
        });
      });

      grid.cell(|ui| {
        Card::new().title("Rich tooltip").show(ui, |ui| {
          let response = ui.add(Button::secondary("Hover me").icon(icons::FLOPPY_DISK));
          RichTooltip::new("Save design").body("Writes the parameters to a .toml file.").shortcut("Ctrl+S").attach(response);
        });
      });
    });
  }


  fn navigation(&mut self, ui: &mut egui::Ui) {
    let shapes = [(Shape::Square, "Square"), (Shape::Circle, "Circle"), (Shape::Hexagon, "Hexagon")];

    GridLayout::new("navigation").columns(2).min_column_width(360.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Tabs & segmented").show(ui, |ui| {
          ui.add(Tabs::new(&mut self.tab, &shapes));
          ui.add_space(6.0);
          ui.label(format!("Tab: {:?}", self.tab));
          ui.add_space(10.0);
          ui.add(Segmented::new(&mut self.segment, &shapes));
          ui.label(format!("Segment: {:?}", self.segment));
        });
      });

      grid.cell(|ui| {
        Card::new().title("Accordion").show(ui, |ui| {
          Accordion::new("Wire").icon(icons::LINE_SEGMENT).default_open(true).show(ui, |ui| {
            ui.label("AWG 16, 1.291 mm, no insulation.");
          });
          ui.add_space(4.0);
          Accordion::new("Power supply").icon(icons::LIGHTNING).show(ui, |ui| {
            ui.label("32 V per pair.");
          });
          ui.add_space(4.0);
          Accordion::new("Profile").icon(icons::SQUARE).show(ui, |ui| {
            ui.label("45 mm aluminium, slot 10.2 × 11 mm.");
          });
        });
      });

      grid.cell(|ui| {
        Card::new().title("Dropdown menu").show(ui, |ui| {
          ui.horizontal(|ui| {
            // Each entry opens the operating system's own dialog; the result arrives in `handle_file_dialogs`.
            DropdownMenu::text("File").show(ui, |ui| {
              let request = FileRequest::new().filter("Designs", &["toml"]).filter("All files", &["*"]);
              if ui.add(MenuItem::new("Open…").icon(icons::FOLDER_OPEN).shortcut("Ctrl+O")).clicked() {
                self.dialogs.open_file(ui.ctx(), FileAction::Open, request.clone().title("Open a design"));
              }
              if ui.add(MenuItem::new("Save as…").icon(icons::FLOPPY_DISK).shortcut("Ctrl+S")).clicked() {
                self.dialogs.save_file(ui.ctx(), FileAction::Save, request.title("Save the design").file_name("cage_design.toml"));
              }
              if ui.add(MenuItem::new("Export CSV…").icon(icons::FILE_ARROW_DOWN)).clicked() {
                self.dialogs.save_file(ui.ctx(), FileAction::Export, FileRequest::new().title("Export the signal").filter("CSV", &["csv"]).file_name("signal.csv"));
              }
              if ui.add(MenuItem::new("Choose folder…").icon(icons::FOLDER)).clicked() {
                self.dialogs.pick_folder(ui.ctx(), FileAction::Folder, FileRequest::new().title("Choose a folder"));
              }
            });
            DropdownMenu::icon(icons::DOTS_THREE).tooltip("More").show(ui, |ui| {
              ui.add(MenuItem::new("Duplicate").icon(icons::COPY));
              ui.add(MenuItem::new("Delete").icon(icons::TRASH));
            });
          });
          ui.weak(&self.file_status);
        });
      });

      grid.cell(|ui| {
        Card::new().title("Sidebar").note("This gallery's left panel").show(ui, |ui| {
          ui.label("Sidebar + SidebarItem. Narrow sidebars show icons only, with the label as tooltip.");
          ui.add(Switch::new(&mut self.sidebar_collapsed).label("Collapse the sidebar"));
        });
      });
    });
  }


  fn layout(&mut self, ui: &mut egui::Ui) {
    GridLayout::new("layout").columns(2).min_column_width(360.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::input("Card::input").fill_height(false).scroll(false).show(ui, |ui| {
          ui.set_min_height(120.0);
          ui.label("Same look as the other cards: what the user types.");
        });
      });

      grid.cell(|ui| {
        Card::output("Card::output").stale(true).fill_height(false).show(ui, |ui| {
          ui.set_min_height(120.0);
          ui.label("Neutral: what is calculated. `.stale(true)` shows the warning.");
        });
      });

      grid.cell(|ui| {
        Card::new().title("Data table").show(ui, |ui| {
          DataTable::new("example_table")
            .header(["", "Interior (Z)", "Middle (X)", "Exterior (Y)"])
            .row("Resistance [Ω]", ["7.43", "7.96", "8.49"])
            .row("Max current [A]", ["4.309", "4.021", "3.769"])
            .row("Field per amp [µT/A]", ["73.260", "68.321", "64.006"])
            .show(ui);
        });
      });

      grid.cell(|ui| {
        Card::new().title("Attachment").show(ui, |ui| {
          if ui.add(Button::secondary("Import files…").icon(icons::UPLOAD_SIMPLE)).clicked() {
            self.dialogs.open_files(ui.ctx(), FileAction::Import, FileRequest::new().title("Import files"));
          }
          ui.add_space(4.0);
          let mut remove = None;
          ui.with_layout(egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true), |ui| {
            for (index, (name, size)) in self.attachments.iter().enumerate() {
              if Attachment::new(name).size(*size).removable().show(ui).removed {
                remove = Some(index);
              }
            }
          });
          if let Some(index) = remove {
            self.attachments.remove(index);
          }
        });
      });

      grid.cell(|ui| {
        Card::new().title("Grid layout").note("Responsive columns").show(ui, |ui| {
          // Rows line up by default; a free (masonry) grid starts each cell right under the one above it.
          ui.add(Switch::new(&mut self.free_grid).label("Free grid (masonry)"));
          ui.add_space(6.0);
          let notes = ["", "Two lines\nof text", "", "Three\nlines\nof text", "", "", "Two lines\nof text", ""];
          GridLayout::new("inner_grid").columns(4).min_column_width(60.0).gap(6.0).masonry(self.free_grid).show(ui, |grid| {
            for (index, note) in notes.into_iter().enumerate() {
              grid.cell(|ui| {
                // Grey like a secondary button: cells of a grid inside a card.
                egui::Frame::new().fill(palette(ui).control).corner_radius(Theme::get(ui.ctx()).radius_small).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
                  ui.set_min_width(ui.available_width());
                  ui.label(format!("Cell {}", index + 1));
                  if !note.is_empty() {
                    ui.weak(note);
                  }
                });
              });
            }
          });
        });
      });
    });
  }


  /// Results of the native file dialogs that closed this frame: really reads or writes the files, so the dialogs can be tried by hand.
  fn handle_file_dialogs(&mut self) {
    for (action, paths) in self.dialogs.poll() {
      let Some(path) = paths.first() else {
        self.file_status = "Dialog cancelled.".into();
        continue;
      };
      let shown = path.display();
      self.file_status = match action {
        FileAction::Open => match std::fs::metadata(path) {
          Ok(metadata) => format!("Opened {shown} ({} bytes).", metadata.len()),
          Err(error) => format!("Could not open {shown}: {error}"),
        },
        FileAction::Save => {
          let contents = format!("# Airframe gallery design\nside = {}\nvoltage = {}\n", self.length, self.voltage);
          match std::fs::write(path, contents) {
            Ok(()) => format!("Saved {shown}."),
            Err(error) => format!("Could not save {shown}: {error}"),
          }
        }
        FileAction::Export => {
          let rows: String = self.signal.iter().step_by(10).map(|[t, v]| format!("{t},{v}\n")).collect();
          match std::fs::write(path, format!("t,v\n{rows}")) {
            Ok(()) => format!("Exported {} rows to {shown}.", self.signal.len() / 10),
            Err(error) => format!("Could not export to {shown}: {error}"),
          }
        }
        FileAction::Folder => format!("Chose the folder {shown}."),
        FileAction::Import => {
          for path in &paths {
            let name = path.file_name().map_or_else(|| shown.to_string(), |name| name.to_string_lossy().into_owned());
            let size = std::fs::metadata(path).map_or(0, |metadata| metadata.len());
            self.attachments.push((name, size));
          }
          format!("Imported {} file(s).", paths.len())
        }
      };
    }
  }


  fn dock(&mut self, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
      ui.add(Switch::new(&mut self.docking).label("Docking"));
      if ui.add(Button::secondary("Reset layout").icon(icons::ARROW_COUNTER_CLOCKWISE)).clicked() {
        self.dock = DockPanel::layout();
      }
      ui.weak(if self.docking {
        "Drag a tab onto another panel, onto one of its edges, or out of the dock. Drag the gaps to resize."
      } else {
        "Layout locked: panels only resize."
      });
    });
    ui.add_space(8.0);

    // The closures borrow single fields, so they can run while the dock borrows `self.dock`.
    let (length, voltage, materials, material) = (&mut self.length, &mut self.voltage, &self.materials, &mut self.material);
    Dock::new("gallery_dock", &mut self.dock).docking(self.docking).show(ui, |panel| panel.title().to_owned(), |ui, panel| match panel {
      DockPanel::Parameters => {
        Form::new("dock_parameters").show(ui, |ui| {
          ui.label("Side");
          ui.add(NumberInput::new(length).scale(1e3).unit("mm").range(100.0..=5000.0).step(10.0).decimals(0));
          ui.end_row();
          ui.label("Voltage");
          ui.add(NumberInput::new(voltage).unit("V").range(0.0..=60.0).decimals(1));
          ui.end_row();
          ui.label("Material");
          ui.add(Combobox::new("dock_material", material, materials).width(140.0));
          ui.end_row();
        });
      }
      DockPanel::Field => {
        let field: Vec<[f64; 2]> = (-100..=100).map(|i| {
          let z = i as f64 * 5.0;
          [z, 300.0 / (1.0 + (z / 400.0).powf(4.0))]
        }).collect();
        Chart2D::new("dock_field").x_label("z [mm]").y_label("B [µT]").line("Model", field).show(ui);
      }
      DockPanel::Results => {
        DataTable::new("dock_results").header(["", "Interior (Z)", "Middle (X)", "Exterior (Y)"]).row("Resistance [Ω]", ["7.43", "7.96", "8.49"]).row("Max current [A]", ["4.309", "4.021", "3.769"]).show(ui);
      }
      DockPanel::Notes => {
        ui.label("Panels keep their state while they move: this text, the inputs and the chart zoom stay as they are.");
      }
      DockPanel::Log => {
        Alert::new(Tone::Success, "Design calculated").show(ui);
        Alert::new(Tone::Info, "Layout restored").show(ui);
      }
    });
  }


  fn charts(&mut self, ui: &mut egui::Ui) {
    let field: Vec<[f64; 2]> = (-100..=100).map(|i| {
      let z = i as f64 * 5.0;
      [z, 300.0 / (1.0 + (z / 400.0).powf(4.0))]
    }).collect();
    let samples: Vec<[f64; 2]> = (-10..=10).map(|i| {
      let z = i as f64 * 45.0;
      [z, (300.0 / (1.0 + (z / 400.0).powf(4.0))) + (7.0 * (i as f64 * 1.7).sin())]
    }).collect();

    GridLayout::new("charts").columns(2).min_column_width(380.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Line and scatter").show(ui, |ui| {
          Chart2D::new("line_chart").x_label("z [mm]").y_label("B [µT]").height(260.0).line("Model", field).scatter("Measured", samples).show(ui);
        });
      });

      grid.cell(|ui| {
        Card::new().title("Bars").show(ui, |ui| {
          let bars = vec![[0.0, 137.9], [1.0, 128.7], [2.0, 120.6]];
          Chart2D::new("bar_chart").x_label("Pair").y_label("Power [W]").height(260.0).bars("Max power", bars, 0.6).show(ui);
        });
      });
    });

    // Borrowed (no copy per frame) and drawn from the lowest and highest sample of each pixel column; zoom in to see every sample.
    Card::new().title("Live signal").note("100 000 samples").fill_height(false).show(ui, |ui| {
      Chart2D::new("signal_chart").x_label("t [s]").y_label("V").height(220.0).line("Signal", &self.signal).show(ui);
    });
  }


  fn simulation(&mut self, ui: &mut egui::Ui) {
    self.playback.advance(ui.ctx());
    let (mut left, mut right) = SplitView::new("simulation").split(ui);

    // One accordion per group: open by default, folded away when not needed.
    Card::input("Simulation").show(&mut left, |ui| {
      Accordion::new("Layers").icon(icons::STACK).default_open(true).show(ui, |ui| {
        ui.add(Switch::new(&mut self.show_surface).label("Wave surface"));
        ui.add(Switch::new(&mut self.show_field).label("Rotating dipole field"));
        ui.add(Switch::new(&mut self.show_particles).label("Orbiting particles"));
      });

      Accordion::new("Display").icon(icons::SLIDERS_HORIZONTAL).default_open(true).show(ui, |ui| {
        Form::new("simulation_form").show(ui, |ui| {
          ui.label("Colour map");
          let options: Vec<(Colormap, &str)> = Colormap::ALL.iter().map(|map| (*map, map.name())).collect();
          ui.add(Select::new("colormap", &mut self.colormap, &options).width(110.0));
          ui.end_row();
          ui.label("Arrow length");
          ui.add(NumberInput::new(&mut self.arrow_scale).range(0.02..=0.5).step(0.02).decimals(2));
          ui.end_row();
        });
      });

      Accordion::new("Legend").icon(icons::PALETTE).default_open(true).show(ui, |ui| {
        ui.add(ColorBar::new(self.colormap, 0.0, 1.0).label("Height / field strength [a.u.]"));
      });

      Accordion::new("Playback").icon(icons::PLAY).default_open(true).show(ui, |ui| {
        ui.add(PlaybackControls::new(&mut self.playback));
      });
    });

    let time = self.playback.time;
    let colormap = self.colormap;
    let (show_surface, show_field, show_particles, arrow_scale) = (self.show_surface, self.show_field, self.show_particles, self.arrow_scale);

    Card::output("Scene").note(format!("t = {time:.2} s")).show(&mut right, |ui| {
      Scene3D::new(&mut self.camera).extent(1.3).show(ui, |scene| {
        let colors = scene.palette;
        scene.auto_grid(-0.9, 1.2, 20.0, colors.scene_grid);
        scene.axes(1.0);

        if show_surface {
          // Radial wave travelling outwards.
          scene.surface(1.0, 36, (-0.75, -0.45), colormap, |x, y| {
            let r = (x.powf(2.0) + y.powf(2.0)).sqrt();
            -0.6 + (0.15 * ((6.0 * r) - (TAU * time / 2.0)).cos() * (-1.5 * r).exp())
          });
        }

        if show_field {
          // Dipole turning around Z once per loop.
          let angle = TAU * time / SIMULATION_DURATION;
          let axis = [angle.cos(), angle.sin(), 0.0];
          let mut field = Vec::new();
          for i in -3..=3 {
            for j in -3..=3 {
              for k in [-1, 0, 1] {
                let point = [i as f64 * 0.25, j as f64 * 0.25, (k as f64 * 0.25) + 0.2];
                let vector = dipole_field(point, axis);
                let length = (vector[0].powf(2.0) + vector[1].powf(2.0) + vector[2].powf(2.0)).sqrt();
                // Arrows show the direction; colour shows the (log-scaled) strength.
                let direction = [vector[0] / length, vector[1] / length, vector[2] / length];
                let strength = ((length.ln() + 1.0) / 6.0).clamp(0.0, 1.0);
                field.push((point, [direction[0] * strength.max(0.3), direction[1] * strength.max(0.3), direction[2] * strength.max(0.3)]));
              }
            }
          }
          scene.vector_field(&field, arrow_scale, colormap, (0.0, 1.0));
          scene.arrow([0.0, 0.0, 0.2], [axis[0] * 0.3, axis[1] * 0.3, 0.2], colors.error, 3.0);
        }

        if show_particles {
          for index in 0..12 {
            let phase = (index as f64 / 12.0) * TAU;
            let speed = 1.0 + ((index % 3) as f64 * 0.3);
            let angle = phase + (time * speed);
            let radius = 0.75 + (0.1 * (index % 2) as f64);
            let height = 0.2 + (0.25 * (angle * 2.0).sin());
            let position = [radius * angle.cos(), radius * angle.sin(), height];
            // Short trail behind each particle.
            let trail: Vec<Vec3> = (0..10).map(|step| {
              let past = angle - (step as f64 * 0.05 * speed);
              [radius * past.cos(), radius * past.sin(), 0.2 + (0.25 * (past * 2.0).sin())]
            }).collect();
            scene.polyline(&trail, false, Stroke::new(1.5, colors.series(index % 8).gamma_multiply(0.6)));
            scene.point(position, 4.0, colors.series(index % 8));
          }
        }

        scene.label([0.0, 0.0, 1.15], format!("{} primitives", scene.len()), colors.text_weak, 11.0);
      });
    });
  }


  fn window(&mut self, ui: &mut egui::Ui) {
    GridLayout::new("window").columns(2).min_column_width(360.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Decorations").note("Title tab, window controls, corner button").show(ui, |ui| {
          ui.label("This window's frame is `Decorations`: the title tab at the top centre (click it: `title_menu` shows a small info menu that closes after 5 s), the window controls (green minimise, yellow maximise with Windows 11 snap layouts, red close) and an optional corner button.");
          ui.label("`Decorations::new(...).bar(true)` draws a full-width title bar instead of floating tabs.");
        });
      });

      grid.cell(|ui| {
        Card::new().title("Toolbar").show(ui, |ui| {
          Toolbar::new().show(ui, |ui| {
            ui.add(IconButton::new(icons::CURSOR).selected(true).tooltip("Select"));
            ui.add(IconButton::new(icons::HAND).tooltip("Pan"));
            ui.add(IconButton::new(icons::MAGNIFYING_GLASS_PLUS).tooltip("Zoom"));
            Toolbar::separator(ui);
            ui.add(IconButton::new(icons::ARROW_COUNTER_CLOCKWISE).tooltip("Undo"));
            ui.add(IconButton::new(icons::ARROW_CLOCKWISE).tooltip("Redo"));
          });
        });
      });

      grid.cell(|ui| {
        Card::new().title("Status bar & top bar").show(ui, |ui| {
          ui.label("The bar at the bottom of this window is a `StatusBar`: `Sidebar::toggle` in line with the collapsed sidebar, page buttons, and menus on the right (`layout::right_aligned`).");
          ui.label("`TopBar` is the same along the top, for apps that want a menu bar under the title.");
        });
      });
    });
  }


  // ---------- FRAME ----------
  /// Bottom bar: sidebar toggle (in line with the collapsed sidebar), the status bar pages, and settings on the right.
  fn status_bar(&mut self, ui: &mut egui::Ui) {
    StatusBar::new("status").show(ui, |ui| {
      Sidebar::toggle(ui, &mut self.sidebar_collapsed);
      for page in Page::STATUS_BAR {
        if ui.add(IconButton::new(page.icon()).selected(self.page == page).tooltip(page.name())).clicked() {
          self.page = page;
        }
      }

      right_aligned(ui, |ui| {
        DropdownMenu::icon(icons::GEAR_SIX).tooltip("Settings").align(RectAlign::TOP_END).keep_open().show(ui, |ui| {
          ui.strong("Settings");
          ui.separator();
          Form::new("settings").show(ui, |ui| {
            ui.label("Mode");
            ui.add(ThemeSwitch::new());
            ui.end_row();
            ui.label("Colours");
            if ui.add(Segmented::new(&mut self.theme, &[(ThemeChoice::Warm, "Warm"), (ThemeChoice::Classic, "Classic")])).changed() {
              self.theme.theme().install(ui.ctx());
            }
            ui.end_row();
          });
        });
      });
    });
  }


  /// Title menu: version and licence, both read from `Cargo.toml`. It closes by itself after a few seconds.
  fn title_menu(ui: &mut egui::Ui) {
    ui.label(format!("Version: {}", airframe_kit::VERSION));
    ui.label(RichText::new(format!("Licensed under {}", airframe_kit::LICENSE)).italics().weak());
  }
}


impl eframe::App for Gallery {
  fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
    self.handle_file_dialogs();
    self.status_bar(ui);

    let logo = match &self.logo {
      Some(texture) => Logo::Image(egui::ImageSource::Texture(egui::load::SizedTexture::from_handle(texture))),
      None => Logo::placeholder("A"),
    };
    Sidebar::new("pages").logo(logo).collapsed(self.sidebar_collapsed).show(ui, |ui| {
      for page in Page::SIDEBAR {
        if ui.add(SidebarItem::new(page.icon(), page.name()).selected(self.page == page)).clicked() {
          self.page = page;
        }
      }
    });

    let margin = Margin { left: 16, right: 16, top: Decorations::TOP_INSET as i8, bottom: 12 };
    egui::CentralPanel::default()
      .frame(egui::Frame::new().fill(palette(ui).background).inner_margin(margin))
      .show(ui, |ui| {
        // Pages that fill the window instead of scrolling.
        match self.page {
          Page::Simulation => return self.simulation(ui),
          Page::Dock => return self.dock(ui),
          _ => {}
        }

        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
          match self.page {
            Page::Buttons => self.buttons(ui),
            Page::Inputs => self.inputs(ui),
            Page::Feedback => self.feedback(ui),
            Page::Navigation => self.navigation(ui),
            Page::Layout => self.layout(ui),
            Page::Charts => self.charts(ui),
            Page::Window => self.window(ui),
            Page::Simulation | Page::Dock => {}
          }
        });
      });

    // Clicking the title opens a small info menu that closes by itself.
    Decorations::new(APP_NAME).subtitle(self.page.name()).title_menu(Self::title_menu).show(ui, frame, &mut self.window_state);
  }
}
