//! Thin wrapper around the Win32 DPI awareness API.

use windows::core::Result;
use windows::Win32::UI::HiDpi::*;

/// Declare per-monitor DPI awareness v2 for the current process.
///
/// **Must be called before any Win32 window, geometry, or display API
/// to take effect.**
pub fn set_dpi_awareness_per_monitor_v2() -> Result<()> {
    // SAFETY: Called once at startup, before any window/geometry API usage.
    unsafe {
        SetProcessDpiAwarenessContext(
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
    }
}
