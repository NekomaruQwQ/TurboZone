# PoC: Skip actions on hung windows

> **Status:** delayed, not approved. Review item 13.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

Actions run on the UI thread: `EngineImpl::update` drains the queue through
`PlatformImpl::perform`. Its mutations, `SetWindowPos` (`native::set_window_position`,
`native::resize_client`) and `SetWindowPlacement` (`native::set_window_placement`), send messages
synchronously to the target window's thread. A hung target therefore freezes TurboZone until it
recovers.

The snapshot path is not exposed in the same way: per the Win32 documentation, `GetWindowTextW`
messages only windows owned by the calling process, and the remaining capture queries read styles,
placement, DWM attributes, and process data without waiting on the target's message loop.

End state: `perform` refuses a target that Windows reports as hung, returning an error through the
engine's existing action-failure logging, and attempts no mutation.

## Decision

```rust
// turbozone-windows/src/native.rs
/// Whether Windows currently considers the window's thread unresponsive
/// (no message processing for about five seconds).
pub fn is_hung(hwnd: HWND) -> bool          // IsHungAppWindow

// PlatformImpl::perform, before dispatching the action
if native::is_hung(target.0) {
    return Err(anyhow!("window {target} is not responding"));
}
```

1. `IsHungAppWindow` is under the already-enabled `Win32_UI_WindowsAndMessaging` feature.
2. The `Platform::perform` contract is unchanged: it is already fallible, and failures are already
   logged per action without aborting the rest of the batch.
3. The message names the target through `Handle`'s `Display`, which reads the title without
   messaging another process.
4. Limits: Windows reports a hang only after about five seconds without message processing, and a
   window that hangs between the check and the mutation still blocks. This is a mitigation, not a
   guarantee.

## Alternatives

1. `SWP_ASYNCWINDOWPOS`: avoids blocking only for `SetWindowPos`; `SetWindowPlacement` has no
   asynchronous form, and the snapshot taken right after the actions would observe pre-action
   geometry. Withdrawn.
2. Actions on a worker thread: never freezes the UI, but moves pending-action ownership and HWND use
   across threads. Disproportionate unless hangs turn out to be common.
3. Reporting responsiveness in `WindowInfo` so the UI disables controls: a core contract change,
   worthwhile only if users meet hung targets often.

## Execution and validation

1. Temporary test: a fixture window on a thread that stops pumping messages for more than five
   seconds; `perform` returns the error promptly. Not retained, because of its runtime.
2. Release Clippy with warnings denied and the workspace tests.
3. No README contract changes beyond mentioning the pre-check in "Native paths and actions".

## Approval requested for

`native::is_hung`, the pre-check in `perform`, and its error message.
