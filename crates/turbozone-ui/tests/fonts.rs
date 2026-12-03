//! Public-contract tests for the bundled font stack.
//!
//! The UI's icons and CJK text render correctly only while the bundled fonts
//! lead the proportional family and cover those characters themselves, and rule
//! names render only while the monospace family borrowed from egui's defaults
//! is present. The tests resolve characters through egui's own fallback chain
//! instead of reading font files, so they fail when text would render from the
//! wrong font or as tofu, and they remain valid for any replacement font files
//! that honour the same contract.

use eframe::egui;
use egui::{FontFamily, FontId};
use egui::epaint::text::{Fonts, TextOptions};

use turbozone_ui::fonts::{self, ICON_CHECK_BOX, ICON_EMPTY_BOX, ICON_WINDOW};

/// egui's default main typeface, which the bundled text fonts replace.
const EGUI_MAIN_FONT_NAME: &str = "Ubuntu-Light";

/// egui panics on a family entry that names absent font data, so replacing the
/// main typeface must rewrite every reference to it rather than only dropping
/// its data.
#[test]
fn definitions_replace_main_font_without_dangling_references() {
    let definitions = fonts::definitions();

    assert!(!definitions.font_data.contains_key(EGUI_MAIN_FONT_NAME));
    for (family, names) in &definitions.families {
        for name in names {
            assert!(
                definitions.font_data.contains_key(name),
                "{family:?} names missing font data {name:?}");
        }
    }
}

/// egui renders each character with the first font in the family that has it,
/// so the first listed supplier is the font that actually draws the character
/// on screen.
#[test]
fn icons_and_cjk_render_from_the_leading_bundled_fonts() {
    let definitions = fonts::definitions();
    let proportional = definitions.families[&FontFamily::Proportional].clone();
    let (nerd_font, cjk_font) = (&proportional[0], &proportional[1]);

    let mut fonts = Fonts::new(TextOptions::default(), definitions);
    let mut view = fonts.with_pixels_per_point(1.0);
    let characters = view.characters(&FontFamily::Proportional);
    let renderer = |c: char| characters.get(&c)?.first();

    // Icons carry their own spacing, which must come from the same font as the
    // glyph.
    for icon in [ICON_CHECK_BOX, ICON_EMPTY_BOX, ICON_WINDOW] {
        for c in icon.chars() {
            assert_eq!(renderer(c), Some(nerd_font), "{c:?} in icon {icon:?}");
        }
    }
    // U+4E2D is common CJK text that the Latin-only main typeface lacks.
    assert_eq!(renderer('\u{4e2d}'), Some(cjk_font));
}

/// egui ships no fonts unless its `default_fonts` feature is enabled, which
/// leaves Monospace empty and rule names invisible. Equal advances for narrow
/// and wide letters show that the family resolves to a real monospaced face
/// rather than to a proportional fallback.
#[test]
fn monospace_family_resolves_to_a_monospaced_font() {
    let mut fonts = Fonts::new(TextOptions::default(), fonts::definitions());
    let mut view = fonts.with_pixels_per_point(1.0);
    let font_id = FontId::monospace(14.0);

    let narrow = view.glyph_width(&font_id, 'i');
    let wide = view.glyph_width(&font_id, 'm');
    assert!(narrow > 0.0, "monospace has no glyph for 'i'");
    assert_eq!(narrow, wide);
}
