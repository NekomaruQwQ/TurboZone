use turbozone_engine::config_parser::{parse_config, verify_config};
use turbozone_core::{Config, Pattern, ResizeOptions, Rule};
use euclid::default::Size2D;
use serde_json::json;

/// Verification keeps valid rules exactly as authored and drops only invalid ones.
/// Serialization observes every config field without adding equality derives.
#[test]
fn verification_preserves_authored_values_and_drops_only_invalid_rules() {
    let source = "[[rules]]\nname = 'tool'\n\
        program.name = 'TOOL.EXE'\nprogram.path.ends_with = '/Tool.EXE'\n\
        window.title.contains = 'Ready'\nresize = [1440, 900]\n\
        [[rules]]\nname = 'fallback'";
    let config: Config = toml::from_str(source).unwrap();
    let authored = serde_json::to_value(&config).unwrap();
    assert_eq!(serde_json::to_value(verify_config(config.clone())).unwrap(), authored);
    assert_eq!(serde_json::to_value(parse_config(source).unwrap()).unwrap(), authored);

    let mut invalid = config;
    invalid.rules[0].resize = ResizeOptions::Exact { exact: Size2D::new(0, 900) };
    let verified = verify_config(invalid);
    assert_eq!(serde_json::to_value(&verified.rules).unwrap(), json!([authored["rules"][1]]));
}

#[test]
fn manually_constructed_configs_receive_the_same_semantic_checks() {
    let mut config = Config { rules: vec![Rule::default()] };
    assert!(verify_config(config.clone()).rules.is_empty());
    config.rules[0].name = "tool".into();
    assert_eq!(verify_config(config.clone()).rules.len(), 1);
    config.rules[0].window.title = Some(Pattern::Partial {
        starts_with: "".into(), ends_with: "".into(), contains: "".into(),
    });
    assert!(verify_config(config).rules.is_empty());
}


#[test]
fn loading_and_matching_preserve_authored_program_patterns() {
    let config = parse_config("[[rules]]\nname = 'tool'\nprogram.name = 'TOOL.EXE'").unwrap();
    let pattern = config.rules[0].program.name.as_ref().unwrap();
    assert!(pattern.matches_ignore_case("tool.exe"));
    assert_eq!(pattern, &Pattern::Exact("TOOL.EXE".into()));
}
