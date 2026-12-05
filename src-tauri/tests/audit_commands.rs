//! DT-13 audit status/export tests against FakeDaemon (P15, AD-5, AD-15).

use std::time::Duration;

use serde_json::{json, Value};
use setu_desktop::commands::audit::{
    audit_status, export_report, integrity_of, AuditOutcome, AuditSummary, ChainView, ExportInput,
    ExportOutcome, Integrity, ReportFormat, SessionRow,
};
use setu_desktop::rpc::RpcClient;
use tokio::time::timeout;

mod support;
use support::fake_daemon::FakeDaemon;

const TEST_TIMEOUT: Duration = Duration::from_secs(3);

async fn connect_fake() -> (FakeDaemon, RpcClient) {
    let fake = FakeDaemon::start().await;
    let (client, _notifications) = timeout(TEST_TIMEOUT, RpcClient::connect(fake.addr()))
        .await
        .expect("connect finishes")
        .expect("connect succeeds");
    (fake, client)
}

fn verify(valid: bool, anchor: &str) -> Value {
    json!({ "valid": valid, "anchor": anchor, "records": 3, "first_seq": 1, "starts_at_genesis": true })
}

fn report(sessions: Value) -> Value {
    json!({
        "format": "json",
        "report": {
            "totals": { "records": 10, "sessions": 2, "operations": 4, "denials": 1 },
            "first_event": "2026-11-01T00:00:00Z",
            "last_event": "2026-11-02T00:00:00Z",
            "sessions": sessions
        }
    })
}

fn session(index: u32) -> Value {
    json!({
        "session": format!("s{index}"),
        "device": "pixel-7",
        "transport": "relay-wss",
        "start": "2026-11-01T00:00:00Z",
        "end": "2026-11-01T00:10:00Z",
        "end_reason": "closed"
    })
}

#[test]
fn integrity_table_is_strict_about_booleans_and_the_anchor() {
    let cases = [
        (
            json!({ "valid": true, "anchor": "verified" }),
            Integrity::Verified,
        ),
        (
            json!({ "valid": true, "anchor": "unverified" }),
            Integrity::Unverified,
        ),
        (
            json!({ "valid": true, "anchor": "none" }),
            Integrity::Unverified,
        ),
        (json!({ "valid": true }), Integrity::Unverified),
        (json!({}), Integrity::Unverified),
        (
            json!({ "valid": "true", "anchor": "verified" }),
            Integrity::Unverified,
        ),
        (
            json!({ "valid": false, "anchor": "verified" }),
            Integrity::Tampered,
        ),
        (
            json!({ "valid": true, "anchor": "invalid" }),
            Integrity::Tampered,
        ),
    ];
    for (chain, expected) in cases {
        assert_eq!(integrity_of(&chain), expected, "chain {chain}");
    }
}

#[tokio::test]
async fn no_client_is_not_ready() {
    assert_eq!(
        timeout(TEST_TIMEOUT, audit_status(None))
            .await
            .expect("status finishes"),
        AuditOutcome::NotReady
    );
}

#[tokio::test]
async fn verify_errors_are_never_verified() {
    let (fake, client) = connect_fake().await;
    fake.reply_with_error(
        "audit.verify",
        json!({ "code": -32021, "message": "audit disabled" }),
    );
    assert_eq!(
        timeout(TEST_TIMEOUT, audit_status(Some(client)))
            .await
            .expect("status finishes"),
        AuditOutcome::Disabled
    );

    let (fake, client) = connect_fake().await;
    fake.reply_with_error(
        "audit.verify",
        json!({ "code": -32603, "message": "internal error" }),
    );
    assert_eq!(
        timeout(TEST_TIMEOUT, audit_status(Some(client)))
            .await
            .expect("status finishes"),
        AuditOutcome::Failed { code: Some(-32603) }
    );

    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", json!([]));
    assert_eq!(
        timeout(TEST_TIMEOUT, audit_status(Some(client)))
            .await
            .expect("status finishes"),
        AuditOutcome::Failed { code: None }
    );
}

