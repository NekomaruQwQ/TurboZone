# PoC: Auto-apply and hotkey

> **Status:** delayed; product direction at the discussion stage, not an approvable design yet.
> Review item 23.
> Depends on [PoC-RefreshMechanism.md](PoC-RefreshMechanism.md) for latency and on
> [PoC-ResizableWindows.md](PoC-ResizableWindows.md) so that non-resizable windows are never
> resized automatically.
> Written against change `mtpkkvtn`.

## Summary

TurboZone is rule-driven, but every action still takes a click. Two extensions would let rules act
on their own:

1. **Auto-apply:** a rule opts in to applying its primary actions once, when a window first
   matches it.
2. **Hotkey:** a global shortcut applies the primary actions of the rule matching the foreground
   window.

## Sketch

Everything below is illustrative, not a proposed contract.

```toml
[[rules]]
name = "vscode"
program.name = "Code.exe"
resize = [2880, 1800]
auto = true      # apply primary actions once per window
```

Primary actions follow the "Apply all" semantics in [PoC-Toolbar.md](PoC-Toolbar.md): resize to
the primary target if one exists and is unsatisfied, then center if centering is enabled and
unsatisfied.

Engine: remember the `(handle, rule name)` pairs already applied and forget a handle once it leaves
the snapshot. After each update, queue primary actions for successful windows whose winning rule
has `auto` and whose pair is not remembered, then record the pair. Later user changes are never
undone.

Hotkey: `RegisterHotKey` delivers `WM_HOTKEY` to a window procedure. winit does not expose one, so
this needs either subclassing the eframe window or a backend-owned message-only window on the UI
thread. The handler queues primary actions for `GetForegroundWindow()` when it matches a rule.

## Open questions

1. Startup: apply to windows already open, or only to windows that appear afterwards?
2. Should an action be applied again when a window's winning rule changes, for example after
   crossing a `window.min` bound or changing its title?
3. Apps that restore their own saved geometry right after showing would undo an immediate
   auto-apply. Is a settle delay needed, such as applying once geometry is stable for a few
   updates?
4. A newly opened window is visible at its own position before it moves; faster refresh shortens
   this but cannot remove it.
5. Hotkey choice and where to configure it: `Config` has only `rules` today.
6. Auto-apply failures would only be logged, as action failures are today, with no persistent UI
   state.

## Contract impact once designed

1. Configuration: a new `Rule` field, with schema regeneration, verification, and updates to
   `docs/config.d.ts`, `docs/README-Schema.md`, and the README.
2. Engine: per-handle applied state. Pending actions aside, this would be the first engine state
   that persists across updates beyond the snapshot itself.
3. Backend: hotkey registration and its message handling.
