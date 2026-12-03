//! Guards acceptance and rule selection for the user-authored configuration
//! format.
//!
//! The parser rejects a whole document only for invalid TOML or top-level
//! structure and otherwise skips each invalid rule independently. Retained
//! cases cover edges a reimplementation could plausibly miss: name grammar
//! boundaries, duplicate claims by skipped rules, inclusive per-axis bounds in
//! verification, selection, and selector queries, mixed resize forms, the TOML
//! fixed-array quirk, field-specific case policy, and priority ties.

use turbozone_engine::*;
use std::rc::Rc;

use euclid::default::{Point2D, Rect, Size2D};
use smol_str::SmolStr;
use turbozone_core::*;
use turbozone_engine::config_parser::*;

/// Deserializes fixtures that exercise semantic verification separately from
/// document parsing.
fn parse(source: &str) -> Config {
    toml::from_str(source).expect("test configuration must deserialize")
}

/// Builds the complete aggregate snapshot consumed by engine matching.
fn window(
    program_name: &str,
    program_path: &str,
    title: &str) -> WindowInfo<()> {
    window_with_size(program_name, program_path, title, Size2D::new(640, 480))
}

/// Varies client geometry without bypassing the snapshot boundary under test.
fn window_with_size(
    program_name: &str,
    program_path: &str,
    title: &str,
    size: Size2D<i32>) -> WindowInfo<()> {
    WindowInfo {
        handle: (),
        title: title.into(),
        state: WindowState::Normal,
        monitor_rect: Rect::new(Point2D::zero(), Size2D::new(1920, 1080)),
        content_rect: Rect::new(Point2D::zero(), size),
        program: Rc::new(ProgramInfo {
            path: program_path.into(),
            name: program_name.into(),
            description: program_name.into(),
        }),
    }
}

#[test]
fn rule_name_rejects_leading_dots_empty_keys_and_other_characters() {
    for name in [
        "",
        ".",
        ".app",
        "app.",
        "app..main",
        "..app",
        "App",
        "app name",
        "app/main",
        "app\\main",
        "\u{e9}",
    ] {
        assert!(!is_valid_rule_name(name), "'{name}' must be rejected");
    }
}

