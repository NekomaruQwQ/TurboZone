//! Guards the `move` default: omission enables centering, and an authored
//! `false` survives serialization even though only non-default values are
//! written.

use smol_str::format_smolstr;
use turbozone_core::Config;

#[test]
fn move_defaults_to_true_and_an_explicit_false_survives_a_round_trip() {
    for (field, relocate) in [
        ("", true),
        ("move = true", true),
        ("move = false", false),
    ] {
        let source = format_smolstr!("[[rules]]\nname = 'tool'\n{field}");
        let config: Config = toml::from_str(&source).unwrap();
        assert_eq!(config.rules[0].relocate, relocate, "{field}");

        let serialized = toml::to_string(&config).unwrap();
        assert_eq!(
            serialized.contains("move = false"),
            !relocate,
            "{serialized}");
        let reparsed: Config = toml::from_str(&serialized).unwrap();
        assert_eq!(reparsed.rules[0].relocate, relocate, "{serialized}");
    }
}
