# PoC: Configuration diagnostics as data

> **Status:** Batch 2, not approved. Review item 4.
> Prerequisite for [PoC-ConfigReload.md](PoC-ConfigReload.md).
> Written against change `mtpkkvtn`; re-verify every reference before requesting approval.

## Summary

`turbozone_engine::config_parser::parse_config(&str) -> Option<Config>` logs document errors and
each skipped rule itself (`skip_rule` calls `log::error!`), and `verify_config(Config) -> Config`
does the same. The root's `load_config` returns only the valid rules. A skipped rule therefore
vanishes from the UI without explanation, although the UI deliberately shows snapshot errors even
when logging is off. Document-level errors reach the user through the fatal error path in
`main.rs`; rule-level ones only reach the log.

## Decisions

```rust
// turbozone-core: produced by the engine, logged by the root, shown by the UI
pub struct ConfigReport {
    /// Valid rules in source order.
    pub config: Config,
    pub skipped: Vec<RuleDiagnostic>,
}

pub struct RuleDiagnostic {
    /// Position in the authored `rules` array.
    pub index: usize,
    pub name: Option<SmolStr>,
    pub reason: SmolStr,
}

impl fmt::Display for RuleDiagnostic    // rules[3] "edge.chatgpt": <reason>

// turbozone-engine::config_parser, which no longer logs
pub fn parse_config(source: &str) -> anyhow::Result<ConfigReport>
pub fn verify_config(config: Config) -> ConfigReport

// turbozone root
pub fn load_config(path: &Path) -> anyhow::Result<ConfigReport>

// turbozone-ui
App::new(engine: E, config_issues: Vec<RuleDiagnostic>)
```

```text
parse_config -- Ok(report) --> root: log::error!("skipping {diagnostic}") for each,
                               log::info!("loaded N rules")
                           --> App::new(EngineImpl::new(rules, platform), report.skipped)
                           --> UI: "Config issues (N)" above the groups
parse_config -- Err(error) --> root: fatal error path (log, error box when applicable),
                               exit 1 before the UI opens
```

1. Invariants: document errors still strip TOML source excerpts (`set_input(None)`); log lines keep
   their current format; the engine keeps `log` only for update diagnostics.
2. `RuleDiagnostic` lives in core because the UI crate does not depend on the engine crate.
3. UI: the section reuses the style of "Windows with errors (N)", with one selectable entry per
   diagnostic. It sits above the groups because configuration problems explain missing groups.
4. Alternatives:
   1. Log in the parser and also return data: double reporting and a hidden global side effect.
   2. Let the engine own diagnostics: mixes configuration loading into the window engine.

Non-goal: hiding the console.

## Execution and validation

1. `turbozone-engine/tests/config_logging.rs` becomes data assertions guarding the same contracts:
   one diagnostic per skipped rule, located by index and name, and document errors that leak no
   source text. It no longer needs a process-global logger.
2. About two dozen test call sites change mechanically, from `.unwrap().rules` to
   `.unwrap().config.rules`.
3. `turbozone/tests/executable.rs` keeps passing: the fatal text "failed to parse configuration:
   <path>" comes from `load_config`'s context and is unchanged.
4. Docs: README "Configuration contract", startup step 4, the snapshot-failure UI states, and
   "Verification".
5. Release Clippy with warnings denied and the workspace tests.

## Approval requested for

The core types, the parser and loader signatures, logging owned by the root, the UI section and its
placement, and the test migration.
