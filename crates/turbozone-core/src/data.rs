use std::rc::Rc;
use euclid::default::Rect;
use euclid::default::Size2D;
use smol_str::SmolStr;

/// The current visual state of a native window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[derive(Default)]
pub enum WindowState {
    #[default]
    Normal,
    Maximized,
    Minimized,
}

/// One native side effect accepted from a rendered snapshot.
///
/// Actions describe an operation independently of its target. The engine
/// queues each operation with a target handle, preserving ordering and
/// per-target failures.
///
/// The enum is deliberately exhaustive: every backend lives in this
/// workspace, so a new variant fails to compile until each backend handles
/// it, instead of failing at runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    /// Centers the live or restored client area in its current monitor
    /// work area.
    Center,
    /// Sets the client area to an exact physical size in pixels.
    Resize(Size2D<i32>),
}

/// Distinguishes rule permission from whether an observed target already
/// satisfies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowActionState {
    /// The rule does not permit this action.
    Disabled,
    /// The action is permitted and at least one observed target does not
    /// satisfy it.
    Enabled,
    /// Every observed target already satisfies the permitted action.
    Satisfied,
}

/// A complete immutable native observation used by classification and
/// rendering.
///
/// The observation carries no platform identity. Snapshots and views pair it
/// with its handle, so each window's identity is stored exactly once and
/// matching stays independent of the platform.
#[derive(Debug, Clone)]
pub struct WindowInfo {
    /// The title of the window, or an empty string if the window has no title
    /// or the title could not be obtained.
    pub title: SmolStr,

    /// The current normal, maximized, or minimized state.
    pub state: WindowState,

    /// Current monitor work area in physical screen coordinates, excluding
    /// taskbars.
    pub monitor_rect: Rect<i32>,

    /// Controllable client-area rectangle in physical screen coordinates.
    /// Minimized/maximized windows use their restored geometry.
    pub content_rect: Rect<i32>,

    /// Program details of the executable owning the window.
    ///
    /// [`Rc`] is here used to allow sharing between multiple windows of
    /// the same program. Exact sharing behavior depends on the platform
    /// [`Platform`](crate::Platform).
    ///
    /// Encountering invalid utf-8 strings in any of the fields is considered
    /// an error and will be reported as a failure to capture this window.
    pub program: Rc<ProgramInfo>,
}

impl WindowInfo {
    pub fn is_centered(&self) -> bool {
        self.content_rect.center() == self.monitor_rect.center()
    }
}

/// Information about a program executable owning one or more windows.
#[derive(Debug, Clone)]
pub struct ProgramInfo {
    /// Platform-provided path to the program executable, normalized to use
    /// forward slashes.
    pub path: SmolStr,
    /// Platform-provided filename of the program executable.
    pub name: SmolStr,
    /// Platform-provided description of the program executable, or an empty
    /// string if not available.
    pub description: SmolStr,
}
