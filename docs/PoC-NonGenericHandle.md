# PoC: Non-generic `Handle`

> **Status:** delayed, not approved. Review item 15.3.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

`turbozone-windows/src/handle.rs` defines `HandleTrait`, implemented for `HWND` and `HMONITOR`,
and a generic `Handle<T: HandleTrait>(pub T)` that adds address-based `Hash`, because windows-rs
handle types derive `Eq` but not `Hash`. `Display` exists only for `Handle<HWND>`.

The parameter has two uses:

1. `Handle<HWND>` is `PlatformImpl`'s `Platform::Window`, the identity shared with the engine and
   UI.
2. `Handle<HMONITOR>` is only the key of the snapshot-local `MonitorCache` in `platform.rs`.

A trait and a type parameter exist so that one private cache can hash a monitor handle.

End state: `Handle` wraps `HWND` only, and the monitor cache keys on the monitor handle's address.

## Decisions

```rust
/// Native top-level window identity for snapshots, actions, and UI keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle(pub HWND);

impl Handle {
    /// Returns the native identity for UI keys and diagnostics, without
    /// dereferencing it.
    pub fn value(self) -> usize { self.0.0.addr() }
}
// Hash (via value) and Display stay as they are today.

// platform.rs: keyed by the HMONITOR address within one snapshot
type MonitorCache = HashMap<usize, PlatformResult<MONITORINFO>>;
```

1. `HandleTrait` is removed.
2. Public API: `turbozone_windows::Handle<HWND>` becomes `Handle`.
3. Alternative: keep the generic type. It loses because no second identity type is planned, and
   the parameter exists only for a private cache key.

## Mechanical changes

`Handle<HWND>` becomes `Handle` in `platform.rs` (`type Window`), `window.rs` (`center_window`,
`resize_window`), and `tests/support/test_window.rs`. The monitor cache key `Handle(monitor_handle)`
becomes `monitor_handle.0.addr()`. Building all targets catches any missed site.

## Execution and validation

1. Release Clippy with warnings denied and the workspace tests. The existing backend tests cover
   handle identity and `Display`.
2. No new tests: the change is type-level.
3. Docs: README "Window geometry and snapshots" mentions the concrete `Handle<HWND>`.

## Approval requested for

The non-generic `Handle` and the address-keyed monitor cache.