#[tokio::test]
async fn tampered_status_keeps_details_redacted_and_report_is_summarized() {
    let (fake, client) = connect_fake().await;
    fake.reply_with(
        "audit.verify",
        json!({
            "valid": false,
            "anchor": "verified",
            "records": 9,
            "broken_at": 4,
            "problem": "bad record eyJa.eyJb.sig",
            "warnings": ["warning eyJa.eyJb.sig"]
        }),
    );
    let sessions: Vec<Value> = (1..=25).map(session).collect();
    fake.reply_with("audit.report", report(json!(sessions)));

    let outcome = timeout(TEST_TIMEOUT, audit_status(Some(client)))
        .await
        .expect("status finishes");
    let summary = match outcome {
        AuditOutcome::Status { chain, summary } => {
            assert_eq!(chain.integrity, Integrity::Tampered);
            assert_eq!(chain.records, 9);
            assert_eq!(chain.broken_at, Some(4));
            assert_eq!(chain.problem.as_deref(), Some("bad record [redacted-jwt]"));
            assert_eq!(chain.warnings, vec!["warning [redacted-jwt]"]);
            summary.expect("summary")
        }
        other => panic!("expected Status, got {other:?}"),
    };
    assert_eq!(
        summary,
        AuditSummary {
            records: 10,
            sessions: 2,
            operations: 4,
            denials: 1,
            first_event: Some("2026-11-01T00:00:00Z".into()),
            last_event: Some("2026-11-02T00:00:00Z".into()),
            recent: (6..=25)
                .rev()
                .map(|_index| SessionRow {
                    device: "pixel-7".into(),
                    transport: "relay-wss".into(),
                    start: "2026-11-01T00:00:00Z".into(),
                    end: "2026-11-01T00:10:00Z".into(),
                    end_reason: "closed".into(),
                })
                .collect(),
        }
    );

    let received = fake.received();
    let report_request = received
        .iter()
        .find(|request| request["method"] == "audit.report")
        .expect("report request");
    assert_eq!(report_request["params"], json!({ "format": "json" }));
}

#[tokio::test]
async fn a_report_failure_still_returns_the_status() {
    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with_error(
        "audit.report",
        json!({ "code": -32021, "message": "audit disabled" }),
    );
    let outcome = timeout(TEST_TIMEOUT, audit_status(Some(client)))
        .await
        .expect("status finishes");
    match outcome {
        AuditOutcome::Status { chain, summary } => {
            assert_eq!(chain.integrity, Integrity::Verified);
            assert!(summary.is_none());
        }
        other => panic!("expected Status, got {other:?}"),
    }
}

#[tokio::test]
async fn bad_dates_are_rejected_before_any_request() {
    let (fake, _client) = connect_fake().await;
    for (since, until) in [
        ("2026-13-01", ""),
        ("2026-02-30", ""),
        ("26-01-01", ""),
        ("2026-01-05", "2026-01-01"),
        ("2026-1-05", ""),
    ] {
        let dir = fake_tempdir();
        let outcome = timeout(
            TEST_TIMEOUT,
            export_report(
                None,
                dir.path(),
                &ExportInput {
                    format: ReportFormat::Json,
                    since: since.into(),
                    until: until.into(),
                },
                1000,
            ),
        )
        .await
        .expect("export finishes");
        assert_eq!(outcome, ExportOutcome::InvalidDates, "{since}..{until}");
    }
    assert!(fake.received().is_empty());
}

fn fake_tempdir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

#[tokio::test]
async fn json_and_csv_exports_write_the_expected_bytes() {
    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with("audit.report", report(json!([])));
    let dir = fake_tempdir();
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client.clone()),
            dir.path(),
            &ExportInput {
                format: ReportFormat::Json,
                since: "2024-02-29".into(),
                until: "2024-03-01".into(),
            },
            1000,
        ),
    )
    .await
    .expect("export finishes");
    let ExportOutcome::Saved { path, tampered } = outcome else {
        panic!("expected Saved");
    };
    assert!(!tampered);
    assert!(path.ends_with("setu-audit-1000.json"), "{path}");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"totals\""), "pretty report: {text}");

    let report_request = fake
        .received()
        .into_iter()
        .find(|request| request["method"] == "audit.report")
        .expect("report request");
    assert_eq!(
        report_request["params"],
        json!({
            "format": "json",
            "since": "2024-02-29T00:00:00Z",
            "until": "2024-03-01T23:59:59Z"
        })
    );

    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with(
        "audit.report",
        json!({ "format": "csv", "content": "seq,ts,event\n1,2026,start\n" }),
    );
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            dir.path(),
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            2000,
        ),
    )
    .await
    .expect("export finishes");
    let ExportOutcome::Saved { path, tampered } = outcome else {
        panic!("expected Saved");
    };
    assert!(!tampered);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "seq,ts,event\n1,2026,start\n"
    );
}

