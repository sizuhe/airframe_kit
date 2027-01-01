//! Airframe gallery: every component of the kit, in light and dark mode. Run with `cargo run --example gallery`.
//!
//! Each page is also an example of how to use the components: copy from here.



use std::f64::consts::TAU;

use eframe::egui;
use egui::{Margin, RectAlign, RichText, Stroke};

use airframe_kit::layout::right_aligned;
use airframe_kit::scene::Vec3;
use airframe_kit::scene::math::{dot, norm, normalize, scale, sub};
use airframe_kit::buttons::Size;
use airframe_kit::*;





// ==================== CONSTANTS ====================
const APP_NAME: &str = "Airframe gallery";

/// Airframe logo (dark variation, 256 × 256 px), rendered from `assets/logo/airframe-dark.svg`: window icon and sidebar logo.
const LOGO_PNG: &[u8] = include_bytes!("../assets/logo/airframe-dark-256.png");

/// Initial window size \[px\].
const WINDOW_SIZE: [f32; 2] = [1280.0, 840.0];

/// Supply voltage at the start and after a reset \[V\].
const VOLTAGE_DEFAULT: f64 = 32.0;

/// Duration of the demo simulation loop \[s\].
const SIMULATION_DURATION: f64 = 8.0;

/// Height of the docks of movable panels on the charts page and in the simulation page's left column \[px\].
const CHARTS_DOCK_HEIGHT: f32 = 340.0;
const SIMULATION_DOCK_HEIGHT: f32 = 300.0;



// ==================== FUNCTIONS ====================
fn main() -> eframe::Result {
  // Light / dark follows the system until changed in the settings menu.
  AppWindow::new(APP_NAME).size(WINDOW_SIZE).icon(LOGO_PNG).run(|_creation| Gallery::new())
}


/// Field of a magnetic dipole along `axis` at the origin, at `point` (arbitrary units, 1/r³).
fn dipole_field(point: Vec3, axis: Vec3) -> Vec3 {
  let r = norm(point).max(0.15);
  let unit = scale(point, 1.0 / r);

  scale(sub(scale(unit, 3.0 * dot(axis, unit)), axis), 1.0 / r.powf(3.0))
}


/// Field along the axis of the demo cage: 300 µT in the centre, falling off beyond ±400 mm ([z \[mm\], B \[µT\]], made-up shape).
fn field_points() -> Vec<[f64; 2]> {
  (-100..=100)
    .map(|i| {
      let z = i as f64 * 5.0;
      [z, 300.0 / (1.0 + (z / 400.0).powf(4.0))]
    })
    .collect()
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
}


impl Choice for Page {
  const ALL: &'static [Page] = &[Page::Buttons, Page::Inputs, Page::Feedback, Page::Navigation, Page::Layout, Page::Dock, Page::Charts, Page::Simulation, Page::Window];


  fn label(self) -> &'static str {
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


  fn icon(self) -> Option<&'static str> {
    Some(match self {
      Page::Buttons => icons::CURSOR_CLICK,
      Page::Inputs => icons::TEXTBOX,
      Page::Feedback => icons::BELL,
      Page::Navigation => icons::COMPASS,
      Page::Layout => icons::LAYOUT,
      Page::Dock => icons::SQUARES_FOUR,
      Page::Charts => icons::CHART_LINE,
      Page::Simulation => icons::CUBE,
      Page::Window => icons::APP_WINDOW,
    })
  }
}


/// Example choices for selects, tabs and segmented controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
  Square,
  Circle,
  Hexagon,
}


impl Choice for Shape {
  const ALL: &'static [Shape] = &[Shape::Square, Shape::Circle, Shape::Hexagon];


  fn label(self) -> &'static str {
    match self {
      Shape::Square => "Square",
      Shape::Circle => "Circle",
      Shape::Hexagon => "Hexagon",
    }
  }
}


/// Colour themes to pick from in the settings menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ThemeChoice {
  Classic,
  Warm,
}


impl ThemeChoice {
  fn theme(self) -> Theme {
    match self {
      ThemeChoice::Warm => Theme::warm(),
      ThemeChoice::Classic => Theme::classic(),
    }
  }
}


impl Choice for ThemeChoice {
  const ALL: &'static [ThemeChoice] = &[ThemeChoice::Classic, ThemeChoice::Warm];


