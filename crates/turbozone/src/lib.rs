//! Startup services owned by the executable's composition root.
//!
//! Explicit paths keep config filesystem operations independently testable
//! while the binary selects the config path from its command line,
//! environment, or executable location and constructs the engine and UI.

pub mod config;
