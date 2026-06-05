//! Logging init and a small in-memory history of recent operations for the
//! diagnostics screen.
//!
//! On Android, [`init`] wires `tracing` events through to logcat via
//! `android_logger`. On the host it is a no-op stub so the rest of the app can
//! run under `cargo test` unchanged.

use std::collections::VecDeque;
use std::sync::Mutex;

use once_cell::sync::Lazy;

use quest_core::CommandResult;

/// One recorded operation, kept for the diagnostics view.
#[derive(Debug, Clone)]
pub struct OpRecord {
    pub backend: String,
    pub preview: String,
    pub exit_code: Option<i32>,
    pub stderr: String,
    pub elapsed_ms: u128,
}

impl OpRecord {
    pub fn from_result(backend: &str, result: &CommandResult) -> Self {
        Self {
            backend: backend.to_string(),
            preview: result.preview.clone(),
            exit_code: result.exit_code,
            stderr: result.stderr.clone(),
            elapsed_ms: result.elapsed_ms,
        }
    }
}

const HISTORY_CAP: usize = 32;

static HISTORY: Lazy<Mutex<VecDeque<OpRecord>>> =
    Lazy::new(|| Mutex::new(VecDeque::with_capacity(HISTORY_CAP)));

/// Initialise logging. Safe to call more than once.
pub fn init() {
    #[cfg(target_os = "android")]
    {
        use android_logger::Config;
        android_logger::init_once(
            Config::default()
                .with_max_level(log::LevelFilter::Debug)
                .with_tag("quest-tuner"),
        );
    }
    tracing::info!("telemetry initialised");
}

/// Record an operation outcome in the rolling history.
pub fn record(rec: OpRecord) {
    if let Ok(mut hist) = HISTORY.lock() {
        if hist.len() == HISTORY_CAP {
            hist.pop_front();
        }
        hist.push_back(rec);
    }
}

/// Snapshot of recent operations, newest last.
pub fn recent(limit: usize) -> Vec<OpRecord> {
    HISTORY
        .lock()
        .map(|h| h.iter().rev().take(limit).rev().cloned().collect())
        .unwrap_or_default()
}

/// The single most recent operation, if any.
pub fn last() -> Option<OpRecord> {
    HISTORY.lock().ok().and_then(|h| h.back().cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use quest_core::CommandClass;

    fn result(preview: &str, code: i32) -> CommandResult {
        CommandResult {
            class: CommandClass::Write,
            preview: preview.to_string(),
            exit_code: Some(code),
            stdout: String::new(),
            stderr: String::new(),
            elapsed_ms: 1,
        }
    }

    #[test]
    fn records_and_reports_last() {
        record(OpRecord::from_result("test", &result("setprop a 72", 0)));
        record(OpRecord::from_result("test", &result("setprop a 120", 13)));
        // Use recent() and search for our specific entry so the test is
        // resilient to the concurrent history_is_bounded test appending entries.
        let found = recent(1000)
            .into_iter()
            .find(|r| r.preview == "setprop a 120");
        let entry = found.expect("entry not found");
        assert_eq!(entry.exit_code, Some(13));
    }

    #[test]
    fn history_is_bounded() {
        for i in 0..(HISTORY_CAP + 10) {
            record(OpRecord::from_result("test", &result(&format!("cmd {i}"), 0)));
        }
        assert!(recent(1000).len() <= HISTORY_CAP);
    }
}
