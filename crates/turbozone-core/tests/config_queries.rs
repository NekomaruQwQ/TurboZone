//! Guards the documented mapping from authored `resize` forms to their resize
//! queries.
//!
//! `ResizeOptions` is an untagged Serde union, so the variant each TOML form
//! lands in depends on field shapes and `deny_unknown_fields` rather than on
//! an explicit tag. This table pins the user-facing outcome of every
//! documented form, not the variant layout.

use euclid::default::Size2D;
use smol_str::format_smolstr;
use turbozone_core::{Config, ResizeSelector};

#[test]
fn resize_queries_interpret_every_form_without_changing_the_variant() {
    for (resize, primary, selector) in [
        ("", None, None),
        ("resize = false", None, None),
        ("resize = true", None, Some(ResizeSelector::default())),
        ("resize = {}", None, Some(ResizeSelector::default())),
        ("resize.exact = [1440, 900]", Some(Size2D::new(1440, 900)), None),
        ("resize = [1440, 900]", Some(Size2D::new(1440, 900)),
            Some(ResizeSelector {
                default: Some(Size2D::new(1440, 900)), ..Default::default()
            })),
        ("resize.min = [960, 540]", None, Some(ResizeSelector {
            min: Some(Size2D::new(960, 540)), ..Default::default()
        })),
        (concat!(
            "resize = { default = [1440, 900], ",
            "min = [960, 540], max = [1280, 800] }"),
            None, Some(ResizeSelector {
                default: Some(Size2D::new(1440, 900)),
                min: Some(Size2D::new(960, 540)),
                max: Some(Size2D::new(1280, 800)),
            })),
    ] {
        let source = format_smolstr!("[[rules]]\nname = 'tool'\n{resize}");
        let config: Config = toml::from_str(&source).unwrap();
        let rule = &config.rules[0].resize;
        let authored = serde_json::to_value(rule).unwrap();
        assert_eq!(rule.primary_size(), primary, "{resize}");
        assert_eq!(rule.selector(), selector, "{resize}");
        assert_eq!(serde_json::to_value(rule).unwrap(), authored);
    }
}
