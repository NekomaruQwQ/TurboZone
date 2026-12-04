# PoC: Precise errors for untagged configuration enums

> **Status:** delayed, not approved. Review item 18.
> Depends on [PoC-SchemaDriftGuard.md](PoC-SchemaDriftGuard.md), which proves the schema stays
> unchanged.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

`ResizeOptions` and `Pattern` in `turbozone-core/src/config.rs` derive `Deserialize` with
`#[serde(untagged)]`. Serde tries each variant and, when none matches, discards every variant's
error. Verified on 2026-12-03 with toml 1.2.3, through the same `toml::Value` to `Rule` path that
`parse_config` uses:

| Rule body | Reported reason |
| --- | --- |
| `resize = { exact = [1440, 900], min = [960, 540] }` | data did not match any variant of untagged enum ResizeOptions in `resize` |
| `resize = { defualt = [1440, 900] }` | same |
| `resize = [1440]` | same |
| `resize = [1440, 900, 1]` | same |
| `resize = "yes"` | same |
| `program.name = { start_with = "Code" }` | data did not match any variant of untagged enum Pattern in `program.name` |
| `mvoe = true` (an ordinary field, for contrast) | unknown field `mvoe`, expected one of `name`, `priority`, `program`, `window`, `move`, `resize` |

Users see `skipping rules[3] "edge": data did not match any variant...` with no hint about which
key or component is wrong. This matters more once rule diagnostics appear in the UI
([PoC-ConfigDiagnostics.md](PoC-ConfigDiagnostics.md)).

End state: deserialization dispatches on the value's shape, then deserializes that shape strictly,
so errors name the offending key or component.

## Decisions

### 1. Hand-dispatched `Deserialize`; `Serialize` and `JsonSchema` stay derived

Keep `#[derive(Serialize, JsonSchema)]` with the existing `#[serde(untagged)]` and
`deny_unknown_fields` attributes: Schemars reads them, and the generated schema must not change.
The `Serialize` derive keeps the `serde` helper attributes valid. Replace only
`#[derive(Deserialize)]`:

```text
ResizeOptions
    boolean       -> Boolean
    array         -> SelectorDefault, exactly two integers
    table         -> private ResizeTable { exact, default, min, max } with deny_unknown_fields
                       exact with any of default/min/max
                                     -> "`exact` cannot be combined with `default`, `min`, or `max`"
                       exact alone   -> Exact
                       otherwise     -> Selector
    other         -> "expected a boolean, a [width, height] array, or a table"

Pattern
    string        -> Exact
    table         -> Partial with deny_unknown_fields
    other         -> "expected a string or a table"
```

Each failure then carries serde's precise message, such as "unknown field `defualt`, expected one
of `exact`, `default`, `min`, `max`".

### 2. Array forms keep exactly two components

`parse_config` deserializes each rule from a complete `toml::Value` because the streaming TOML
deserializer accepts trailing elements in fixed-size arrays. The hand-written array arm must reject
extra elements itself, for example by requiring that a further `next_element::<IgnoredAny>()` is
`None`. The existing fixed-array tests in `turbozone-engine/tests/verification.rs` guard this
invariant.

### 3. Mechanism: hand-written visitors or `serde-untagged`

1. Hand-written `Visitor`s (`visit_bool`, `visit_seq`, `visit_map`, `visit_str`): no dependency,
   about 40 lines per type.
2. `serde-untagged` (dtolnay) provides a builder for exactly this pattern
   (`UntaggedEnumVisitor::new().bool(..).seq(..).map(..)`) with less boilerplate. It is a new
   dependency, absent from the local cargo cache; verify its current version, API, and maintenance
   before choosing it.

Lean: hand-written visitors for two types, unless the dependency review is clean and the size
difference is material.

## Execution and validation

1. Regenerating the schema must produce no diff; the drift test from
   [PoC-SchemaDriftGuard.md](PoC-SchemaDriftGuard.md) enforces it.
2. Existing suites: `verification.rs` (resize-form table, mixed-form rejection, fixed-array quirk),
   core `config_queries.rs` (variant mapping), and `schema_contract.rs`.
3. Temporary: the cases in the table above, checked against the new messages.
4. Retain: one engine test showing that a typo in a resize key and a typo in a pattern key produce
   skip reasons naming the key. That diagnostic contract is the reason for the change.
5. Release Clippy with warnings denied and the workspace tests.

## Approval requested for

Shape dispatch with strict per-shape deserialization, the error wording above, the two-component
invariant, the mechanism choice, and the retained test.
