//! Windows 11 snap layouts on the custom maximise button of [`Decorations`](super::Decorations). Windows only offers the snap layout flyout when the window answers `WM_NCHITTEST` with `HTMAXBUTTON` over the maximise button, so on Windows the main window is subclassed to do that. The area then belongs to Windows (non-client), and egui stops getting its mouse events, so the subclass reports hover and clicks back through [`events`]. On other systems every function does nothing.
//!
//! See [Support snap layouts for desktop apps on Windows 11](https://learn.microsoft.com/windows/apps/desktop/modernize/ui/apply-snap-layout-menu).



use eframe::egui;





// ==================== PUBLIC API ====================
/// Hover and click of the maximise button seen by Windows (always `false` on other systems).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ButtonEvents {
  pub hovered: bool,
  pub clicked: bool,
}


/// Subclasses the window the first time it is called (Windows only). Call it every frame.
pub fn install(frame: &eframe::Frame, ctx: &egui::Context) {
  #[cfg(windows)]
  windows::install(frame, ctx);

  #[cfg(not(windows))]
  let _ = (frame, ctx);
}


/// Tells Windows where the maximise button is this frame, in egui points from the top-left corner of the window.
pub fn set_button_rect(ctx: &egui::Context, rect: egui::Rect) {
  #[cfg(windows)]
  windows::set_button_rect(rect, ctx.pixels_per_point());

  #[cfg(not(windows))]
  let _ = (ctx, rect);
}


/// Hover state and whether the button was clicked since the last call.
pub fn events() -> ButtonEvents {
  #[cfg(windows)]
  return windows::events();

  #[cfg(not(windows))]
  ButtonEvents::default()
}



// ==================== WINDOWS ====================
#[cfg(windows)]
mod windows {
  use std::sync::OnceLock;
  use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

  use eframe::egui;
  use raw_window_handle::{HasWindowHandle, RawWindowHandle};
  use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
  use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
  use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
  use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
  use windows_sys::Win32::UI::WindowsAndMessaging::{HTMAXBUTTON, WM_MOUSEMOVE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE};

  use super::ButtonEvents;

  /// Identifier of this subclass on the window (any number unique to the app).
  const SUBCLASS_ID: usize = 0x4843_4200;

  /// Maximise button in physical pixels from the top-left corner of the window: [left, top, right, bottom].
  static BUTTON: [AtomicI32; 4] = [const { AtomicI32::new(0) }; 4];

  static INSTALLED: AtomicBool = AtomicBool::new(false);
  static HOVERED: AtomicBool = AtomicBool::new(false);
  static CLICKED: AtomicBool = AtomicBool::new(false);

  /// egui context, to redraw when Windows changes the hover or click state (egui gets no event for them).
  static CONTEXT: OnceLock<egui::Context> = OnceLock::new();


  pub fn install(frame: &eframe::Frame, ctx: &egui::Context) {
    if INSTALLED.load(Ordering::Relaxed) {
      return;
    }
    let Ok(handle) = frame.window_handle() else {
      return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
      return;
    };

    let _ = CONTEXT.set(ctx.clone());
    let hwnd = handle.hwnd.get() as HWND;

    // SAFETY: `hwnd` is this app's live main window. The subclass procedure only reads and writes atomics and passes every message it does not answer to `DefSubclassProc`.
    let installed = unsafe { SetWindowSubclass(hwnd, Some(subclass_procedure), SUBCLASS_ID, 0) };
    INSTALLED.store(installed != 0, Ordering::Relaxed);
  }


  pub fn set_button_rect(rect: egui::Rect, pixels_per_point: f32) {
    let edges = [rect.left(), rect.top(), rect.right(), rect.bottom()];

    for (stored, edge) in BUTTON.iter().zip(edges) {
      stored.store((edge * pixels_per_point).round() as i32, Ordering::Relaxed);
    }
  }


  pub fn events() -> ButtonEvents {
    ButtonEvents {
      hovered: HOVERED.load(Ordering::Relaxed),
      clicked: CLICKED.swap(false, Ordering::Relaxed),
    }
  }


  fn request_repaint() {
    if let Some(ctx) = CONTEXT.get() {
      ctx.request_repaint();
    }
  }


  fn set_hovered(hovered: bool) {
    let was_hovered = HOVERED.swap(hovered, Ordering::Relaxed);

    if was_hovered != hovered {
      request_repaint();
    }
  }


  /// Whether the screen point packed in `lparam` is over the maximise button.
  fn is_over_button(hwnd: HWND, lparam: LPARAM) -> bool {
    // Low and high words are signed: negative on monitors left of or above the main one.
    let mut point = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };

    // SAFETY: `point` is a valid, writable POINT for the duration of the call.
    if unsafe { ScreenToClient(hwnd, &mut point) } == 0 {
      return false;
    }

    let [left, top, right, bottom] = [0, 1, 2, 3].map(|index| BUTTON[index].load(Ordering::Relaxed));
    (point.x >= left) && (point.x < right) && (point.y >= top) && (point.y < bottom)
  }


  /// Asks Windows for a `WM_NCMOUSELEAVE` when the mouse leaves the button.
  fn track_leave(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: hwnd, dwHoverTime: 0 };

    // SAFETY: `track` is a valid, writable TRACKMOUSEEVENT for the duration of the call.
    unsafe { TrackMouseEvent(&mut track) };
  }


  unsafe extern "system" fn subclass_procedure(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let on_button = wparam == HTMAXBUTTON as WPARAM;

    match message {
      // The one answer Windows needs for the snap layout flyout.
      WM_NCHITTEST if is_over_button(hwnd, lparam) => {
        return HTMAXBUTTON as LRESULT;
      }
      WM_NCMOUSEMOVE => {
        set_hovered(on_button);
        if on_button {
          track_leave(hwnd);
        }
      }
      WM_NCMOUSELEAVE | WM_MOUSEMOVE => {
        set_hovered(false);
      }
      // Swallowed: the default handling would run its own maximise-button loop. The click counts on release.
      WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_button => {
        return 0;
      }
      WM_NCLBUTTONUP if on_button => {
        CLICKED.store(true, Ordering::Relaxed);
        request_repaint();
        return 0;
      }
      _ => {}
    }

    // SAFETY: forwards the untouched message to the next window procedure (winit's).
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
  }
}
