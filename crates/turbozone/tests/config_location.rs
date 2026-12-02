//! Process-level coverage for configuration location selection.
//!
//! The executable selects `--config`, then `TURBOZONE_CONFIG`, then
//! `TurboZone.toml` beside itself; overrides resolve against the working
//! directory. Each case spawns the real binary against invalid TOML so startup
//! fails before the UI opens, then reads the selected path back from the fatal
//! parse diagnostic. Environment values are set only on the child process.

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
/// A regression that selects a missing path creates a valid empty config and
/// launches the GUI instead of exiting, so the child is killed at a deadline.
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
            panic!("startup did not fail; the selected config may have launched the UI");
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
    assert!(stderr.contains(&flagged.display().to_string()), "{stderr}");
    assert!(!stderr.contains(&environment.display().to_string()), "{stderr}");

    let stderr = startup_failure(
        Command::new(EXECUTABLE)
            .current_dir(directory.path())
            .env("TURBOZONE_CONFIG", "environment.toml"));
    assert!(stderr.contains(&environment.display().to_string()), "{stderr}");
}

#[test]
fn default_config_is_turbozone_toml_beside_the_executable() {
    // A private copy keeps the default config out of the build directory.
    let install = TempDir::new();
    let executable = install.path().join("turbozone.exe");
    fs::copy(EXECUTABLE, &executable).unwrap();
    let config = install.path().join("TurboZone.toml");
    fs::write(&config, INVALID_TOML).unwrap();

    let elsewhere = TempDir::new();
    let stderr = startup_failure(
        Command::new(&executable)
            .current_dir(elsewhere.path())
            .env_remove("TURBOZONE_CONFIG"));
    assert!(stderr.contains(&config.display().to_string()), "{stderr}");
}