#[tokio::test]
async fn tampered_and_failed_verify_change_the_file_name_only() {
    let (fake, client) = connect_fake().await;
    fake.reply_with(
        "audit.verify",
        json!({ "valid": true, "anchor": "invalid" }),
    );
    fake.reply_with(
        "audit.report",
        json!({ "format": "csv", "content": "content\n" }),
    );
    let dir = fake_tempdir();
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            dir.path(),
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            3000,
        ),
    )
    .await
    .expect("export finishes");
    let ExportOutcome::Saved { path, tampered } = outcome else {
        panic!("expected Saved");
    };
    assert!(tampered);
    assert!(path.contains("setu-audit-3000-tampered.csv"), "{path}");

    let (fake, client) = connect_fake().await;
    fake.reply_with_error(
        "audit.verify",
        json!({ "code": -32603, "message": "internal error" }),
    );
    fake.reply_with(
        "audit.report",
        json!({ "format": "csv", "content": "content\n" }),
    );
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            dir.path(),
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            4000,
        ),
    )
    .await
    .expect("export finishes");
    let ExportOutcome::Saved { tampered, .. } = outcome else {
        panic!("expected Saved");
    };
    assert!(!tampered);
}

#[tokio::test]
async fn clashes_get_a_suffix_and_missing_dirs_and_disabled_audit_map() {
    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with("audit.report", json!({ "format": "csv", "content": "x\n" }));
    let dir = fake_tempdir();
    std::fs::write(dir.path().join("setu-audit-5000.csv"), "existing").unwrap();
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            dir.path(),
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            5000,
        ),
    )
    .await
    .expect("export finishes");
    let ExportOutcome::Saved { path, .. } = outcome else {
        panic!("expected Saved");
    };
    assert!(path.ends_with("setu-audit-5000-1.csv"), "{path}");

    let missing = dir.path().join("missing");
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            None,
            &missing,
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            6000,
        ),
    )
    .await
    .expect("export finishes");
    assert_eq!(outcome, ExportOutcome::NotReady);

    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with_error(
        "audit.report",
        json!({ "code": -32021, "message": "audit disabled" }),
    );
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            dir.path(),
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            7000,
        ),
    )
    .await
    .expect("export finishes");
    assert_eq!(outcome, ExportOutcome::Disabled);
}

#[tokio::test]
async fn missing_report_fields_and_io_failures_are_reported() {
    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with("audit.report", json!({ "format": "json" }));
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            fake_tempdir().path(),
            &ExportInput {
                format: ReportFormat::Json,
                since: "".into(),
                until: "".into(),
            },
            8000,
        ),
    )
    .await
    .expect("export finishes");
    assert_eq!(outcome, ExportOutcome::Failed { code: None });

    let (fake, client) = connect_fake().await;
    fake.reply_with("audit.verify", verify(true, "verified"));
    fake.reply_with("audit.report", json!({ "format": "csv", "content": "x\n" }));
    let dir = fake_tempdir();
    let missing = dir.path().join("missing");
    let outcome = timeout(
        TEST_TIMEOUT,
        export_report(
            Some(client),
            &missing,
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            9000,
        ),
    )
    .await
    .expect("export finishes");
    assert_eq!(outcome, ExportOutcome::SaveFailed);
}

#[tokio::test]
async fn stray_notifications_do_not_change_the_audit_status() {
    let (fake, client) = connect_fake().await;
    fake.reply_delayed(
        "audit.verify",
        verify(true, "verified"),
        Duration::from_millis(20),
    );
    fake.reply_with("audit.report", report(json!([])));
    fake.notify(
        "event",
        json!({ "type": "audit", "fields": { "event": "session_start" } }),
    )
    .await;
    fake.send_raw(
        b"{\"jsonrpc\":\"2.0\",\"method\":\"event\",\"params\":{\"type\":\"audit\",\"fields\":{}}}\n",
    )
    .await;

    let outcome = timeout(TEST_TIMEOUT, audit_status(Some(client)))
        .await
        .expect("status finishes");
    match outcome {
        AuditOutcome::Status { chain, .. } => assert_eq!(chain.integrity, Integrity::Verified),
        other => panic!("expected Status, got {other:?}"),
    }
    fake.wait_for_requests(2).await;
    fake.close().await;
}

#[test]
fn chain_view_defaults_are_empty() {
    let view = setu_desktop::commands::audit::chain_view(&json!({}));
    assert_eq!(
        view,
        ChainView {
            integrity: Integrity::Unverified,
            anchor: "".into(),
            records: 0,
            broken_at: None,
            problem: None,
            warnings: vec![],
        }
    );
}
