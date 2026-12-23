//! Native file dialogs: the operating system's own Open, Save and folder windows (Windows Explorer, GTK / KDE through the desktop portal on Linux, Finder on macOS), without freezing the app while they are open.
//!
//! ```ignore
//! // In the app's state, `Action` being any type that says what the dialog was for:
//! dialogs: FileDialogs<Action>,
//! // When a button is clicked:
//! self.dialogs.open_files(ui.ctx(), Action::Import, FileRequest::new().title("Import").filter("Data", &["csv", "toml"]));
//! // Every frame, handle the dialogs that closed:
//! for (action, paths) in self.dialogs.poll() { ... }    // `paths` is empty when the user cancelled
//! ```
//!
//! Each dialog is created on the UI thread (macOS needs that) and waited for on a short-lived thread, which wakes the UI when the user is done. On Linux, file dialogs need a desktop portal (`xdg-desktop-portal-gtk` or `-kde`) or, as a fallback, `zenity`.
//!
//! [`pdf_from_image`] turns a picture (e.g. a screenshot of a chart) into a one-page PDF.



use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;
use egui::{ColorImage, Vec2};





// ==================== FUNCTIONS ====================
/// One-page PDF showing `image` over the whole page, `page_size` wide and tall \[pt\] (1 pt = 1/72 in). The picture keeps all its pixels (it is compressed without loss), so a screenshot from a high-DPI screen stays sharp when zoomed.
pub fn pdf_from_image(image: &ColorImage, page_size: Vec2) -> std::io::Result<Vec<u8>> {
  // Pixels as RGB rows, compressed (FlateDecode).
  let rgb: Vec<u8> = image.pixels().iter().flat_map(|color| [color.r(), color.g(), color.b()]).collect();
  let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
  encoder.write_all(&rgb)?;
  let pixels = encoder.finish()?;

  let [width, height] = [page_size.x, page_size.y];
  let content = format!("q {width:.2} 0 0 {height:.2} 0 0 cm /Im0 Do Q");
  // Objects 1 to 5: catalog, page tree, page, image, page contents (draw the image over the page).
  let objects: [Vec<u8>; 5] = [
    b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
    b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width:.2} {height:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>").into_bytes(),
    [
      format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", image.width(), image.height(), pixels.len()).into_bytes(),
      pixels,
      b"\nendstream".to_vec(),
    ]
    .concat(),
    [format!("<< /Length {} >>\nstream\n", content.len()).into_bytes(), content.into_bytes(), b"\nendstream".to_vec()].concat(),
  ];

  // Header, objects, then the cross-reference table with each object's byte offset (entries are exactly 20 bytes).
  let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
  let mut offsets = Vec::with_capacity(objects.len());
  for (index, object) in objects.iter().enumerate() {
    offsets.push(pdf.len());
    pdf.extend(format!("{} 0 obj\n", index + 1).bytes());
    pdf.extend(object);
    pdf.extend(b"\nendobj\n");
  }
  let xref = pdf.len();
  pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
  for offset in offsets {
    pdf.extend(format!("{offset:010} 00000 n \n").bytes());
  }
  pdf.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
  Ok(pdf)
}



// ==================== STRUCTS ====================
/// What a dialog shows: title, file type filters, starting folder and suggested file name.
#[derive(Debug, Clone, Default)]
pub struct FileRequest {
  title: Option<String>,
  filters: Vec<(String, Vec<String>)>,
  directory: Option<PathBuf>,
  file_name: Option<String>,
}


impl FileRequest {
  pub fn new() -> Self {
    Self::default()
  }


  /// Window title of the dialog.
  pub fn title(mut self, title: impl Into<String>) -> Self {
    self.title = Some(title.into());
    self
  }


  /// File type choice, e.g. `.filter("Designs", &["toml"])`. Add several; the first is selected.
  pub fn filter(mut self, name: impl Into<String>, extensions: &[&str]) -> Self {
    self.filters.push((name.into(), extensions.iter().map(|extension| extension.to_string()).collect()));
    self
  }


