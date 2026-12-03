//! Integration coverage for startup configuration loading.
//!
//! The production executable selects the config path and launches a GUI.
//! Tests call the loader with fixture-owned paths, guarding its
//! filesystem contract: a missing file is created with only the remote schema
//! directive, existing user bytes are never rewritten, and unreadable configs
//! fail without creating parent directories.

use std::fs;

use turbozone::config::load_config;

#[path = "support/temp_dir.rs"]
mod temp_dir;
use temp_dir::TempDir;

#[test]
fn missing_config_is_created_empty_with_the_remote_schema_directive() {
    let directory = TempDir::new();
    let path = directory.path().join("local.config.toml");
    assert!(load_config(&path).unwrap().is_empty());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        concat!(
            "#:schema https://raw.githubusercontent.com/NekomaruQwQ/TurboZone",
            "/refs/heads/main/data/config.schema.json\n\n"));
    assert!(!path.with_extension("schema.json").exists());
}

#[test]
fn existing_config_and_unrelated_schema_bytes_are_preserved() {
    let directory = TempDir::new();
    let path = directory.path().join("private.toml");
    for source in [
        "# No schema, intentional formatting\r\n[[rules]]\r\nname = 'app'\r\n",
        concat!(
            "\u{feff}#:schema ./custom.json\r\n# Private notes\r\n",
            "[[rules]]\r\nname = 'app'\r\n"),
    ] {
        fs::write(&path, source).unwrap();
        fs::write(path.with_extension("schema.json"), "stale schema").unwrap();
        assert_eq!(load_config(&path).unwrap()[0].name, "app");
        assert_eq!(fs::read(&path).unwrap(), source.as_bytes());
        assert_eq!(
            fs::read_to_string(path.with_extension("schema.json")).unwrap(),
            "stale schema");
    }
}

#[test]
fn unavailable_or_invalid_config_fails_without_creating_parent_directories() {
    let directory = TempDir::new();
    let missing_parent = directory.path().join("missing");
    load_config(&missing_parent.join("private.toml")).unwrap_err();
    assert!(!missing_parent.exists());
    let path = directory.path().join("private.toml");
    fs::create_dir_all(&path).unwrap();
    assert!(
        load_config(&path)
            .unwrap_err()
            .to_string()
            .contains("failed to read"));
    fs::remove_dir(&path).unwrap();
    fs::write(&path, [0xff, 0xfe]).unwrap();
    assert!(
        load_config(&path)
            .unwrap_err()
            .to_string()
            .contains("failed to read"));
}
