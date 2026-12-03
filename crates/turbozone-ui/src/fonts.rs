//! Bundled typefaces and the icon glyphs that depend on them.
//!
//! The UI owns its complete font stack so text and icons render identically on
//! every machine without reading system fonts. Icon codepoints live beside the
//! font that defines them: a codepoint is meaningful only while that font is
//! installed, so no other crate supplies or replaces fonts for this UI. The
//! font files and their licences live in the repository's `assets/fonts/`.

#![expect(
    clippy::large_include_file,
    reason = "the bundled font is the UI's main typeface")]

use std::sync::Arc;

use eframe::egui;
use egui::{FontData, FontDefinitions, FontFamily};

use nf_icons::nf;

/// Font Awesome checked square glyph from the bundled Nerd Font.
pub const ICON_CHECK_BOX: &str =
    concat!(nf!("nf-fa-check_square_o"), " ");
/// Font Awesome empty square glyph from the bundled Nerd Font.
pub const ICON_EMPTY_BOX: &str =
    concat!(nf!("nf-fa-square_o"), " ");
/// Font Awesome window maximize glyph from the bundled Nerd Font.
pub const ICON_WINDOW: &str =
    concat!(nf!("nf-fa-window_maximize"), " ");

/// Ubuntu Light, egui's own main typeface, patched by Nerd Fonts v3.5.1.
///
/// The Propo variant gives icons their natural advance widths, which suits
/// proportional GUI text; the other variants widen or squeeze them to cells.
const NERD_FONT_NAME: &str = "UbuntuNerdFont-PropoLight";
const NERD_FONT_DATA: &[u8] =
    include_bytes!("../../../assets/fonts/UbuntuNerdFontPropo-Light.ttf");

/// Noto Sans CJK SC Light (Sans2.004), the static language-specific build
/// with Simplified Chinese glyph forms and full CJK, kana, and Hangul
/// coverage, at the same weight as the main typeface.
///
/// It covers CJK text in window titles and program descriptions, which the
/// Latin-only main typeface cannot render.
const CJK_FONT_NAME: &str = "NotoSansCJK-SC";
const CJK_FONT_DATA: &[u8] =
    include_bytes!("../../../assets/fonts/NotoSansCJKsc-Light.otf");

/// The egui default typeface that the bundled text fonts stand in for.
const EGUI_MAIN_FONT_NAME: &str = "Ubuntu-Light";

/// Builds the UI's font definitions from egui's defaults.
///
/// Every family slot that egui fills with its main typeface becomes the Nerd
/// Font followed by the CJK font, and egui's copy of that typeface is dropped.
/// The proportional family always starts with those two fonts, even when the
/// defaults contain no main typeface (egui without its `default_fonts`
/// feature), so body text and icons never silently fall back to tofu.
/// egui's remaining defaults, Hack for monospace text and egui's own icon
/// subset, keep their relative order around the bundled fonts; this crate
/// enables `default_fonts` because monospace text has no bundled face.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let text_fonts = || [NERD_FONT_NAME, CJK_FONT_NAME].map(String::from);

    fonts.font_data.remove(EGUI_MAIN_FONT_NAME);
    fonts.font_data.insert(
        NERD_FONT_NAME.into(),
        Arc::new(FontData::from_static(NERD_FONT_DATA)));
    fonts.font_data.insert(
        CJK_FONT_NAME.into(),
        Arc::new(FontData::from_static(CJK_FONT_DATA)));

    // Substitute in place so fallback chains such as Monospace keep the main
    // typeface at the priority egui chose for it.
    for family in fonts.families.values_mut() {
        for name in std::mem::take(family) {
            if name == EGUI_MAIN_FONT_NAME {
                family.extend(text_fonts());
            } else {
                family.push(name);
            }
        }
    }

    let proportional =
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default();
    proportional.retain(|name| name != NERD_FONT_NAME && name != CJK_FONT_NAME);
    proportional.splice(0..0, text_fonts());

    fonts
}
