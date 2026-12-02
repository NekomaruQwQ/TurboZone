# TOML editor support

`turbozone_core::Config` derives its JSON Schema from Rust types, Serde attributes, and Rust doc
comments. These supply field names, optionality, alternatives, and hover text. The TypeScript
declarations in this directory are illustrative, not generator input.

## Config source

The executable reads `-c`/`--config <PATH>`, else the `TURBOZONE_CONFIG` environment
variable, else `TurboZone.toml` beside the executable. Relative override paths resolve against
the working directory; the default does not depend on it. A bare `cargo run` therefore uses
`target/release/TurboZone.toml`; during development, name a config explicitly:

```sh
cargo run --release -p turbozone -- --config data/config.toml
```

Parent directories must already exist, and the app creates only the config file itself when it
is missing. Existing files, including the sample, are never rewritten.

Startup never generates or updates schemas. Maintainers regenerate the checked-in canonical schema
explicitly from the repository root:

```sh
cargo run --release -p turbozone-core --bin generate_schema --locked
```

## Use in an editor

1. Enable a TOML language server with JSON Schema support, such as
   [Tombi](https://tombi-toml.github.io/tombi/docs/json-schema/) or
   [Taplo / Even Better TOML](https://taplo.tamasfe.dev/configuration/using-schemas.html).
2. A newly created config contains only its schema directive and is a valid empty configuration:

   ```toml
   #:schema https://raw.githubusercontent.com/NekomaruQwQ/TurboZone/refs/heads/main/data/config.schema.json
   ```

3. Existing configs are never rewritten automatically. To enable schema support, add or update
   the directive yourself, then add rules as needed:

   ```toml
   #:schema https://raw.githubusercontent.com/NekomaruQwQ/TurboZone/refs/heads/main/data/config.schema.json

   [[rules]]
   name = "vscode.main"
   move = true
   program.name = "Code.exe"
   resize.exact = [1440, 900]
   ```

The [sample configuration](../data/config.toml) references the canonical schema on the main
branch. Editor validation therefore requires access to that URL. Do not add a `$schema` TOML key:
unknown top-level fields are fatal; `#:schema` is a comment understood by the editor.

For an editor check, request completion inside `[[rules]]`, hover `move`, and try an unknown key
or `resize.exact = [0, 900]`. An exact resize cannot be combined with selector fields such as
`min` or `default`. Runtime errors appear in the terminal rather than an in-app diagnostics UI.

## Schema and parser boundaries

The schema uses JSON Schema Draft 2020-12 with `$defs` internal references, without additional downloads.
It describes input structure, defaults, renamed keys, untagged alternatives, and rejected unknown
fields. Sizes use `euclid::default::Size2D<i32>`, serialized by euclid’s Serde support as
`[width, height]` in physical pixels. Schemars field overrides describe the wire type as
`[i32; 2]` (optional where appropriate), preserving fixed array length and per-element
integer limits from `1` through `16,384`.
Optional Rust fields can include JSON `null` in the schema; TOML has no null, so omit them instead.

`turbozone_engine::config_parser::parse_config()` rejects the complete configuration only for
invalid TOML or invalid top-level structure. Each rule is then deserialized and verified on its own;
an invalid rule is logged and skipped while valid rules keep their relative order. Empty config is
valid, and so is a config whose rules were all skipped.

The verifier checks rule-name grammar, duplicates, nonempty partial patterns, forward slashes
in program paths, dimensions from `1` through `16,384`, `min <= max`, and defaults within resize
bounds. It performs no I/O; each failure is logged at error level without TOML source excerpts.
Parsing returns authored `Config` values, and `verify_config(Config) -> Config` applies the same
semantic checks to other values. Editor checks do not replace runtime validation; in particular,
the schema does not check the name grammar, duplicate names, or cross-field bounds.

Resize bounds apply inclusively to both defaults and menu choices. A default outside those bounds,
like an invalid dimension or inverted bounds, rejects its rule.

## Verify

```sh
cargo run --release -p turbozone-core --bin generate_schema --locked
cargo test --release --workspace --all-features --locked
cargo clippy --release --workspace --all-targets --all-features --locked -- -D warnings
```

The explicit generator binary rewrites `data/config.schema.json`; the remaining tests compare schema
semantics with serialization and runtime behavior and verify that startup leaves existing config
and sibling files untouched. Schemars updates can alter the generated output, so review schema
behavior when updating the lockfile.
