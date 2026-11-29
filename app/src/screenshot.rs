use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Clone)]
pub struct ScreenshotState {
    pub target_path: Arc<Mutex<Option<PathBuf>>>,
}

pub fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            if let Some(p) = args.next() {
                return Some(PathBuf::from(p));
            }
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            if !rest.is_empty() {
                return Some(PathBuf::from(rest));
            }
        }
    }
    None
}

pub fn create_main_window(app: &AppHandle, is_screenshot: bool) -> tauri::Result<()> {
    #[allow(unused_mut)]
    let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("MyEnv - Local Development Environment")
        .inner_size(1200.0, 800.0)
        .min_inner_size(800.0, 600.0)
        .visible(true)
        .focused(!is_screenshot);

    #[cfg(target_os = "windows")]
    if is_screenshot {
        builder = builder.always_on_bottom(true);
    }

    let window = builder.build()?;

    #[cfg(target_os = "linux")]
    if is_screenshot {
        use gtk::prelude::GtkWindowExt;
        if let Ok(gtk_win) = window.gtk_window() {
            gtk_win.set_focus_on_map(false);
            gtk_win.set_accept_focus(false);
        }
    }

    Ok(())
}

#[tauri::command]
pub fn capture_screenshot_and_exit(app: AppHandle, state: tauri::State<'_, ScreenshotState>) -> Result<(), String> {
    let target = {
        let guard = state.target_path.lock().map_err(|e| e.to_string())?;
        guard.clone()
    };

    let Some(output_path) = target else {
        return Ok(());
    };

    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "Main window not found".to_string())?;

    #[cfg(target_os = "linux")]
    {
        use std::fs::File;
        use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};

        let app_clone = app.clone();
        let path_clone = output_path.clone();

        window
            .with_webview(move |webview| {
                let wv = webview.inner();
                wv.snapshot(
                    SnapshotRegion::Visible,
                    SnapshotOptions::NONE,
                    None::<&gio::Cancellable>,
                    move |result| {
                        match result {
                            Ok(surface) => {
                                let write_res: Result<(), String> = (|| {
                                    // Render the surface onto a fresh ARgb32 ImageSurface for PNG export
                                    let img = cairo::ImageSurface::create(
                                        cairo::Format::ARgb32,
                                        1200,
                                        800,
                                    )
                                    .map_err(|e| format!("cairo ImageSurface error: {e}"))?;

                                    // If source is already an ImageSurface, check its dimensions
                                    let (w, h) = unsafe {
                                        let ptr = surface.to_raw_none();
                                        let sw = cairo::ffi::cairo_image_surface_get_width(ptr);
                                        let sh = cairo::ffi::cairo_image_surface_get_height(ptr);
                                        if sw > 0 && sh > 0 { (sw, sh) } else { (1200, 800) }
                                    };

                                    let final_img = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h)
                                        .map_err(|e| format!("cairo ImageSurface resize error: {e}"))?;
                                    drop(img);

                                    let ctx = cairo::Context::new(&final_img)
                                        .map_err(|e| format!("cairo Context error: {e}"))?;
                                    ctx.set_source_surface(&surface, 0.0, 0.0)
                                        .map_err(|e| format!("cairo set_source_surface error: {e}"))?;
                                    ctx.paint().map_err(|e| format!("cairo paint error: {e}"))?;
                                    drop(ctx);

                                    let mut file = File::create(&path_clone)
                                        .map_err(|e| format!("File create error: {e}"))?;
                                    final_img
                                        .write_to_png(&mut file)
                                        .map_err(|e| format!("write_to_png error: {e}"))?;
                                    Ok(())
                                })();

                                if let Err(err) = write_res {
                                    eprintln!("Screenshot write error: {err}");
                                    app_clone.exit(1);
                                } else {
                                    app_clone.exit(0);
                                }
                            }
                            Err(err) => {
                                eprintln!("WebView snapshot failed: {err}");
                                app_clone.exit(1);
                            }
                        }
                    },
                );
            })
            .map_err(|e| format!("with_webview failed: {e}"))?;

        return Ok(());
    }

    #[cfg(not(target_os = "linux"))]
    {
        let _ = output_path;
        app.exit(0);
        Ok(())
    }
}
