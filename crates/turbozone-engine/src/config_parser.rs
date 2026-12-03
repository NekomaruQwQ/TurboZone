//! TOML parsing and per-rule verification for platform-independent
//! configuration.
//!
//! This module owns structural and semantic acceptance of authored [`Config`]
//! values. Invalid TOML or top-level structure rejects the complete document.
//! Each rule is then deserialized and verified independently: an invalid rule
//! is logged with its source index and dropped, while valid siblings keep their
//! authored values and source order. Filesystem access remains a caller
//! concern.

use std::collections::BTreeSet;
use std::fmt::Display;

use euclid::default::Size2D;
use smol_str::*;

use turbozone_core::*;

/// Parses a TOML configuration and keeps every valid rule, without filesystem
/// I/O.
///
/// Invalid TOML, an unknown top-level key, or a non-array `rules` value is
/// logged and returns `None`. Otherwise each rule is recovered independently
/// and every skipped rule is logged by source index. Empty documents remain
/// valid configurations.
pub fn parse_config(source: &str) -> Option<Config> {
    let mut document = toml::from_str::<toml::Table>(source)
        .map_err(|mut error| {
            // TOML normally includes the offending source line in its display
            // text. Configuration contents can be private, so remove that
            // source before logging the parser's explanation.
            error.set_input(None);
            log::error!("failed to deserialize configuration: {error}");
        })
        .ok()?;

    // Rules are detached so one malformed rule cannot fail the whole document.
    // The remaining top level still deserializes through Config, which rejects
    // unknown keys.
    let rules = match document.remove("rules") {
        None => Vec::new(),
        Some(toml::Value::Array(rules)) => rules,
        Some(_) => {
            log::error!(
                "failed to deserialize configuration: \
                 `rules` must be an array of tables");
            return None;
        }
    };
    let mut config = document
        .try_into::<Config>()
        .map_err(|error| {
            log::error!("failed to deserialize configuration: {error}");
        })
        .ok()?;

    // The streaming TOML deserializer does not reject trailing elements in
    // fixed-size arrays. Converting each rule from its complete value tree
    // preserves the exact `[width, height]` contract.
    let rules = rules.into_iter().enumerate().filter_map(|(index, value)| {
        let name = value.get("name")
            .and_then(toml::Value::as_str)
            .map(SmolStr::from);
        value.try_into::<Rule>()
            .map_err(|error| skip_rule(index, name.as_deref(), error))
            .ok()
            .map(|rule| (index, rule))
    });
    config.rules = retain_valid_rules(rules);
    Some(config)
}

/// Returns the configuration with only its valid rules, in their original
/// order.
///
/// Deserialized or manually constructed configurations use the same semantic
/// checks as [`parse_config`]. Each dropped rule is logged by its index in
/// `config.rules`. Accepted rules keep their authored text and resize variants
/// unchanged.
pub fn verify_config(config: Config) -> Config {
    Config { rules: retain_valid_rules(config.rules.into_iter().enumerate()) }
}

/// Returns whether a name is a lowercase sequence of TOML-style dotted bare
/// keys: `^[a-z0-9_-]+(?:\.[a-z0-9_-]+)*$`.
pub fn is_valid_rule_name(name: &str) -> bool {
    // `split` yields one empty key for an empty name, so no separate check is
    // needed.
    name.split('.').all(|key| {
        !key.is_empty()
            && key.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || byte == b'_'
                    || byte == b'-'
            })
    })
}

/// Verifies indexed rules in order, dropping and logging each invalid one.
///
/// Only rules that pass every other check claim their name, so a skipped rule
/// never hides a later valid one. Among valid duplicates, the first declaration
/// wins.
fn retain_valid_rules(
    rules: impl IntoIterator<Item = (usize, Rule)>) -> Vec<Rule> {
    let mut names = BTreeSet::new();
    let mut valid = Vec::new();
    for (index, rule) in rules {
        let verified = verify_rule(&rule).and_then(|()| {
            if names.contains(&rule.name) {
                Err(SmolStr::new_static(
                    "duplicate name; an earlier valid rule already uses it"))
            } else {
                Ok(())
            }
        });
        match verified {
            Ok(()) => {
                names.insert(rule.name.clone());
                valid.push(rule);
            }
            Err(reason) => skip_rule(index, Some(&rule.name), reason),
        }
    }
    valid
}

/// Logs why one rule is dropped, locating it by source index and its name when
/// known.
fn skip_rule(index: usize, name: Option<&str>, reason: impl Display) {
    match name {
        Some(name) => log::error!("skipping rules[{index}] {name:?}: {reason}"),
        None => log::error!("skipping rules[{index}]: {reason}"),
    }
}

/// Checks rule identity before its action and filter constraints.
/// Failure reasons name fields relative to the rule.
fn verify_rule(rule: &Rule) -> Result<(), SmolStr> {
    if !is_valid_rule_name(&rule.name) {
        return Err(SmolStr::new_static(
            "name must match ^[a-z0-9_-]+(?:\\.[a-z0-9_-]+)*$"));
    }
    verify_resize(&rule.resize)?;
    verify_program_filter(&rule.program)?;
    verify_window_filter(&rule.window)
}