#[test]
fn duplicate_rule_names_keep_the_first_valid_declaration() {
    let config = parse_config(
        r#"
        [[rules]]
        name = "same"
        priority = 1

        [[rules]]
        name = "same"
        priority = 2
    "#).unwrap();
    assert_eq!(
        config.rules.iter().map(|rule| rule.priority).collect::<Vec<_>>(),
        [1]);

    // A skipped declaration never claims its name for later rules.
    let config = parse_config(
        r#"
        [[rules]]
        name = "same"
        priority = 1
        resize.exact = [0, 900]

        [[rules]]
        name = "same"
        priority = 2
    "#).unwrap();
    assert_eq!(
        config.rules.iter().map(|rule| rule.priority).collect::<Vec<_>>(),
        [2]);
}

/// Each axis of each bound is checked separately; both bounds are inclusive.
#[test]
fn out_of_bounds_default_rejects_its_rule() {
    for bounds in [
        "resize.max = [1280, 800]",
        "resize.max = [1439, 900]",
        "resize.max = [1440, 899]",
        "resize.min = [1441, 900]",
        "resize.min = [1440, 901]",
    ] {
        let config = parse(&format!(
            "[[rules]]\nname = 'app'\nresize.default = [1440, 900]\n{bounds}"));
        assert!(validate(&config).is_none(), "{bounds}");
    }

    let rules = validate(&parse(
        "[[rules]]\nname = 'app'\n\
         resize = { default = [1440, 900], min = [1440, 900], \
         max = [1440, 900] }"))
        .expect("a default on both inclusive bounds must validate");
    assert_eq!(rules[0].resize.primary_size(), Some(Size2D::new(1440, 900)));
}

/// Selector bounds apply independently to both axes and include their
/// endpoints.
#[test]
fn selector_limits_check_both_axes_and_reject_nonpositive_sizes() {
    let rules = validate(&parse(
        r#"
        [[rules]]
        name = "app"
        resize.min = [1400, 500]
        resize.max = [3840, 1000]
    "#,
    ))
    .expect("selector limits must validate");
    let resize = rules[0]
        .resize.selector()
        .expect("selector must be enabled");

    for (size, allowed) in [
        ([1440, 900], true),
        ([1400, 500], true),
        ([3840, 1000], true),
        ([1399, 500], false),
        ([1400, 499], false),
        ([3841, 1000], false),
        ([3840, 1001], false),
        ([0, 900], false),
        ([1440, -1], false),
    ] {
        assert_eq!(
            resize.allows_size(Size2D::from(size)),
            allowed,
            "size {size:?}"
        );
    }
    assert!(!ResizeSelector::default().allows_size(Size2D::new(0, 900)));
    assert!(!ResizeSelector::default().allows_size(Size2D::new(1440, -1)));
}

#[test]
fn program_path_matcher_rejects_backslashes() {
    let config = parse(
        r#"
        [[rules]]
        name = "tool"
        program.path = 'C:\Apps\tool.exe'
    "#,
    );

    assert!(validate(&config).is_none(), "backslash path must fail");
}

#[test]
fn matching_rule_prefers_higher_priority_over_source_order() {
    let rules = validate(&parse(
        r#"
        [[rules]]
        name = "first"
        priority = 0

        [[rules]]
        name = "second"
        priority = 10
    "#,
    ))
    .expect("rules must validate");

    assert_eq!(
        matching_rule_name(&rules, &window("app.exe", "c:/app.exe", "App"))
            .map(SmolStr::as_str),
        Some("second")
    );
}

#[test]
fn matching_rule_uses_source_order_for_equal_priority() {
    let rules = validate(&parse(
        r#"
        [[rules]]
        name = "first"
        priority = 10

        [[rules]]
        name = "second"
        priority = 10
    "#,
    ))
    .expect("rules must validate");

    assert_eq!(
        matching_rule_name(&rules, &window("app.exe", "c:/app.exe", "App"))
            .map(SmolStr::as_str),
        Some("first")
    );
}

#[test]
fn size_bounds_are_inclusive() {
    let rules = validate(&parse(
        r#"
        [[rules]]
        name = "bounded"
        window.min = [640, 480]
        window.max = [640, 480]
    "#,
    ))
    .expect("equal inclusive bounds must validate");

    assert_eq!(
        matching_rule_name(
            &rules,
            &window_with_size(
                "app.exe",
                "c:/app.exe",
                "App",
                Size2D::new(640, 480)))
            .map(SmolStr::as_str),
        Some("bounded")
    );

    for size in [[639, 480], [640, 479], [641, 480], [640, 481]] {
        assert_eq!(
            matching_rule_name(
                &rules,
                &window_with_size(
                    "app.exe",
                    "c:/app.exe",
                    "App",
                    Size2D::from(size))),
            None,
            "size {size:?} must fail one of the bounds"
        );
    }
}

/// The checked-in sample is the user-facing reference config, so every rule in
/// it must survive the same per-rule recovery that would otherwise skip it
/// silently.
#[test]
fn sample_config_validates() {
    let config = parse_config(include_str!("../../../data/config.toml"))
        .expect("sample config must deserialize");
    assert_eq!(
        names(&config),
        ["default", "vscode", "edge", "edge.chatgpt"],
        "every sample rule must validate");
}

/// Exact targets and selector fields stay mutually exclusive inside the
/// untagged union, which must also reject unknown fields and oversized pairs
/// instead of ignoring them.
#[test]
fn resize_rejects_mixed_variants_unknown_fields_and_oversized_arrays() {
    for resize in [
        "{ exact = [640, 480], min = [320, 240] }",
        "{ exact = [640, 480], default = [800, 600] }",
        "{ enabled = true }",
        "{ min = [640, 480, 1] }",
    ] {
        let source = format!("[[rules]]\nname = 'app'\nresize = {resize}");
        assert!(
            toml::from_str::<Config>(&source).is_err(),
            "must reject {resize}"
        );
    }
}

#[test]
fn document_level_errors_reject_the_complete_configuration() {
    for source in [
        "[[rules",
        "rules = 'bad'",
        "rules = { name = 'app' }",
        "[rules]
name = 'app'",
        "unknown = []",
        "unknown = 1
[[rules]]
name = 'app'",
    ] {
        assert!(parse_config(source).is_none(), "{source}");
    }
}

#[test]
fn structurally_invalid_rules_are_skipped_independently() {
    for source in [
        "rules = [{ name = 'good' }, 'bad']",
        "rules = ['bad', { name = 'good' }]",
        "rules = [{ name = 'good' }, { name = 'bad', unknown = true }]",
        "rules = [{ name = 'good' }, { priority = 1 }]",
        "rules = [{ name = 'good' }, { name = 'bad', move = 'yes' }]",
    ] {
        let config = parse_config(source).expect(source);
        assert_eq!(names(&config), ["good"], "{source}");
    }
}

#[test]
fn empty_documents_and_documents_with_only_invalid_rules_have_no_rules() {
    for source in [
        "",
        "# Just comments
",
        "rules = []",
        "[[rules]]
name = '.invalid'",
        "[[rules]]
name = 'INVALID'",
    ] {
        assert!(
            parse_config(source).is_some_and(|config| config.rules.is_empty()),
            "{source}");
    }
}

#[test]
fn parser_checks_each_partial_program_component_without_folding_titles() {
    let config = parse_config(
        r#"
        [[rules]]
        name = "app"
        program.name = { starts_with = "TO", ends_with = ".EXE", contains = "OOL" }
        program.path = { starts_with = "C:/", ends_with = "/TOOL.EXE", contains = "/APPS/" }
        window.title = { starts_with = "Tool", ends_with = "Ready", contains = " - " }
    "#).unwrap();
    let rule = &config.rules[0];
    assert!(matches_rule(
        rule,
        &window("tool.exe", "c:/apps/tool.exe", "Tool - Ready")));
    assert!(!matches_rule(
        rule,
        &window("tool.exe", "c:/other/tool.exe", "Tool - Ready")));
    assert!(!matches_rule(
        rule,
        &window("tool.exe", "c:/apps/tool.exe", "tool - Ready")));
}

/// The streaming TOML deserializer accepts trailing elements in fixed-size
/// arrays, so the parser converts each rule from its value tree; an oversized
/// pair must drop only its rule.
#[test]
fn parser_skips_only_the_rule_with_an_oversized_array() {
    for field in [
        "window.min",
        "window.max",
        "resize",
        "resize.exact",
        "resize.min",
        "resize.max",
        "resize.default",
    ] {
        let source =
            format!("[[rules]]
name = 'bad'
{field} = [640, 480, 1]
[[rules]]
name = 'good'");
        assert_eq!(names(&parse_config(&source).unwrap()), ["good"], "{field}");
    }
}

/// Lists accepted rule names in their retained order.
fn names(config: &Config) -> Vec<&str> {
    config.rules.iter().map(|rule| rule.name.as_str()).collect()
}

/// Exercises semantic validation through the same public parser as startup.
/// Returns `None` when any rule is skipped, so single-rule fixtures read as
/// accept or reject.
fn validate(config: &Config) -> Option<Vec<Rule>> {
    let source = toml::to_string(&config)
        .expect("typed test config must serialize");
    let rules = parse_config(&source)?.rules;
    (rules.len() == config.rules.len()).then_some(rules)
}
