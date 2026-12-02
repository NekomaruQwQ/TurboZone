//! Verifies parser diagnostics independently of global loggers installed by other
//! integration-test executables. Logger installation is process-global, so this binary
//! has a single test that owns every captured record.

use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};
use smol_str::{SmolStr, format_smolstr};
use turbozone_core::Config;
use turbozone_engine::config_parser::{parse_config, verify_config};

/// Captures the parser's sole diagnostic channel without installing a terminal logger.
struct CapturedLogs(Mutex<Vec<(Level, SmolStr)>>);

impl Log for CapturedLogs {
    fn enabled(&self, _: &Metadata<'_>) -> bool { true }
    fn log(&self, record: &Record<'_>) {
        self.0.lock().unwrap().push((record.level(), format_smolstr!("{}", record.args())));
    }
    fn flush(&self) {}
}

/// A logger must remain alive for the entire integration-test process.
static LOGS: CapturedLogs = CapturedLogs(Mutex::new(Vec::new()));

/// Drains each parse attempt, asserting that every diagnostic is an error.
fn take_errors() -> Vec<SmolStr> {
    std::mem::take(&mut *LOGS.0.lock().unwrap()).into_iter().map(|(level, message)| {
        assert_eq!(level, Level::Error, "{message}");
        message
    }).collect()
}

#[test]
fn parser_logs_one_private_safe_error_per_rejected_document_or_skipped_rule() {
    log::set_logger(&LOGS).unwrap();
    log::set_max_level(LevelFilter::Trace);

    // Document-level failures reject everything with a single source-free diagnostic.
    assert!(parse_config("# Header\nrules = [ # PRIVATE_SOURCE_SENTINEL").is_none());
    let logs = take_errors();
    assert_eq!(logs.len(), 1);
    assert!(logs[0].contains("failed to deserialize configuration"));
    assert!(!logs[0].contains("PRIVATE_SOURCE_SENTINEL"));

    assert!(parse_config("unknown = 1\n[[rules]]\nname = 'app'").is_none());
    let logs = take_errors();
    assert_eq!(logs.len(), 1);
    assert!(logs[0].contains("failed to deserialize configuration") && logs[0].contains("unknown"));

    // Semantic failures name the source index, the authored name, and the rule-relative field.
    let config = parse_config(
        r#"[[rules]]
name = "app"
program.path = 'C:\Tool.exe'"#).unwrap();
    assert!(config.rules.is_empty());
    assert_eq!(
        take_errors(),
        [r#"skipping rules[0] "app": program.path must use forward slashes; backslashes are not accepted"#]);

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
    assert_eq!(
        logs[0],
        r#"skipping rules[0] "semantic-error": resize.exact[0] must be between 1 and 16384 inclusive, found 0"#);
    assert!(logs[1].starts_with(r#"skipping rules[1] "structural-error": "#), "{}", logs[1]);

    // A rule that is not a table has no name to report.
    assert!(parse_config("rules = ['bad']").unwrap().rules.is_empty());
    let logs = take_errors();
    assert_eq!(logs.len(), 1);
    assert!(logs[0].starts_with("skipping rules[0]: "), "{}", logs[0]);

    assert_eq!(parse_config("[[rules]]\nname = 'same'\n[[rules]]\nname = 'same'").unwrap().rules.len(), 1);
    assert_eq!(
        take_errors(),
        [r#"skipping rules[1] "same": duplicate name; an earlier valid rule already uses it"#]);

    // An out-of-bounds default is an error that drops only its rule, through either entry point.
    for (bounds, message) in [
        ("min = [1281, 720]", "must not be smaller than resize.min [1281, 720]"),
        ("min = [1280, 721]", "must not be smaller than resize.min [1280, 721]"),
        ("max = [1279, 720]", "must not exceed resize.max [1279, 720]"),
        ("max = [1280, 719]", "must not exceed resize.max [1280, 719]"),
    ] {
        let source = format_smolstr!(
            "# PRIVATE_SOURCE_SENTINEL\n[[rules]]\nname = 'other'\nresize.exact = [640, 480]\n\
             [[rules]]\nname = 'app'\nresize = {{ default = [1280, 720], {bounds} }}");
        let config = parse_config(&source).unwrap();
        assert_eq!(config.rules.len(), 1);
        assert_eq!(config.rules[0].name, "other");
        let logs = take_errors();
        assert_eq!(logs.len(), 1, "{bounds}: {logs:?}");
        assert!(logs[0].starts_with(r#"skipping rules[1] "app": resize.default [1280, 720] "#));
        assert!(logs[0].contains(message), "{logs:?}");
        assert!(!logs[0].contains("PRIVATE_SOURCE_SENTINEL"));

        let mut unverified: Config = toml::from_str(&source).unwrap();
        unverified.rules.swap(0, 1);
        assert_eq!(verify_config(unverified).rules.len(), 1);
        let logs = take_errors();
        assert_eq!(logs.len(), 1);
        assert!(logs[0].starts_with(r#"skipping rules[0] "app": "#), "{logs:?}");
    }

    for resize in [
        "resize = true",
        "resize = [1280, 720]",
        "resize.exact = [1280, 720]",
        "resize = { min = [960, 540], max = [1280, 720] }",
        "resize = { default = [1280, 720], min = [1280, 720], max = [1280, 720] }",
    ] {
        let source = format_smolstr!("[[rules]]\nname = 'accepted'\n{resize}");
        assert_eq!(parse_config(&source).unwrap().rules.len(), 1, "{resize}");
        assert_eq!(take_errors(), Vec::<SmolStr>::new(), "{resize}");
    }
}
