//! Guards that verification filters rules without normalizing them.
//!
//! Both entry points must behave as the identity on valid rules: authored case,
//! partial patterns, and resize variants survive unchanged, and matching
//! applies case policy only at comparison time. Serialization observes every
//! config field without equality derives.

use turbozone_engine::config_parser::{parse_config, verify_config};
use turbozone_core::{Config, ResizeOptions};
use euclid::default::Size2D;
use serde_json::json;

#[test]
fn verification_preserves_authored_values_and_drops_only_invalid_rules() {
    let source = "[[rules]]\nname = 'tool'\n\
        program.name = 'TOOL.EXE'\nprogram.path.ends_with = '/Tool.EXE'\n\
        window.title.contains = 'Ready'\nresize = [1440, 900]\n\
        [[rules]]\nname = 'fallback'";
    let config: Config = toml::from_str(source).unwrap();
    let authored = serde_json::to_value(&config).unwrap();
    assert_eq!(
        serde_json::to_value(verify_config(config.clone())).unwrap(),
        authored);
    assert_eq!(
        serde_json::to_value(parse_config(source).unwrap()).unwrap(),
        authored);

    let mut invalid = config;
    invalid.rules[0].resize =
        ResizeOptions::Exact { exact: Size2D::new(0, 900) };
    let verified = verify_config(invalid);
    assert_eq!(
        serde_json::to_value(&verified.rules).unwrap(),
        json!([authored["rules"][1]]));
}
