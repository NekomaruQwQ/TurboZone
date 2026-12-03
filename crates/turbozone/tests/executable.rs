//! Process-level coverage for executable startup.
//!
//! The executable selects `--config`, then `TURBOZONE_CONFIG`; overrides
//! resolve against the working directory. Without either, it asks through a
//! native file dialog, which needs a person and is not exercised here. Startup
//! also requests per-monitor-v2 DPI awareness, which Windows refuses when a
//! compatibility override already fixed the mode; that refusal only warns.
//!
//! Each case spawns the real binary against invalid TOML so startup fails
//! before the UI opens, then reads the selected path back from the fatal
//! parse diagnostic, which names it as supplied. Only the working directory
//! holds the invalid files, so a parse failure on a relative name proves it
//! resolved there. Environment values are set only on the child process.

use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[path = "support/temp_dir.rs"]
mod temp_dir;
use temp_dir::TempDir;

const EXECUTABLE: &str = env!("CARGO_BIN_EXE_turbozone");
const INVALID_TOML: &str = "rules = [";

/// Runs the prepared command, which must fail at startup, and returns stderr.
///
/// A regression that drops an override opens the file dialog, and one that
/// selects a missing path creates a valid empty config and launches the GUI.
/// Neither exits on its own, so the child is killed at a deadline.
fn startup_failure(command: &mut Command) -> String {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            panic!(
                "startup did not fail; the child may be showing a dialog \
                 or the UI");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success(), "startup must fail on invalid TOML");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn overrides_prefer_the_flag_and_resolve_against_the_working_directory() {
    let directory = TempDir::new();
    let flagged = directory.path().join("flagged.toml");
    let environment = directory.path().join("environment.toml");
    fs::write(&flagged, INVALID_TOML).unwrap();
    fs::write(&environment, INVALID_TOML).unwrap();

    let stderr = startup_failure(
        Command::new(EXECUTABLE)
            .current_dir(directory.path())
            .env("TURBOZONE_CONFIG", &environment)
            .args(["--config", "flagged.toml"]));
    assert!(
        stderr.contains("failed to parse configuration: flagged.toml"),
        "{stderr}");
    assert!(!stderr.contains("environment.toml"), "{stderr}");

    let stderr = startup_failure(
        Command::new(EXECUTABLE)
            .current_dir(directory.path())
            .env("TURBOZONE_CONFIG", "environment.toml"));
    assert!(
        stderr.contains("failed to parse configuration: environment.toml"),
        "{stderr}");
}

#[test]
fn refused_dpi_awareness_warns_and_startup_continues() {
    let directory = TempDir::new();
    fs::write(directory.path().join("invalid.toml"), INVALID_TOML).unwrap();

    // `HighDpiAware` is the layer behind the "Application" high-DPI
    // override in the executable's compatibility settings. Windows applies
    // it before `main`, so the per-monitor-v2 request fails with access
    // denied.
    let stderr = startup_failure(
        Command::new(EXECUTABLE)
            .current_dir(directory.path())
            .env("__COMPAT_LAYER", "HighDpiAware")
            .env("RUST_LOG", "warn")
            .args(["--config", "invalid.toml"]));
    assert!(
        stderr.contains("failed to set per-monitor DPI awareness"),
        "{stderr}");
    assert!(
        stderr.contains("failed to parse configuration: invalid.toml"),
        "{stderr}");
}
