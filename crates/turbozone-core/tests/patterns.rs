//! Guards the literal pattern semantics shared by every configured filter.
//!
//! Partial components are ANDed, an entirely empty partial must never match
//! even when built without verification, and case-insensitive matching folds
//! only ASCII letters on both sides.

use turbozone_core::Pattern;

#[test]
fn partial_patterns_require_every_configured_component() {
    let pattern = Pattern::Partial {
        starts_with: "Tool".into(),
        ends_with: "Ready".into(),
        contains: " - ".into(),
    };
    assert!(pattern.matches("Tool - Ready"));
    assert!(pattern.matches_ignore_case("TOOL - READY"));
    for input in ["Other - Ready", "Tool - Busy", "Tool Ready", ""] {
        assert!(!pattern.matches(input), "{input}");
        assert!(!pattern.matches_ignore_case(input), "{input}");
    }
    assert!(!pattern.matches("tool - ready"));
}

#[test]
fn manually_constructed_empty_partials_fail_closed() {
    let pattern = Pattern::Partial {
        starts_with: "".into(), ends_with: "".into(), contains: "".into(),
    };
    for input in ["", "Tool"] {
        assert!(!pattern.matches(input));
        assert!(!pattern.matches_ignore_case(input));
    }
}

/// Short and long literals exercise both SmolStr storage paths, for exact
/// case-sensitive matches as well as folded ones. Non-ASCII case pairs, the
/// dotted I, and sharp S must not fold.
#[test]
fn insensitive_matching_folds_only_ascii_letters() {
    for (literal, input) in [
        ("\u{e4}BC", "\u{e4}bc"),
        ("\u{e4}bc", "\u{e4}BC"),
        ("\u{e4}BCDEFGHIJKLMNOPQRSTUVWXYZ", "\u{e4}bcdefghijklmnopqrstuvwxyz"),
    ] {
        let pattern = Pattern::Exact(literal.into());
        assert!(pattern.matches(literal), "{literal}");
        assert!(pattern.matches_ignore_case(input), "{literal}");
        assert!(!pattern.matches(input), "{literal}");
    }
    for (literal, input) in [
        ("\u{c4}BC", "\u{e4}bc"),
        ("\u{c4}BCDEFGHIJKLMNOPQRSTUVWXYZ", "\u{e4}bcdefghijklmnopqrstuvwxyz"),
        ("\u{130}", "i\u{307}"),
        ("\u{1e9e}", "\u{df}"),
        ("\u{df}", "SS"),
    ] {
        let pattern = Pattern::Exact(literal.into());
        assert!(!pattern.matches_ignore_case(input), "{literal}");
    }

    let pattern = Pattern::Partial {
        starts_with: "\u{c4}PP".into(),
        ends_with: "\u{7d42}\u{7aef}".into(),
        contains: " - Ready - ".into(),
    };
    assert!(pattern.matches_ignore_case(
        "\u{c4}pp - READY - \u{7d42}\u{7aef}"));
    assert!(!pattern.matches_ignore_case(
        "\u{e4}pp - READY - \u{7d42}\u{7aef}"));
}
