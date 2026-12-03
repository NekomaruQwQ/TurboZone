//! Verifies parser diagnostics independently of global loggers installed by
//! other integration-test executables. Logger installation is process-global,
//! so this binary has a single test that owns every captured record.
//!
//! The guarded contract is privacy and locatability: TOML errors normally quote
//! the offending source line, which may contain private paths or titles, so
//! document-level diagnostics must omit it. Skipped rules are reported exactly
//! once each as `skipping rules[i] "name": reason`, even though structural and
//! semantic failures are detected by different parser stages.

use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};
use smol_str::{SmolStr, format_smolstr};
use turbozone_engine::config_parser::parse_config;

/// Captures the parser's sole diagnostic channel without installing a terminal
/// logger.
struct CapturedLogs(Mutex<Vec<(Level, SmolStr)>>);

impl Log for CapturedLogs {
    fn enabled(&self, _: &Metadata<'_>) -> bool { true }
    fn log(&self, record: &Record<'_>) {
        self.0.lock().unwrap().push((
            record.level(),
            format_smolstr!("{}", record.args())));
    }
    fn flush(&self) {}
}

/// A logger must remain alive for the entire integration-test process.
static LOGS: CapturedLogs = CapturedLogs(Mutex::new(Vec::new()));

/// Drains each parse attempt, asserting that every diagnostic is an error.
fn take_errors() -> Vec<SmolStr> {
    std::mem::take(&mut *LOGS.0.lock().unwrap())
        .into_iter()
        .map(|(level, message)| {
            assert_eq!(level, Level::Error, "{message}");
            message
        })
        .collect()
}

#[test]
fn parser_logs_one_private_safe_error_per_rejected_document_or_skipped_rule() {
    log::set_logger(&LOGS).unwrap();
    log::set_max_level(LevelFilter::Trace);

    // Document-level failures reject everything with a single source-free
    // diagnostic.
    assert!(
        parse_config("# Header\nrules = [ # PRIVATE_SOURCE_SENTINEL")
            .is_none());
    let logs = take_errors();
    assert_eq!(logs.len(), 1);
    assert!(logs[0].contains("failed to deserialize configuration"));
    assert!(!logs[0].contains("PRIVATE_SOURCE_SENTINEL"));

    // Structural and semantic failures in sibling rules are each reported once.
    let config = parse_config(
        r#"[[rules]]
name = "semantic-error"
resize.exact = [0, 900]
[[rules]]
name = "structural-error"
move = "yes"
[[rules]]
name = "usable""#).unwrap();
    assert_eq!(config.rules.len(), 1);
    let logs = take_errors();
    assert_eq!(logs.len(), 2);
    assert!(
        logs[0].starts_with(r#"skipping rules[0] "semantic-error": "#),
        "{}",
        logs[0]);
    assert!(
        logs[1].starts_with(r#"skipping rules[1] "structural-error": "#),
        "{}",
        logs[1]);

    // A rule that is not a table has no name to report.
    assert!(parse_config("rules = ['bad']").unwrap().rules.is_empty());
    let logs = take_errors();
    assert_eq!(logs.len(), 1);
    assert!(logs[0].starts_with("skipping rules[0]: "), "{}", logs[0]);
}
