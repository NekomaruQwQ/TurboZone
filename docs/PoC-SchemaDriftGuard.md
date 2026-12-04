# PoC: Schema drift guard and a single schema definition

> **Status:** delayed, not approved. Review item 19.
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

Editors fetch `data/config.schema.json` from the main branch through the `#:schema` directive in
configuration files. Only `turbozone-core`'s explicit `generate_schema` binary rewrites it, and no
test compares the checked-in file with the Rust types. A configuration-type or doc-comment change
without regeneration therefore ships a stale editor contract.

The generator settings, `SchemaSettings::draft2020_12().for_deserialize()` producing the root
schema for `Config`, are written three times:

1. `turbozone-core/src/bin/generate_schema.rs`
2. `turbozone-core/tests/schema.rs`
3. `turbozone-engine/tests/schema_contract.rs`

The engine's `schemars` dev-dependency exists only for the third copy. That test lives in the
engine because it checks schema limits against `parse_config`, and core cannot depend on the
engine.

## Decisions

### 1. Core owns schema derivation

```rust
// turbozone-core
/// The editor-facing JSON Schema for configuration files: Draft 2020-12,
/// describing accepted input rather than serialized output.
pub fn config_schema() -> schemars::Schema
```

This puts a `schemars` type in core's public API. Core already exposes `JsonSchema` derives on its
configuration types, so no new coupling appears.

### 2. Every consumer calls it

1. `generate_schema` keeps its output format: pretty JSON plus a trailing newline.
2. `turbozone-core/tests/schema.rs` and `turbozone-engine/tests/schema_contract.rs` call
   `config_schema()`. The engine test needs only `.as_value()`, so the engine drops its `schemars`
   dev-dependency; `serde_json` stays for `json!` and `config_queries.rs`.

### 3. A drift test in core

```rust
#[test]
fn checked_in_schema_matches_config_types() {
    let checked_in: serde_json::Value = serde_json::from_str(
        include_str!("../../../data/config.schema.json")).unwrap();
    assert_eq!(
        &checked_in, config_schema().as_value(),
        "regenerate with: cargo run --release -p turbozone-core \
         --bin generate_schema --locked");
}
```

It compares JSON values rather than text, because formatting and line endings do not matter to
editors. `include_str!` rebuilds the test whenever the file changes.

## Execution and validation

1. If the checked-in file has already drifted, regenerating it is part of this change, and the diff
   is reported.
2. Temporary negative check: change a doc comment on a configuration field, confirm the test fails
   with the regeneration hint, then revert.
3. Retain the drift test: it guards the stable contract between the Rust types and the published
   schema.
4. Docs: the "Verify" section of `docs/README-Schema.md`, which should say that tests now catch
   drift, and the verification paragraph in the README.
5. Release Clippy with warnings denied and the workspace tests.

## Approval requested for

The `config_schema()` API, its three call sites, removing the engine's `schemars` dev-dependency,
and the retained drift test.
