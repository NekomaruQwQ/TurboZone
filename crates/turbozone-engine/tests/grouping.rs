//! Guards the grouping identity and order that the UI presents.
//!
//! Groups key on the winning rule and the ASCII-lowercase program path, so
//! paths differing only in ASCII case share a group whose first member
//! supplies display casing, while non-ASCII case differences stay apart just
//! as program rules see them. Group order follows rule source order,
//! independent of the priority that selected each rule.

use turbozone_engine::config_parser::parse_config;
use std::rc::Rc;
use turbozone_engine::group_windows;

use euclid::default::{Point2D, Rect, Size2D};
use turbozone_core::{
    ProgramInfo, WindowInfo, WindowState,
};

/// Makes complete snapshots whose handles remain opaque to core grouping.
fn window(handle: u64, path: &str, title: &str) -> (u64, WindowInfo) {
    (handle, WindowInfo {
        title: title.into(),
        state: WindowState::Normal,
        monitor_rect: Rect::new(Point2D::zero(), Size2D::new(1920, 1080)),
        content_rect: Rect::new(Point2D::zero(), Size2D::new(640, 480)),
        program: Rc::new(ProgramInfo {
            path: path.into(),
            name: path.rsplit('/').next().unwrap().into(),
            description: "Tool".into(),
        }),
    })
}

/// Lends fixtures as the handle and observation pairs a snapshot yields.
fn borrowed(windows: &[(u64, WindowInfo)])
 -> impl Iterator<Item = (u64, &WindowInfo)> {
    windows.iter().map(|&(handle, ref info)| (handle, info))
}

#[test]
fn grouping_keeps_only_complete_matches_and_uses_case_insensitive_program_identity() {
    let rules = parse_config(r#"
        [[rules]]
        name = "tool"
        program.name = "TOOL.EXE"
        window.title.starts_with = "Tool"
    "#).unwrap().rules;
    let windows = [
        window(1, "C:/Apps/Tool.exe", "Tool one"),
        window(2, "c:/apps/tool.EXE", "Tool two"),
        window(3, "C:/Apps/Tool.exe", "tool lowercase title"),
        window(4, "C:/Other/Tool.exe", "Tool other installation"),
    ];
    let groups = group_windows(&rules, borrowed(&windows));
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].rule_name, "tool");
    assert_eq!(groups[0].program.path, "C:/Apps/Tool.exe");
    assert_eq!(groups[0].windows.len(), 2);
    assert_eq!(groups[0].windows.iter().map(|window| window.handle)
        .collect::<Vec<_>>(), [1, 2]);
    assert_eq!(groups[1].program.path, "C:/Other/Tool.exe");
}

/// Program identity uses the same ASCII-only folding as program rules: a
/// Unicode-aware fold would merge paths that a rule can tell apart.
#[test]
fn paths_differing_only_in_non_ascii_case_form_separate_groups() {
    let rules = parse_config(r#"
        [[rules]]
        name = "tool"
    "#).unwrap().rules;
    let windows = [
        window(1, "C:/\u{c4}pps/Tool.exe", "Tool one"),
        window(2, "C:/\u{e4}pps/Tool.exe", "Tool two"),
    ];
    let groups = group_windows(&rules, borrowed(&windows));
    assert_eq!(groups.len(), 2);
}

#[test]
fn groups_retain_stable_names_and_source_order_after_rule_reordering() {
    let rules = parse_config(r#"
        [[rules]]
        name = "fallback"
        [[rules]]
        name = "specific"
        priority = 10
        window.title = "Specific"
    "#).unwrap().rules;
    let windows = [
        window(1, "C:/Apps/Tool.exe", "Specific"),
        window(2, "C:/Apps/Tool.exe", "Fallback"),
    ];
    let groups = group_windows(&rules, borrowed(&windows));
    assert_eq!(groups.iter().map(|group| group.rule_name.as_str())
        .collect::<Vec<_>>(), ["fallback", "specific"]);

    let reordered = parse_config(r#"
        [[rules]]
        name = "specific"
        priority = 10
        window.title = "Specific"
        [[rules]]
        name = "fallback"
    "#).unwrap().rules;
    let windows = [
        window(1, "C:/Apps/Tool.exe", "Specific"),
        window(2, "C:/Apps/Tool.exe", "Fallback"),
    ];
    let regrouped = group_windows(&reordered, borrowed(&windows));
    assert_eq!(regrouped.iter().map(|group| group.rule_name.as_str())
        .collect::<Vec<_>>(), ["specific", "fallback"]);
}
