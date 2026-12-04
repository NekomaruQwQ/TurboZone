# PoC: Resizable-window detection and own-window exclusion

> **Status:** delayed, needs a decision between options 1 and 2. Review item 14, generalized.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

Two problems share one native signal:

1. TurboZone lists its own window. A broad rule offers to center and resize it, although its
   viewport locks the width at 450 logical pixels.
2. Windows that do not accept arbitrary sizes, such as fixed-size dialogs, overlays, windowed
   games, and size-constrained tool windows, are offered resize controls. Resizing them is clamped
   or breaks their layout.

The signal is the window style (`GWL_STYLE`). A read-only probe of the development desktop
(2026-12-03) reported:

| Windows | `WS_THICKFRAME` | `WS_MAXIMIZEBOX` | `WS_SYSMENU` |
| --- | --- | --- | --- |
| Edge, Telegram (Qt), Steam (SDL), Windows Terminal, a Store app (`ApplicationFrameWindow`), Task Manager, Zotero, Explorer | Y | Y | Y |
| VS Code, Notion, Typora (Electron) | Y | Y | - |
| spokenly, NVIDIA Overlay (caption-less tool windows) | - | - | - |
| TurboZone (winit maps resizable to `WS_SIZEBOX` and a disabled maximize button to no `WS_MAXIMIZEBOX`) | Y | - | Y |

Conclusions:

1. Read the bits, not the visible button. Win32 draws the maximize button only with `WS_SYSMENU`,
   which Electron clears while drawing its own caption buttons.
2. Self-drawn title bars (Chromium, Electron, Qt, SDL, Store apps, Terminal) keep honest bits.
3. "Accepts arbitrary sizes" means `WS_THICKFRAME && WS_MAXIMIZEBOX`. Either bit alone misclassifies
   size-constrained windows: TurboZone has a sizing border but no maximize box, and the common game
   pattern `WS_OVERLAPPEDWINDOW & ~WS_THICKFRAME` keeps the maximize box on a fixed-size window (a
   known pattern, not observed on the development desktop).
4. Limits enforced only through `WM_GETMINMAXINFO` remain invisible; resize stays fallible, as the
   README already documents.

## Decision needed: what a non-resizable window does

### Option 1 (recommended): disable resize, keep the window

```rust
// turbozone-core, WindowInfo
/// The window accepts arbitrary client sizes: the platform reports it as
/// both user-resizable and maximizable.
pub resizable: bool,

// turbozone-core, ResizeState
/// The rule permits resizing, but no selected window accepts arbitrary
/// sizes.
Unsupported,
```

1. Engine `action_availability`: a window whose rule permits resizing but which is not resizable
   gets `Unsupported`. A group evaluates resize availability and satisfaction over its resizable
   members only, and is `Unsupported` when it has none.
2. UI: group resize commands target only members whose own resize availability is not
   `Unsupported` (today group commands target every rendered member). `NOT RESIZABLE` replaces the
   resize controls.
3. Backend: `capture_window` reads `GWL_STYLE` through a `native` query built on the existing
   private `get_window_style`. A failed style query fails the capture like the other required
   queries.
4. Move and center are unaffected: centering a fixed-size dialog or windowed game is legitimate.
5. TurboZone still lists itself, with resize unsupported and center available. The opt-in
   exclusion below removes it.

### Option 2: drop non-resizable windows from snapshots

1. A backend relevance filter only; no core, engine, or UI change.
2. Excludes TurboZone automatically, because it has no maximize box, so it absorbs own-window
   exclusion.
3. The existing fixtures use `WS_OVERLAPPEDWINDOW` and remain included.
4. Cost: a rule targeting a fixed-size window, such as `move = true` for a windowed game, silently
   matches nothing and nothing explains why. Configuration stops being the source of truth for
   what is listed.

### Own-window exclusion (opt-in), with option 1

```rust
impl PlatformImpl {
    /// A backend whose snapshots omit every window owned by the calling
    /// process, such as TurboZone's own UI. `Default` keeps them, which
    /// in-process test fixtures rely on.
    pub fn excluding_own_windows() -> Self
}
```

1. A private `exclude_own_windows: bool`. At snapshot time, before reading the title or capturing,
   a window whose `native::get_process_id` equals `std::process::id()` is skipped.
2. If the process-ID query fails, the window is kept, and its capture reports the failure.
3. Skipped windows are not captured, so TurboZone's own program-cache entry is not refreshed; it is
   never displayed.
4. The root uses `Platform::excluding_own_windows()` instead of `Platform::default()` in `main.rs`.
5. Rejected: exclusion by the eframe window's handle, which needs window-handle plumbing from eframe
   into the root and misses TurboZone's other windows, such as the fatal error box.

## Execution and validation

1. Test support: `TestWindow` gains a style choice, including a fixed-size variant without
   `WS_THICKFRAME`.
2. Retain:
   1. Backend: a fixed-size fixture is not resizable (option 1) or is omitted (option 2), while a
      `WS_OVERLAPPEDWINDOW` fixture is resizable or included.
   2. Engine (option 1): a group with mixed members reports availability over its resizable
      members and is `Unsupported` without any.
   3. Backend (exclusion): `excluding_own_windows()` omits a fixture window that `default()`
      includes.
3. Docs: README "Window geometry and snapshots" (relevance filters), "Actions and resize modes",
   "Classification and UI", and "Source layout".
4. Release Clippy with warnings denied and the workspace tests.
5. Manual: with a broad rule, TurboZone and caption-less overlays behave as the chosen option
   says, and VS Code stays resizable.

## Approval requested for

The chosen option and its contracts, the own-window constructor (option 1), and the retained
tests.
