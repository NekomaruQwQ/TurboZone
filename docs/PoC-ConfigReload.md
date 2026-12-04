# PoC: Reload configuration

> **Status:** Batch 2, not approved. Review item 5.
> Requires [PoC-ConfigDiagnostics.md](PoC-ConfigDiagnostics.md); the toolbar button lives in
> [PoC-Toolbar.md](PoC-Toolbar.md).
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

Rules are loaded once, in `run` in `turbozone/src/main.rs`, so every configuration edit needs a
restart.

## Decisions

```rust
// turbozone-core, Engine<P>
/// Replaces the verified rule set; the next view regroups with it.
fn replace_rules(&mut self, rules: Vec<Rule>);

// turbozone-ui, which gains the workspace `anyhow` dependency
pub type ConfigLoader = Box<dyn FnMut() -> anyhow::Result<ConfigReport>>;
App::new(engine: E, config_issues: Vec<RuleDiagnostic>, reload: ConfigLoader)

// turbozone root: reads, parses, and logs; never creates the file
pub fn reload_config(path: &Path) -> anyhow::Result<ConfigReport>
```

```text
RELOAD button or Ctrl+R (InputState::consume_shortcut)
  Ok(report)  -> engine.replace_rules(report.config.rules)
                 config_issues = report.skipped; reload_error = None
  Err(error)  -> keep the current rules
                 banner "Reload failed: {error:#}" until the next successful reload
```

1. Reload never creates a missing file: a configuration deleted mid-session is an error, not a
   silent reset to zero rules.
2. The root owns the closure, the path, and logging. `App` stays file-agnostic, and the UI crate
   still does not depend on the engine crate.
3. Reload is manual. File watching could later call the same loader through the wake path in
   [PoC-RefreshMechanism.md](PoC-RefreshMechanism.md).

Consequences:

1. Regrouping is immediate, because views derive groups from the rules on demand.
2. Open state survives reloads, because it is keyed by rule name and `program_key`.
3. Actions queued before a reload still run against their handles.
4. The `Engine` contract grows from four methods to five; the README's "Source layout" sentence
   changes with it.

## Execution and validation

1. Retain: a root test showing that reloading a missing file fails and creates nothing, the
   filesystem contract that distinguishes reload from startup.
2. Manual:
   1. Edit the configuration and press Ctrl+R: the groups change.
   2. Break the TOML and press Ctrl+R: the banner appears and the old groups stay.
   3. Delete the file and reload: the banner appears and nothing is created.
3. Docs: README startup and UI sections, and "Source layout".
4. Release Clippy with warnings denied and the workspace tests.

## Approval requested for

`Engine::replace_rules`, the loader closure owned by the root, the non-creating reload, the error
banner, the Ctrl+R shortcut, and the retained test.
