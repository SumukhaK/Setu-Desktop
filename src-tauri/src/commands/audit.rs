//! DT-13: audit integrity, summary and report export. Rust decides the
//! integrity and writes the file; only typed views cross the bridge (P15).

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::log::redact;
use crate::rpc::{RpcClient, SetuError};

const VERIFY_TIMEOUT: Duration = Duration::from_secs(30);
const REPORT_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Integrity {
    Verified,
    Unverified,
    Tampered,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct ChainView {
    pub integrity: Integrity,
    pub anchor: String,
    pub records: u64,
    pub broken_at: Option<u64>,
    pub problem: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct SessionRow {
    pub device: String,
    pub transport: String,
    pub start: String,
    pub end: String,
    pub end_reason: String,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct AuditSummary {
    pub records: u64,
    pub sessions: u64,
    pub operations: u64,
    pub denials: u64,
    pub first_event: Option<String>,
    pub last_event: Option<String>,
    pub recent: Vec<SessionRow>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AuditOutcome {
    Status {
        chain: ChainView,
        summary: Option<AuditSummary>,
    },
    Disabled,
    NotReady,
    TimedOut,
    Failed {
        code: Option<i64>,
    },
}

#[derive(Clone, Copy, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ReportFormat {
    Json,
    Csv,
    Html,
}

#[derive(Deserialize)]
pub struct ExportInput {
    pub format: ReportFormat,
    pub since: String,
    pub until: String,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ExportOutcome {
    Saved {
        path: String,
        tampered: bool,
    },
    InvalidDates,
    /// The folder picker was closed without a choice.
    Cancelled,
    Disabled,
    NotReady,
    TimedOut,
    Failed {
        code: Option<i64>,
    },
    SaveFailed,
}

/// Verified only when the daemon's boolean `valid` is true *and* the anchor is
/// `verified`. Any error path is Unverified, never Verified (P15).
pub fn integrity_of(chain: &Value) -> Integrity {
    let Some(object) = chain.as_object() else {
        return Integrity::Unverified;
    };
    let valid_false = matches!(object.get("valid"), Some(Value::Bool(false)));
    let anchor_invalid = object.get("anchor").and_then(Value::as_str) == Some("invalid");
    if valid_false || anchor_invalid {
        return Integrity::Tampered;
    }
    if matches!(object.get("valid"), Some(Value::Bool(true)))
        && object.get("anchor").and_then(Value::as_str) == Some("verified")
    {
        Integrity::Verified
    } else {
        Integrity::Unverified
    }
}

pub fn chain_view(chain: &Value) -> ChainView {
    let object = chain.as_object();
    let anchor = object
        .and_then(|object| object.get("anchor"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let records = object
        .and_then(|object| object.get("records"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let broken_at = object
        .and_then(|object| object.get("broken_at"))
        .and_then(Value::as_u64)
        .filter(|value| *value > 0);
    let problem = object
        .and_then(|object| object.get("problem"))
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(redact);
    let warnings = object
        .and_then(|object| object.get("warnings"))
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(Value::as_str)
                .map(redact)
                .collect()
        })
        .unwrap_or_default();
    ChainView {
        integrity: integrity_of(chain),
        anchor,
        records,
        broken_at,
        problem,
        warnings,
    }
}

fn number(object: Option<&serde_json::Map<String, Value>>, name: &str) -> u64 {
    object
        .and_then(|object| object.get(name))
        .and_then(Value::as_u64)
        .unwrap_or(0)
}

fn text(object: &serde_json::Map<String, Value>, name: &str) -> String {
    object
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn summary_of(report: &Value) -> AuditSummary {
    let object = report.as_object();
    let totals = object
        .and_then(|object| object.get("totals"))
        .and_then(Value::as_object);
    let recent = object
        .and_then(|object| object.get("sessions"))
        .and_then(Value::as_array)
        .map(|sessions| {
            sessions
                .iter()
                .rev()
                .take(20)
                .filter_map(Value::as_object)
                .map(|entry| SessionRow {
                    device: text(entry, "device"),
                    transport: text(entry, "transport"),
                    start: text(entry, "start"),
                    end: text(entry, "end"),
                    end_reason: text(entry, "end_reason"),
                })
                .collect()
        })
        .unwrap_or_default();
    AuditSummary {
        records: number(totals, "records"),
        sessions: number(totals, "sessions"),
        operations: number(totals, "operations"),
        denials: number(totals, "denials"),
        first_event: object
            .and_then(|object| object.get("first_event"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        last_event: object
            .and_then(|object| object.get("last_event"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        recent,
    }
}

pub async fn audit_status(client: Option<RpcClient>) -> AuditOutcome {
    let Some(client) = client else {
        return AuditOutcome::NotReady;
    };
    let chain = match tokio::time::timeout(VERIFY_TIMEOUT, client.call("audit.verify", None)).await
    {
        Err(_) => return AuditOutcome::TimedOut,
        Ok(Err(SetuError::AuditDisabled)) => return AuditOutcome::Disabled,
        Ok(Err(error)) => return AuditOutcome::Failed { code: error.code() },
        Ok(Ok(value)) => match value.as_object() {
            Some(_) => value,
            None => return AuditOutcome::Failed { code: None },
        },
    };
    let chain_view = chain_view(&chain);
    let summary = match tokio::time::timeout(
        VERIFY_TIMEOUT,
        client.call("audit.report", Some(json!({ "format": "json" }))),
    )
    .await
    {
        Ok(Ok(value)) => value.get("report").map(summary_of),
        _ => None,
    };
    AuditOutcome::Status {
        chain: chain_view,
        summary,
    }
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap =
                year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
            if leap {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// `Ok(Some(YYYY-MM-DD))`, `Ok(None)` for blank, or `Err(())` when invalid.
fn parse_date(raw: &str) -> Result<Option<String>, ()> {
    let value = raw.trim();
    if value.is_empty() {
        return Ok(None);
    }
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 3
        || parts[0].len() != 4
        || parts[1].len() != 2
        || parts[2].len() != 2
        || !parts
            .iter()
            .all(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err(());
    }
    let Ok(year) = parts[0].parse::<u32>() else {
        return Err(());
    };
    let Ok(month) = parts[1].parse::<u32>() else {
        return Err(());
    };
    let Ok(day) = parts[2].parse::<u32>() else {
        return Err(());
    };
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return Err(());
    }
    Ok(Some(value.to_owned()))
}

fn format_name(format: ReportFormat) -> &'static str {
    match format {
        ReportFormat::Json => "json",
        ReportFormat::Csv => "csv",
        ReportFormat::Html => "html",
    }
}

fn extension(format: ReportFormat) -> &'static str {
    match format {
        ReportFormat::Json => "json",
        ReportFormat::Csv => "csv",
        ReportFormat::Html => "html",
    }
}

fn write_file<W: Write>(path: &Path, mut writer: W, bytes: &[u8]) -> std::io::Result<()> {
    if let Err(error) = writer.write_all(bytes) {
        drop(writer);
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    if let Err(error) = writer.flush() {
        drop(writer);
        let _ = std::fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

/// The report window, or `Err(())` for a malformed or reversed one.
fn date_range(input: &ExportInput) -> Result<(Option<String>, Option<String>), ()> {
    let since = parse_date(&input.since)?;
    let until = parse_date(&input.until)?;
    if let (Some(since), Some(until)) = (&since, &until) {
        if since > until {
            return Err(());
        }
    }
    Ok((since, until))
}

/// Checked before a folder picker opens, so a typo in a date doesn't cost the
/// user a trip through it.
pub fn valid_dates(input: &ExportInput) -> bool {
    date_range(input).is_ok()
}

/// AD-15: `create_new`, `-1`..`-9` on a clash, then give up.
fn write_export(
    dir: &Path,
    format: ReportFormat,
    tampered: bool,
    now_unix: u64,
    bytes: &[u8],
) -> ExportOutcome {
    let suffix = if tampered { "-tampered" } else { "" };
    for attempt in 0..=9 {
        let name = if attempt == 0 {
            format!("setu-audit-{now_unix}{suffix}.{}", extension(format))
        } else {
            format!(
                "setu-audit-{now_unix}-{attempt}{suffix}.{}",
                extension(format)
            )
        };
        let path = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => {
                if write_file(&path, file, bytes).is_err() {
                    return ExportOutcome::SaveFailed;
                }
                return ExportOutcome::Saved {
                    path: path.display().to_string(),
                    tampered,
                };
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return ExportOutcome::SaveFailed,
        }
    }
    ExportOutcome::SaveFailed
}

pub async fn export_report(
    client: Option<RpcClient>,
    dir: &Path,
    input: &ExportInput,
    now_unix: u64,
) -> ExportOutcome {
    let Ok((since, until)) = date_range(input) else {
        return ExportOutcome::InvalidDates;
    };
    let Some(client) = client else {
        return ExportOutcome::NotReady;
    };

    let tampered =
        match tokio::time::timeout(VERIFY_TIMEOUT, client.call("audit.verify", None)).await {
            Ok(Ok(value)) => integrity_of(&value) == Integrity::Tampered,
            Ok(Err(SetuError::AuditDisabled)) => return ExportOutcome::Disabled,
            _ => false,
        };

    let mut params = json!({ "format": format_name(input.format) });
    if let Some(since) = since {
        params["since"] = json!(format!("{since}T00:00:00Z"));
    }
    if let Some(until) = until {
        params["until"] = json!(format!("{until}T23:59:59Z"));
    }
    let result =
        match tokio::time::timeout(REPORT_TIMEOUT, client.call("audit.report", Some(params))).await
        {
            Err(_) => return ExportOutcome::TimedOut,
            Ok(Err(SetuError::AuditDisabled)) => return ExportOutcome::Disabled,
            Ok(Err(error)) => return ExportOutcome::Failed { code: error.code() },
            Ok(Ok(value)) => value,
        };
    let bytes = match input.format {
        ReportFormat::Json => {
            let Some(report) = result.get("report") else {
                return ExportOutcome::Failed { code: None };
            };
            match serde_json::to_vec_pretty(report) {
                Ok(bytes) => bytes,
                Err(_) => return ExportOutcome::Failed { code: None },
            }
        }
        ReportFormat::Csv | ReportFormat::Html => {
            let Some(content) = result.get("content").and_then(Value::as_str) else {
                return ExportOutcome::Failed { code: None };
            };
            content.as_bytes().to_vec()
        }
    };
    write_export(dir, input.format, tampered, now_unix, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingWrite;

    impl Write for FailingWrite {
        fn write(&mut self, _bytes: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("write failed"))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    struct FailingFlush;

    impl Write for FailingFlush {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::Error::other("flush failed"))
        }
    }

    #[test]
    fn a_failed_write_removes_the_created_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setu-audit-1.json");
        std::fs::write(&path, b"partial").unwrap();
        assert!(write_file(&path, FailingWrite, b"full").is_err());
        assert!(!path.exists());
    }

    #[test]
    fn a_failed_flush_removes_the_created_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("setu-audit-2.json");
        std::fs::write(&path, b"partial").unwrap();
        assert!(write_file(&path, FailingFlush, b"full").is_err());
        assert!(!path.exists());
    }
}
