use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN: &str = "main";
pub const CAPTURE: &str = "capture";

pub fn open_main(app: &AppHandle) {
    open(app, MAIN, |b| {
        b.title("Domodesk")
            .inner_size(720.0, 640.0)
            .min_inner_size(420.0, 360.0)
    });
}

pub fn open_capture(app: &AppHandle) {
    open(app, CAPTURE, |b| {
        b.title("Quick note")
            .inner_size(520.0, 120.0)
            .resizable(false)
            .minimizable(false)
            .maximizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .center()
    });
}

type Builder<'a> = WebviewWindowBuilder<'a, tauri::Wry, AppHandle>;

/// Focuses the window, or builds it if it was closed.
fn open(
    app: &AppHandle,
    label: &'static str,
    configure: impl for<'a> FnOnce(Builder<'a>) -> Builder<'a> + Send + 'static,
) {
    let app = app.clone();
    // Building a window inside an event handler deadlocks on Windows.
    std::thread::spawn(move || {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.unminimize();
            let _ = window.set_focus();
            return;
        }
        let builder = WebviewWindowBuilder::new(&app, label, WebviewUrl::default());
        match configure(builder).build() {
            Ok(window) => {
                let _ = window.set_focus();
            }
            Err(e) => eprintln!("cannot open the {label} window: {e}"),
        }
    });
}