  fn label(self) -> &'static str {
    match self {
      ThemeChoice::Warm => "Warm",
      ThemeChoice::Classic => "Classic",
    }
  }


  // Colour temperature; the sun and moon already mean light and dark mode.
  fn icon(self) -> Option<&'static str> {
    match self {
      ThemeChoice::Warm => Some(icons::THERMOMETER_HOT),
      ThemeChoice::Classic => Some(icons::THERMOMETER_COLD),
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


/// Panels of the dock group: they can be moved between the docks of the dock, charts and simulation pages, or popped out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum GalleryPanel {
  Parameters,
  Field,
  Results,
  Notes,
  Log,
  Signal,
  Profile,
  Help,
}


impl GalleryPanel {
  fn title(self) -> &'static str {
    match self {
      GalleryPanel::Parameters => "Parameters",
      GalleryPanel::Field => "Field",
      GalleryPanel::Results => "Results",
      GalleryPanel::Notes => "Notes",
      GalleryPanel::Log => "Log",
      GalleryPanel::Signal => "Live signal",
      GalleryPanel::Profile => "Field profile",
      GalleryPanel::Help => "About these panels",
    }
  }
}


/// State of every demo widget.
struct Gallery {
  page: Page,
  theme: ThemeChoice,
  sidebar_collapsed: bool,
  free_grid: bool,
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
  playback: Playback,
  colormap: Colormap,
  show_surface: bool,
  show_field: bool,
  show_particles: bool,
  arrow_scale: f64,
  // Charts
  signal: Samples,
  // Dock layout
  docking: bool,
  // Native file dialogs
  dialogs: FileDialogs<FileAction>,
  file_status: String,
}


