use turbozone::config::load_config;
use turbozone_windows::dpi::set_dpi_awareness_per_monitor_v2;

use deps::prelude::*;

use clap::Parser as _;
use eframe::NativeOptions;

type Platform =
    turbozone_windows::PlatformImpl;
type Engine =
    turbozone_engine::EngineImpl<Platform>;
type App =
    turbozone_ui::app::App<Engine, Platform>;

#[derive(clap::Parser)]
#[command(version)]
#[command(about = "Rule-driven window centering and resizing tool")]
#[command(long_about = None)]
struct Args {
    /// Path to the configuration file. If omitted, a dialog is shown to
    /// select it.
    #[arg(short, long, value_name = "PATH")]
    #[arg(env = "TURBOZONE_CONFIG")]
    config: Option<PathBuf>,
}

fn show_config_dialog() -> PathBuf {
    native_dialog::DialogBuilder::file()
        .set_title("Select a config file for TurboZone")
        .add_filter("TOML File", ["toml"])
        .open_single_file()
        .show()
        .expect("failed to show dialog")
        .expect("no config file selected")
}

fn main() {
    pretty_env_logger::init();

    if let Err(err) = set_dpi_awareness_per_monitor_v2() {
        log::warn!("failed to set per-monitor DPI awareness: {err}");
    }

    let Args { config } = Args::parse();

    let config =
        load_config(&config.unwrap_or_else(show_config_dialog))
            .expect("failed to load configuration file");

    let options =
        NativeOptions {
            viewport: App::viewport(),
            centered: true,
            ..default()
        };

    let result =
        eframe::run_native("TurboZone", options, Box::new(move |cc| {
            App::setup_egui(&cc.egui_ctx);
            Platform::default()
                .pipe(|platform| Engine::new(config, platform))
                .pipe(App::new)
                .pipe(Box::new)
                .pipe(App::into_dyn_app)
                .pipe(Ok)
        }));

    result.expect("failed to start eframe application");
}
