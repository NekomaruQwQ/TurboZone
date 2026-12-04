# PoC: Trim `PlatformImpl` derives

> **Status:** delayed, not approved. Review item 15.4.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

`turbozone_windows::PlatformImpl` is declared with `#[derive(Debug, Clone)]`, `#[derive(Default)]`,
and `#[non_exhaustive]`, and has only private fields (`next_seq`, `program_cache`).

1. `#[non_exhaustive]` has no effect: private fields already prevent struct-literal construction
   and exhaustive destructuring outside the crate.
2. `Clone` produces an independent backend with a copied program cache and sequence counter.
   Nothing in the workspace clones it, and two diverging copies of one native service would be a
   bug rather than a feature.

## Decision

Remove `Clone` and `#[non_exhaustive]`; keep `Debug` and `Default`.

Uncertainty: the reason for `#[non_exhaustive]` was not recorded. If it signals intent, such as
future public configuration fields, keep it and drop only `Clone`.

[PoC-ResizableWindows.md](PoC-ResizableWindows.md) option 1 adds a private field; it is unaffected
by this change.

## Execution and validation

Release Clippy with warnings denied and the workspace tests. No tests or docs change.

## Approval requested for

Removing `Clone` and `#[non_exhaustive]` from `PlatformImpl`.
