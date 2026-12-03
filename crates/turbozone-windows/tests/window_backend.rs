//! Public-contract tests for Windows snapshot filtering, resize actions, and
//! handle display.
//!
//! These cover native behavior that cannot be derived from the code alone:
//! which windows the relevance filter keeps, the program-description fallback,
//! integer-center preservation for odd client sizes, preserved native error
//! causes, and the escaped Display identity used by single-line diagnostics.
//! Every test mutates only fixture-owned windows.

use euclid::default::Size2D;
use turbozone_core::{Platform as _, WindowAction, WindowInfo};
use turbozone_windows::{Platform, Handle, PlatformError};
use windows::Win32::Foundation::{E_INVALIDARG, HWND};

#[path = "support/test_window.rs"]
mod test_window;
use test_window::TestWindow;

#[test]
fn snapshot_uses_program_name_when_executable_has_no_description() {
    let window = TestWindow::visible_offscreen();
    let captured = capture(&window);

    assert_eq!(captured.program.description, captured.program.name);
}

/// Relevance is observed through enumeration; only the fixture's title is
/// changed.
#[test]
fn snapshot_excludes_empty_titles_and_recovers_when_the_title_returns() {
    let window = TestWindow::visible_offscreen();
    let mut backend = Platform::default();
    assert!(
        backend.snapshot().unwrap().iter()
            .any(|&(handle, _)| handle == window.handle()));
    // SAFETY: The fixture owns this window on the calling thread.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
            window.handle().0, &windows::core::HSTRING::new())
    }.unwrap();
    assert!(
        !backend.snapshot().unwrap().iter()
            .any(|&(handle, _)| handle == window.handle()));
    // SAFETY: The same live fixture is restored without touching other
    // desktop windows.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
            window.handle().0, &windows::core::HSTRING::from(window.title()))
    }.unwrap();
    assert!(
        backend.snapshot().unwrap().iter()
            .any(|&(handle, _)| handle == window.handle()));
}

#[test]
fn snapshot_retains_a_non_shell_window_named_program_manager() {
    let window = TestWindow::visible_offscreen();
    // SAFETY: Only the fixture-owned window is renamed on its creating thread.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
            window.handle().0, &windows::core::HSTRING::from("Program Manager"))
    }.unwrap();
    let captured = capture(&window);
    assert_eq!(captured.title, "Program Manager");
    assert!(!captured.program.name.eq_ignore_ascii_case("explorer.exe"));
}

#[test]
fn resize_action_preserves_integer_center_and_sets_exact_client_size() {
    let window = TestWindow::hidden();
    let before = window.content_rect();
    let target = Size2D::new(641, 481);

    Platform::default()
        .perform(window.handle(), WindowAction::Resize(target))
        .unwrap();
    let resized = window.content_rect();

    assert_eq!((resized.center(), resized.size), (before.center(), target));
}

#[test]
fn oversized_resize_retains_the_native_invalid_argument_error() {
    let window = TestWindow::hidden();
    let error = Platform::default()
        .perform(
            window.handle(),
            WindowAction::Resize(Size2D::new(i32::MAX, 100)))
        .unwrap_err();

    assert_eq!(
        error.downcast_ref::<PlatformError>().unwrap().code(),
        E_INVALIDARG);
}

#[test]
fn handle_display_uses_current_title_and_falls_back_to_native_identity() {
    let window = TestWindow::hidden();
    let prefix = format!("0x{:X}", window.handle().value());
    assert_eq!(
        window.handle().to_string(),
        format!("{prefix} (\"{}\")", window.title()));
    // SAFETY: Only the fixture-owned window is modified, on its creating
    // thread.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
            window.handle().0, &windows::core::HSTRING::new())
    }.unwrap();
    assert_eq!(window.handle().to_string(), prefix);
    assert_eq!(Handle(HWND::default()).to_string(), "0x0");
}

#[test]
fn handle_display_escapes_control_characters_without_losing_unicode() {
    let window = TestWindow::hidden();
    let title = windows::core::HSTRING::from(
        "Editor \"quoted\"\n\u{5de5}\u{5177}");
    // SAFETY: Only the fixture-owned window is modified, on its creating
    // thread.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
            window.handle().0, &title)
    }.unwrap();
    let description = window.handle().to_string();
    let prefix = format!("0x{:X}", window.handle().value());
    assert_eq!(
        description.strip_prefix(&prefix).unwrap(),
        " (\"Editor \\\"quoted\\\"\\n\u{5de5}\u{5177}\")");
}

/// Inspect the fixture failure explicitly; unrelated desktop windows may fail
/// normally.
fn capture(window: &TestWindow) -> WindowInfo<Handle<HWND>> {
    let snapshot = Platform::default().snapshot().unwrap();
    let (handle, result) = snapshot.into_iter()
        .find(|&(handle, _)| handle == window.handle())
        .expect("snapshot must retain the fixture window");
    let captured = result.expect("fixture capture failed");
    assert_eq!(
        handle,
        captured.handle,
        "successful tuple and window identities agree");
    captured
}