impl Gallery {
  fn new() -> Self {
    let mut playback = Playback::new(SIMULATION_DURATION);
    playback.playing = true;

    Gallery {
      page: Page::Buttons,
      theme: ThemeChoice::Classic,
      sidebar_collapsed: false,
      free_grid: false,
      bold: true,
      live: false,
      clicks: 0,
      name: String::new(),
      search: String::new(),
      password: String::new(),
      length: 1.2,
      voltage: VOLTAGE_DEFAULT,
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
            ui.add(IconButton::new(icons::CUBE).enabled(false).tooltip("Disabled"));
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

      grid.cell(|ui| {
        Card::new().title("Sizes").note("Button, toggle and segmented control on one scale").show(ui, |ui| {
          for (size, label) in [(Size::Small, "Small"), (Size::Medium, "Medium"), (Size::Large, "Large")] {
            ui.horizontal(|ui| {
              ui.add(Button::secondary(label).size(size));
              ui.add(Toggle::new(&mut self.live, "Live").size(size));
              ui.add(Segmented::of(&mut self.segment).size(size));
            });
          }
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
          Form::new("numbers").rows(ui, |form| {
            form.row("Side", NumberInput::new(&mut self.length).scale(1e3).unit("mm").range(100.0..=5000.0).step(10.0).decimals(0));
            form.row("Voltage", NumberInput::new(&mut self.voltage).unit("V").range(0.0..=60.0).decimals(1));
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
            ui.add(Select::of("shape", &mut self.shape).width(120.0));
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
          ui.add(Progress::new(self.progress).label("Uniform region search"));
          ui.add_space(6.0);
          ui.add(Progress::new(self.progress).tone(Tone::Success).height(4.0));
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
    GridLayout::new("navigation").columns(2).min_column_width(360.0).show(ui, |grid| {
      grid.cell(|ui| {
        Card::new().title("Tabs & segmented").show(ui, |ui| {
          ui.add(Tabs::of(&mut self.tab));
          ui.add_space(6.0);
          ui.label(format!("Tab: {:?}", self.tab));
          ui.add_space(10.0);
          ui.add(Segmented::of(&mut self.segment));
          ui.label(format!("Segment: {:?}", self.segment));
        });
      });

      grid.cell(|ui| {
        Card::new().title("Accordion").show(ui, |ui| {
          Accordion::new("Wire").icon(icons::LINE_SEGMENT).default_open(true).show(ui, |ui| {
            ui.label("AWG 16, 1.291 mm, no insulation.");
          });
          ui.add_space(4.0);
          let mut reset = false;
          // Disabled, so never clicked: shown to check that a click on it does not fold the section.
          let mut filter = false;
          let funnel = IconButton::new(icons::FUNNEL)
            .enabled(false)
            .tooltip("Filter (disabled: a click does not fold the section)");
          let reset_button = IconButton::new(icons::ARROW_COUNTER_CLOCKWISE).tooltip("Reset the voltage");
          Accordion::new("Power supply")
            .icon(icons::LIGHTNING)
            .title_button(funnel, &mut filter)
            .title_button(reset_button, &mut reset)
            .show(ui, |ui| {
              ui.add(NumberInput::new(&mut self.voltage).unit("V").range(0.0..=60.0).decimals(1));
            });
          if reset {
            self.voltage = VOLTAGE_DEFAULT;
          }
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
        Card::new().title("Full width").note("A whole column, or a single component").show(ui, |ui| {
          fill_width(ui, |ui| {
            ui.add(Segmented::of(&mut self.segment));
            ui.add(Select::of("full_width_shape", &mut self.shape));
            ui.add(NumberInput::new(&mut self.voltage).unit("V").range(0.0..=60.0).decimals(1));
          });
          ui.add_space(4.0);
          Accordion::new("Only the button").default_open(true).show(ui, |ui| {
            ui.add(Toggle::new(&mut self.live, "Live").icon(icons::BROADCAST));
            ui.add(Button::secondary("Export").icon(icons::FILE_ARROW_DOWN).full_width());
          });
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
      if ui
        .add(Button::secondary("Reset layout").icon(icons::ARROW_COUNTER_CLOCKWISE))
        .on_hover_text("Puts every panel of every page back where it started")
        .clicked()
      {
        self.panels().reset(ui.ctx());
      }
    });
    // Under the controls, where it wraps: in the row it would not, and a row wider than the window widens the page and the dock with it.
    ui.weak(if self.docking {
      "Drag a tab onto another panel or onto one of its edges; right-click it to move it to another page; its arrow pops it out. Drag the gaps to resize."
    } else {
      "Layout locked: panels only resize."
    });
    ui.add_space(8.0);

    self.panels().show(ui, Page::Dock, |panel| panel.title().to_owned(), |ui, panel| self.draw_panel(ui, panel));
  }


  /// The docks of the dock group and the layouts they start with, named after their pages. Airframe remembers where each panel is, so this is the same in every frame.
  fn panels(&self) -> DockGroup<GalleryPanel> {
    // Dock page: parameters on the left, the field plot top right, three tabs under it.
    let mut dock = DockLayout::new(vec![GalleryPanel::Parameters]);
    let [_, right] = dock.main_surface_mut().split_right(NodeIndex::root(), 0.32, vec![GalleryPanel::Field]);
    dock
      .main_surface_mut()
      .split_below(right, 0.58, vec![GalleryPanel::Results, GalleryPanel::Notes, GalleryPanel::Log]);

    let mut charts = DockLayout::new(vec![GalleryPanel::Signal]);
    charts.main_surface_mut().split_right(NodeIndex::root(), 0.7, vec![GalleryPanel::Help]);

    DockGroup::new("gallery_panels")
      .docking(self.docking)
      .dock(Page::Dock, dock)
      .dock(Page::Charts, charts)
      .dock(Page::Simulation, DockLayout::new(vec![GalleryPanel::Profile]))
  }


  /// Contents of a panel of the dock group, wherever it is: in a dock of any page or in its own window.
  fn draw_panel(&mut self, ui: &mut egui::Ui, panel: &mut GalleryPanel) {
    match panel {
      GalleryPanel::Parameters => {
        Form::new("dock_parameters").rows(ui, |form| {
          form.row(
            "Side",
            NumberInput::new(&mut self.length).scale(1e3).unit("mm").range(100.0..=5000.0).step(10.0).decimals(0),
          );
          form.row("Voltage", NumberInput::new(&mut self.voltage).unit("V").range(0.0..=60.0).decimals(1));
          form.row("Material", Combobox::new("dock_material", &mut self.material, &self.materials).width(140.0));
        });
      }
      GalleryPanel::Field => {
        Chart2D::new("dock_field").x_label("z [mm]").y_label("B [µT]").line("Model", field_points()).show(ui);
      }
      GalleryPanel::Results => {
        DataTable::new("dock_results")
          .header(["", "Interior (Z)", "Middle (X)", "Exterior (Y)"])
          .row("Resistance [Ω]", ["7.43", "7.96", "8.49"])
          .row("Max current [A]", ["4.309", "4.021", "3.769"])
          .show(ui);
      }
      GalleryPanel::Notes => {
        ui.label("Panels keep their state while they move: this text, the inputs and the chart zoom stay as they are.");
      }
      GalleryPanel::Log => {
        Alert::new(Tone::Success, "Design calculated").show(ui);
        Alert::new(Tone::Info, "Layout restored").show(ui);
      }
      // `Samples` keeps the lowest and highest value of every block of points, so the cost does not depend on how many there are; zoom in to see every sample.
      GalleryPanel::Signal => {
        Chart2D::new("signal_chart")
          .x_label("t [s]")
          .y_label("V")
          .height(220.0)
          .line("Signal", &self.signal)
          .show(ui);
      }
      GalleryPanel::Profile => {
        Chart2D::new("profile_chart")
          .x_label("z [mm]")
          .y_label("B [µT]")
          .height(200.0)
          .line("Model", field_points())
          .show(ui);
      }
      GalleryPanel::Help => {
        ui.label("Drag a tab onto another panel to stack them, or onto one of its edges to split it. Right-click a tab to move it to the dock of the other page or to an open window. The arrow at the right of a tab bar pops that panel out to its own window, where it can be docked again.");
      }
    }
  }


  fn charts(&mut self, ui: &mut egui::Ui) {
    let field = field_points();
    let samples: Vec<[f64; 2]> = (-10..=10)
      .map(|i| {
        let z = i as f64 * 45.0;
        [z, (300.0 / (1.0 + (z / 400.0).powf(4.0))) + (7.0 * (i as f64 * 1.7).sin())]
      })
      .collect();

    GridLayout::new("charts").columns(2).min_column_width(380.0).show(ui, |grid| {
      grid.cell(|ui| {
        // A marked span and a cursor: drawn under the data, not in the legend.
        Card::new().title("Line and scatter").note("Span and cursor").show(ui, |ui| {
          Chart2D::new("line_chart")
            .x_label("z [mm]")
            .y_label("B [µT]")
            .height(260.0)
            .span("Interior", -200.0, 200.0)
            .cursor(300.0)
            .line("Model", field)
            .scatter("Measured", samples)
            .show(ui);
        });
      });

      grid.cell(|ui| {
        Card::new().title("Bars").show(ui, |ui| {
          let bars = vec![[0.0, 137.9], [1.0, 128.7], [2.0, 120.6]];
          Chart2D::new("bar_chart").x_label("Pair").y_label("Power [W]").height(260.0).bars("Max power", bars, 0.6).show(ui);
        });
      });
    });

    // Panels the user can move to the simulation page with a right-click on their tab, or pop out to their own window.
    ui.add_space(12.0);
    let size = egui::vec2(ui.available_width(), CHARTS_DOCK_HEIGHT);
    ui.allocate_ui(size, |ui| {
      ui.set_min_size(size);
      self
        .panels()
        .show(ui, Page::Charts, |panel| panel.title().to_owned(), |ui, panel| self.draw_panel(ui, panel));
    });
  }


  fn simulation(&mut self, ui: &mut egui::Ui) {
    self.playback.advance(ui.ctx());
    let (mut left, mut right) = SplitView::new("simulation").split(ui);

    // The inputs, then the dock of this page, scrolling together.
    egui::ScrollArea::vertical().auto_shrink(false).show(&mut left, |ui| {
      // One accordion per group: open by default, folded away when not needed.
      Card::input("Simulation").fill_height(false).scroll(false).show(ui, |ui| {
        Accordion::new("Layers").icon(icons::STACK).default_open(true).show(ui, |ui| {
          ui.add(Switch::new(&mut self.show_surface).label("Wave surface"));
          ui.add(Switch::new(&mut self.show_field).label("Rotating dipole field"));
          ui.add(Switch::new(&mut self.show_particles).label("Orbiting particles"));
        });

        Accordion::new("Display").icon(icons::SLIDERS_HORIZONTAL).default_open(true).show(ui, |ui| {
          Form::new("simulation_form").rows(ui, |form| {
            form.row("Colour map", Select::of("colormap", &mut self.colormap).width(110.0));
            form.row("Arrow length", NumberInput::new(&mut self.arrow_scale).range(0.02..=0.5).step(0.02).decimals(2));
          });
        });

        Accordion::new("Legend").icon(icons::PALETTE).default_open(true).show(ui, |ui| {
          ui.add(ColorBar::new(self.colormap, 0.0, 1.0).label("Height / field strength [a.u.]"));
        });

        Accordion::new("Playback").icon(icons::PLAY).default_open(true).show(ui, |ui| {
          ui.add(PlaybackControls::new(&mut self.playback));
        });
      });

      ui.add_space(12.0);
      let size = egui::vec2(ui.available_width(), SIMULATION_DOCK_HEIGHT);
      ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        self
          .panels()
          .show(ui, Page::Simulation, |panel| panel.title().to_owned(), |ui, panel| self.draw_panel(ui, panel));
      });
    });

    let time = self.playback.time;
    let colormap = self.colormap;
    let (show_surface, show_field, show_particles, arrow_scale) = (self.show_surface, self.show_field, self.show_particles, self.arrow_scale);

    Card::output("Scene").note(format!("t = {time:.2} s")).show(&mut right, |ui| {
      Scene3D::remembered("scene", OrbitCamera::new(2.3, 0.5)).extent(1.3).show(ui, |scene| {
        let colors = scene.palette;
        // Never changes: made once and kept on the GPU, while the rest is made again in every frame.
        scene.layer("floor", (), |scene| {
          scene.auto_grid(-0.9, 1.2, 20.0, colors.scene_grid);
          scene.axes(1.0);
        });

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
                // Arrows show the direction; colour shows the (log-scaled) strength.
                let strength = ((norm(vector).ln() + 1.0) / 6.0).clamp(0.0, 1.0);
                field.push((point, scale(normalize(vector), strength.max(0.3))));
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

        scene.label([0.0, 0.0, 1.15], format!("{} elements", scene.len()), colors.text_weak, 11.0);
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
        if ui.add(IconButton::new(page.icon().unwrap_or_default()).selected(self.page == page).tooltip(page.label())).clicked() {
          self.page = page;
        }
      }

      right_aligned(ui, |ui| {
        DropdownMenu::icon(icons::GEAR_SIX).tooltip("Settings").align(RectAlign::TOP_END).keep_open().show(ui, |ui| {
          ui.strong("Settings");
          ui.separator();
          // No smallest label width: the labels sit right next to their controls.
          let colours = Form::new("settings").label_width(0.0).rows(ui, |form| {
            form.row("Mode", ThemeSwitch::new().icons_only(true));
            // Icons only, with the names as tooltips.
            form.row("Colours", Segmented::of_icons(&mut self.theme))
          });
          if colours.changed() {
            self.theme.theme().install(ui.ctx());
          }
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

    Sidebar::new("pages").logo(Logo::png(LOGO_PNG)).collapsed(self.sidebar_collapsed).show(ui, |ui| Sidebar::pages(ui, &mut self.page, &Page::SIDEBAR));

    // Clicking the title opens a small info menu that closes by itself.
    Decorations::new(APP_NAME).subtitle(self.page.label()).title_menu(Self::title_menu).show_around(ui, frame, |ui| match self.page {
      // Pages that fill the window instead of scrolling.
      Page::Simulation => self.simulation(ui),
      Page::Dock => self.dock(ui),
      page => {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match page {
          Page::Buttons => self.buttons(ui),
          Page::Inputs => self.inputs(ui),
          Page::Feedback => self.feedback(ui),
          Page::Navigation => self.navigation(ui),
          Page::Layout => self.layout(ui),
          Page::Charts => self.charts(ui),
          Page::Window => self.window(ui),
          Page::Simulation | Page::Dock => {}
        });
      }
    });

    // Panels popped out of the dock group, whichever page is shown.
    self.panels().show_windows(ui.ctx(), |panel| panel.title().to_owned(), |ui, panel| self.draw_panel(ui, panel));
  }
}
