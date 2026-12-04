# PoC: Toolbar with Reload and Apply all

> **Status:** Batch 2, not approved. Review item 10.
> `RELOAD` requires [PoC-ConfigReload.md](PoC-ConfigReload.md); `APPLY ALL` can ship on its own.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

The UI is a single scroll area of groups with no global actions. Bringing every matched window to
its rule's primary state takes one click per group, and reloading the configuration needs a
restart.

## Decisions

1. **Layout:** `Panel::top("toolbar")` from egui 0.37, shown before the `CentralPanel` in
   `eframe::App::ui`, holds `RELOAD` and `APPLY ALL`. The reload error banner from
   [PoC-ConfigReload.md](PoC-ConfigReload.md) sits directly beneath it.
2. **APPLY ALL**, for every member window, based on that window's own availability:
   1. If a primary resize target exists and is unsatisfied, queue `Resize(primary.size)`.
   2. If center is `Enabled`, queue `Center`.

   Resizing comes first, so centering uses the final size even if the target app clamps the
   resize. Selector-only windows get only `Center`. Everything is queued as one batch in view
   order. The button is disabled when nothing would change. There is no confirmation, because the
   result equals clicking every group's buttons.
3. With [PoC-ResizableWindows.md](PoC-ResizableWindows.md) option 1, windows whose resize is
   `Unsupported` get no resize from `APPLY ALL` automatically.

Withdrawn: a status line ("rules, windows, refreshed N s ago"). Once polling is fixed, the refresh
age is always under a third of a second, and configuration problems get their own section.

## Execution and validation

1. Manual: with mixed groups, `APPLY ALL` leaves every window satisfied and the button disabled.
2. No retained tests: UI wiring is validated with temporary scaffolding under
   `docs/README-Testing.md`.
3. Docs: README "Classification and UI".
4. Release Clippy with warnings denied and the workspace tests.

## Approval requested for

The toolbar layout and the `APPLY ALL` semantics.
