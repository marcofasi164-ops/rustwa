#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![recursion_limit = "512"]

mod app;
mod audio;
mod audio_call;
mod backend;
mod demo;
mod i18n;
mod model;
mod store;
mod theme;
mod update;
mod video_call;

use std::path::PathBuf;

fn main() -> eframe::Result {
    let mut options = app::LaunchOptions::default();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" => options.demo = true,
            "--link" => options.link = true,
            "--dark" => options.dark = true,
            "--data-dir" => {
                if let Some(path) = args.next() {
                    options.data_dir = Some(PathBuf::from(path));
                }
            }
            "--help" | "-h" => {
                println!(
                    "RustWA - native WhatsApp desktop client\n\n\
                     Usage: rustwa [OPTIONS]\n\n\
                     Options:\n  \
                       --demo             Open the local demo immediately\n  \
                       --link             Start the QR linking screen immediately\n  \
                       --dark             Start with the dark theme\n  \
                       --data-dir <PATH>  Store chats and session data in PATH\n  \
                       -h, --help         Show this help\n\n\
                     Environment:\n  \
                       RUSTWA_DATA_DIR    Same as --data-dir"
                );
                return Ok(());
            }
            other => {
                if let Some(path) = other.strip_prefix("--data-dir=") {
                    options.data_dir = Some(PathBuf::from(path));
                }
            }
        }
    }

    // If the previous session downloaded an update, install it before the UI starts.
    {
        let data_dir = options
            .data_dir
            .clone()
            .or_else(|| std::env::var_os("RUSTWA_DATA_DIR").map(PathBuf::from))
            .unwrap_or_else(|| {
                directories::ProjectDirs::from("app", "RustWA", "RustWA")
                    .map(|dirs| dirs.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from(".rustwa-data"))
            });
        update::apply_pending_exe(&data_dir);
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustWA")
            .with_app_id("rustwa")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([940.0, 640.0]),
        ..Default::default()
    };

    eframe::run_native(
        "RustWA",
        native_options,
        Box::new(move |cc| Ok(Box::new(app::RustwaApp::new(cc, options)))),
    )
}
