# PoC: Typed coordinate spaces in the Windows backend

> **Status:** Batch 2, not approved. Review item 16.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

The Windows backend mixes two coordinate spaces, separated only by comments:

1. **Screen:** `GetWindowRect`, `ClientToScreen`, and `MONITORINFO::rcWork`.
2. **Workspace:** `WINDOWPLACEMENT::rcNormalPosition`, relative to the monitor work area for
   ordinary top-level windows and in screen coordinates for tool windows (`WS_EX_TOOLWINDOW`).

Today `window::get_restored_content_rect(outer: RECT, frame: RECT, offset: Vector2D<i32>)` changes
space through its offset argument; `resize_restored_window` passes `Vector2D::zero()` to stay in
workspace space; and `center_window` applies a screen-space delta to placement coordinates, with a
comment noting that translations are identical in both spaces. A wrong offset or a missing
conversion type-checks.

End state: euclid unit markers make every conversion explicit. Core keeps `euclid::default`, so
the engine and UI are unaffected.

## Decisions

```rust
/// Physical screen coordinates (GetWindowRect, ClientToScreen, rcWork).
pub enum Screen {}
/// WINDOWPLACEMENT coordinates: work-area-relative for ordinary top-level
/// windows, screen coordinates for tool windows.
pub enum Workspace {}

native::get_window_rect(hwnd)    -> Result<Rect<i32, Screen>>
native::get_content_rect(hwnd)   -> Result<Rect<i32, Screen>>
native::get_placement_offset(..) -> Result<Translation2D<i32, Workspace, Screen>>
window::restored_client_rect<U>(outer: Rect<i32, U>, frame: RECT)
                                 -> Result<Rect<i32, U>>   // unit-preserving
```

1. Callers that need screen space apply `to_screen.transform_rect(&rect)`;
   `Translation2D::transform_rect` and `cast_unit` exist in euclid 0.22.14.
2. In `center_window`, the space independence of translations becomes one commented
   `delta.cast_unit::<Workspace>()`.
3. `Convert` becomes `impl<U> Convert<Rect<i32, U>> for RECT` and the reverse, with the unit
   annotated at each call site.
4. Frame insets from `AdjustWindowRectExForDpi` stay `RECT`: they are offsets, not positions.
5. Sizes carry no position, so `resize_rect` and `checked_size_sum` either become generic over the
   unit or keep untyped sizes.
6. `capture_window` calls `.to_untyped()` once, at the boundary to core's `WindowInfo`.

Non-goal: typing core's `WindowInfo`, which would push units into the engine and UI.

## Execution and validation

1. The existing backend tests, including odd-size resize centering.
2. Manual, needs a person: center and resize maximized and minimized windows on a monitor whose
   taskbar is on the left or top, where the workspace offset is nonzero.
3. No retained tests: the change is type-level.
4. Release Clippy with warnings denied and the workspace tests.

## Approval requested for

The unit markers, the typed signatures, and the single untyped boundary.