  /// Folder the dialog opens in.
  pub fn directory(mut self, directory: impl Into<PathBuf>) -> Self {
    self.directory = Some(directory.into());
    self
  }


  /// Suggested file name (for save dialogs).
  pub fn file_name(mut self, file_name: impl Into<String>) -> Self {
    self.file_name = Some(file_name.into());
    self
  }


  /// The `rfd` dialog with these settings.
  fn dialog(self) -> rfd::AsyncFileDialog {
    let mut dialog = rfd::AsyncFileDialog::new();
    if let Some(title) = self.title {
      dialog = dialog.set_title(title);
    }
    for (name, extensions) in self.filters {
      dialog = dialog.add_filter(name, &extensions);
    }
    if let Some(directory) = self.directory {
      dialog = dialog.set_directory(directory);
    }
    if let Some(file_name) = self.file_name {
      dialog = dialog.set_file_name(file_name);
    }
    dialog
  }
}


/// Open native dialogs and their results. `Tag` tells the app what each dialog was for (e.g. an enum of actions).
pub struct FileDialogs<Tag> {
  pending: Vec<(Tag, Receiver<Vec<PathBuf>>)>,
}


impl<Tag> Default for FileDialogs<Tag> {
  fn default() -> Self {
    FileDialogs { pending: Vec::new() }
  }
}


impl<Tag> FileDialogs<Tag> {
  pub fn new() -> Self {
    Self::default()
  }


  /// Waits for `dialog` on its own thread and sends the chosen paths back, then wakes the UI.
  fn wait(&mut self, ctx: &egui::Context, tag: Tag, dialog: impl Future<Output = Vec<PathBuf>> + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
      let _ = sender.send(pollster::block_on(dialog));
      ctx.request_repaint();
    });
    self.pending.push((tag, receiver));
  }


  /// Asks for one existing file.
  pub fn open_file(&mut self, ctx: &egui::Context, tag: Tag, request: FileRequest) {
    let dialog = request.dialog().pick_file();
    self.wait(ctx, tag, async move { dialog.await.map(|file| file.path().to_path_buf()).into_iter().collect() });
  }


  /// Asks for one or more existing files.
  pub fn open_files(&mut self, ctx: &egui::Context, tag: Tag, request: FileRequest) {
    let dialog = request.dialog().pick_files();
    self.wait(ctx, tag, async move { dialog.await.unwrap_or_default().iter().map(|file| file.path().to_path_buf()).collect() });
  }


  /// Asks where to save a file (the system asks before overwriting). The app writes the file itself.
  pub fn save_file(&mut self, ctx: &egui::Context, tag: Tag, request: FileRequest) {
    let dialog = request.dialog().save_file();
    self.wait(ctx, tag, async move { dialog.await.map(|file| file.path().to_path_buf()).into_iter().collect() });
  }


  /// Asks for a folder.
  pub fn pick_folder(&mut self, ctx: &egui::Context, tag: Tag, request: FileRequest) {
    let dialog = request.dialog().pick_folder();
    self.wait(ctx, tag, async move { dialog.await.map(|folder| folder.path().to_path_buf()).into_iter().collect() });
  }


  /// Whether a dialog is still open.
  pub fn is_open(&self) -> bool {
    !self.pending.is_empty()
  }


  /// Dialogs closed since the last call, with the chosen paths (empty when cancelled). Call it once per frame.
  pub fn poll(&mut self) -> Vec<(Tag, Vec<PathBuf>)> {
    let mut finished = Vec::new();
    let mut index = 0;
    while index < self.pending.len() {
      match self.pending[index].1.try_recv() {
        Err(TryRecvError::Empty) => index += 1,
        result => {
          let (tag, _) = self.pending.swap_remove(index);
          finished.push((tag, result.unwrap_or_default()));
        }
      }
    }
    finished
  }
}