/// Checks every configured resize dimension while preserving its serialized
/// variant. Invalid dimensions, inverted bounds, and a default outside its
/// bounds reject the rule.
fn verify_resize(resize: &ResizeOptions) -> Result<(), SmolStr> {
    match *resize {
        ResizeOptions::Boolean(_) => Ok(()),
        ResizeOptions::Exact { exact } => verify_size(exact, "resize.exact"),
        ResizeOptions::SelectorDefault(default) =>
            verify_size(default, "resize"),
        ResizeOptions::Selector(ref selector) => {
            if let Some(size) = selector.default {
                verify_size(size, "resize.default")?;
            }
            verify_size_bounds(selector.min, selector.max, "resize")?;
            verify_default_within_bounds(selector)
        }
    }
}

/// Names the violated bound so authors can fix the default or widen the limits.
fn verify_default_within_bounds(
    selector: &ResizeSelector) -> Result<(), SmolStr> {
    let Some(size) = selector.default else { return Ok(()) };
    if let Some(min) = selector.min
        && (size.width < min.width || size.height < min.height) {
        return Err(format_smolstr!(
            "resize.default {:?} must not be smaller than \
             resize.min {:?} on either axis",
            size.to_array(),
            min.to_array()));
    }
    if let Some(max) = selector.max
        && (size.width > max.width || size.height > max.height) {
        return Err(format_smolstr!(
            "resize.default {:?} must not exceed \
             resize.max {:?} on either axis",
            size.to_array(),
            max.to_array()));
    }
    Ok(())
}

/// Checks executable patterns without changing authored case or path
/// separators.
fn verify_program_filter(filter: &ProgramFilter) -> Result<(), SmolStr> {
    if let Some(ref pattern) = filter.name {
        verify_pattern(pattern, "program.name", false)?;
    }
    if let Some(ref pattern) = filter.path {
        verify_pattern(pattern, "program.path", true)?;
    }
    Ok(())
}

/// Checks title patterns and inclusive size bounds without interpreting case
/// policy.
fn verify_window_filter(filter: &WindowFilter) -> Result<(), SmolStr> {
    if let Some(ref pattern) = filter.title {
        verify_pattern(pattern, "window.title", false)?;
    }
    verify_size_bounds(filter.min, filter.max, "window")
}

/// Rejects ineffective partial filters and invalid path literals before engine
/// use.
fn verify_pattern(
    pattern: &Pattern,
    field: &str,
    is_path: bool) -> Result<(), SmolStr> {
    match *pattern {
        Pattern::Exact(ref literal) => verify_literal(literal, field, is_path),
        Pattern::Partial {
            ref starts_with,
            ref ends_with,
            ref contains,
        } => {
            if starts_with.is_empty()
                && ends_with.is_empty()
                && contains.is_empty() {
                return Err(format_smolstr!(
                    "{field} must contain a nonempty starts_with, ends_with, \
                     or contains"));
            }
            for (name, literal) in [
                ("starts_with", starts_with),
                ("ends_with", ends_with),
                ("contains", contains),
            ] {
                verify_literal(
                    literal,
                    &format_smolstr!("{field}.{name}"),
                    is_path)?;
            }
            Ok(())
        }
    }
}

/// Configured path literals must already use the backend's forward-slash
/// convention.
fn verify_literal(
    literal: &str,
    field: &str,
    is_path: bool) -> Result<(), SmolStr> {
    if is_path && literal.contains('\\') {
        return Err(format_smolstr!(
            "{field} must use forward slashes; backslashes are not accepted"));
    }
    Ok(())
}

/// Validates geometry dimensions while retaining indices from the serialized
/// pair in diagnostics so users can locate the invalid configuration component.
fn verify_size(size: Size2D<i32>, field: &str) -> Result<(), SmolStr> {
    verify_dimension(size.width, &format_smolstr!("{field}[0]"))?;
    verify_dimension(size.height, &format_smolstr!("{field}[1]"))
}

/// Checks supported bounds and rejects inverted axes when both bounds are
/// present.
fn verify_size_bounds(
    min: Option<Size2D<i32>>,
    max: Option<Size2D<i32>>,
    prefix: &str) -> Result<(), SmolStr> {
    if let Some(size) = min {
        verify_size(size, &format_smolstr!("{prefix}.min"))?;
    }
    if let Some(size) = max {
        verify_size(size, &format_smolstr!("{prefix}.max"))?;
    }
    if let (Some(min), Some(max)) = (min, max) {
        let axes = min.to_array().into_iter().zip(max.to_array()).enumerate();
        for (axis, (minimum, maximum)) in axes {
            if minimum > maximum {
                return Err(format_smolstr!(
                    "{prefix}.min[{axis}] must not exceed \
                     {prefix}.max[{axis}]"));
            }
        }
    }
    Ok(())
}

/// Rejects physical-pixel dimensions outside TurboZone's configuration
/// contract.
fn verify_dimension(value: i32, field: &str) -> Result<(), SmolStr> {
    if (1..=MAX_SIZE_DIMENSION).contains(&value) {
        Ok(())
    } else {
        Err(format_smolstr!(
            "{field} must be between 1 and {MAX_SIZE_DIMENSION} inclusive, \
             found {value}"))
    }
}
