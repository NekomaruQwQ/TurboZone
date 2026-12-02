//! Entry point of TurboZone for Windows.

use std::io;
use std::path::PathBuf;

use clap::Parser as _;
use tap::prelude::*;

use eframe::NativeOptions;
use eframe::egui;
use egui::*;

/// Composition binds the native adapter to the engine; UI consumes only core contracts.
type NativeEngine = turbozone_engine::EngineImpl<turbozone_windows::Backend>;
type App = turbozone_ui::app::App<NativeEngine, turbozone_windows::Backend>;

/// Command line of the executable, whose only input is the config location.
///
/// Path selection belongs to the composition root; the loader receives only
/// the resolved absolute path. Clap reads `TURBOZONE_CONFIG` only when
/// `--config` is absent and rejects an empty value from either source. The
/// explicit `about` keeps these maintainer notes out of `--help`.
#[derive(clap::Parser)]
#[command(
    version,
    about = "Rule-driven window centering and resizing",
    long_about = None)]
struct Cli {
    /// Configuration file; a relative path resolves against the working
    /// directory [default: TurboZone.toml beside the executable].
    #[arg(short, long, value_name = "PATH", env = "TURBOZONE_CONFIG")]
    config: Option<PathBuf>,
}

fn main() {
    let cli = Cli::parse();
    pretty_env_logger::init();

    let config_path =
        select_config_path(cli.config)
            .expect("failed to resolve configuration path");
    let config =
        turbozone::config::load_config(&config_path)
            .expect("failed to load configuration file");
    let options =
        NativeOptions {
            viewport: App::viewport(),
            centered: true,
            ..NativeOptions::default()
        };
    let result =
        eframe::run_native("TurboZone", options, Box::new(move |cc| {
            setup_fonts(&cc.egui_ctx);
            App::setup_egui(&cc.egui_ctx);
            Ok(Box::new(App::new(NativeEngine::new(config, <_>::default()))))
        }));

    result.expect("failed to start eframe application");
}

/// Resolves the selected override or default into an absolute config path.
///
/// Overrides resolve lexically against the working directory, matching how a
/// typed path is read, without requiring the file to exist yet. The default
/// depends only on the executable's location, never on the working directory
/// or the user profile.
fn select_config_path(config: Option<PathBuf>) -> io::Result<PathBuf> {
    match config {
        Some(path) => std::path::absolute(path),
        None => Ok(std::env::current_exe()?.with_file_name("TurboZone.toml")),
    }
}

fn setup_fonts(egui: &Context) {
    use std::sync::Arc;
    let mut fonts = FontDefinitions::default();

    match std::fs::read("C:/Windows/Fonts/msyh.ttc") {
        Ok(bytes) => {
            fonts
                .font_data
                .insert(
                    String::from("msyahei_ui"),
                    FontData::from_owned(bytes)
                        .tap_mut(|font| font.index = 1)
                        .pipe(Arc::new));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("msyahei_ui".to_owned());

        },
        Err(err) =>
            log::warn!("failed to load font 'Microsoft YaHei UI': {err}"),
    }

    egui.set_fonts(fonts);
}
