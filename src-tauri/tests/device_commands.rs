//! DT-08 device list, forget and nickname tests against FakeDaemon (P08, P17).

use std::time::Duration;

use serde_json::json;
use setu_desktop::commands::devices::{
    device_presence, device_presence_with_timeout, forget_device, list_devices, set_nickname,
    DeviceRow, ForgetOutcome, ListOutcome, NicknameOutcome, PresenceOutcome, PresenceRow,
};
use setu_desktop::commands::session::connect_with_device;
use setu_desktop::commands::{ConnectOutcome, PendingConnect};
use setu_desktop::rpc::RpcClient;
use setu_desktop::store::nicknames::NicknameStore;
use tempfile::tempdir;
use tokio::time::timeout;

mod support;
use support::fake_daemon::FakeDaemon;

const TEST_TIMEOUT: Duration = Duration::from_secs(5);

async fn connect_fake() -> (FakeDaemon, RpcClient) {
    let fake = FakeDaemon::start().await;
    let (client, _notifications) = timeout(TEST_TIMEOUT, RpcClient::connect(fake.addr()))
        .await
        .expect("connect finishes")
        .expect("connect succeeds");
    (fake, client)
}

fn store(dir: &tempfile::TempDir) -> NicknameStore {
    NicknameStore::new(&dir.path().join("setu").join("solo"))
}

#[tokio::test]
async fn device_connect_maps_every_typed_error_without_daemon_text() {
    let cases = [
        (-32010, ConnectOutcome::Denied),
        (-32011, ConnectOutcome::Unavailable),
        (-32012, ConnectOutcome::NotPaired),
        (-32014, ConnectOutcome::Revoked),
        (-32015, ConnectOutcome::TokenInvalid),
        (-32016, ConnectOutcome::TokenExpired),
        (-32017, ConnectOutcome::NoGrant),
        (-32018, ConnectOutcome::Blocked),
        (-32099, ConnectOutcome::Failed { code: Some(-32099) }),
    ];
    for (code, expected) in cases {
        let (fake, client) = connect_fake().await;
        fake.reply_with_error(
            "session.connect",
            json!({ "code": code, "message": "secret daemon detail" }),
        );
        let pending = PendingConnect::default();
        let outcome = timeout(
            TEST_TIMEOUT,
            connect_with_device(Some(client), "pixel-7", &pending),
        )
        .await
        .expect("connect finishes");
        assert_eq!(outcome, expected, "code {code}");
        assert!(
            !serde_json::to_string(&outcome)
                .expect("outcome serializes")
                .contains("secret daemon detail"),
            "daemon text crossed the bridge for code {code}"
        );
    }
}

#[tokio::test]
async fn p08_list_joins_nicknames_by_exact_id_and_keeps_daemon_order() {
    let (fake, client) = connect_fake().await;
    fake.reply_with(
        "devices.list",
        json!({ "devices": [
            { "id": "pixel-7", "paired": true, "source": "state" },
            { "id": "tablet-9", "paired": true, "source": "state" }
        ]}),
    );
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("pixel-7", Some("Work phone")).unwrap();

    let outcome = timeout(TEST_TIMEOUT, list_devices(Some(client), &store))
        .await
        .expect("list finishes");
    assert_eq!(
        outcome,
        ListOutcome::Listed {
            devices: vec![
                DeviceRow {
                    device_id: "pixel-7".into(),
                    paired: true,
                    source: "state".into(),
                    nickname: Some("Work phone".into()),
                },
                DeviceRow {
                    device_id: "tablet-9".into(),
                    paired: true,
                    source: "state".into(),
                    nickname: None,
                },
            ]
        }
    );
    let received = fake.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0]["method"], "devices.list");
    assert!(
        received[0].get("params").is_none(),
        "devices.list has no params"
    );
}

#[tokio::test]
async fn an_empty_or_broken_list_maps_to_listed_empty_or_failed() {
    let (fake, client) = connect_fake().await;
    fake.reply_with("devices.list", json!({ "devices": [] }));
    let dir = tempdir().unwrap();
    let store = store(&dir);
    assert_eq!(
        list_devices(Some(client), &store).await,
        ListOutcome::Listed { devices: vec![] }
    );

    let (fake, client) = connect_fake().await;
    fake.reply_with("devices.list", json!({ "devices": 5 }));
    assert_eq!(
        list_devices(Some(client), &store).await,
        ListOutcome::Failed { code: None }
    );
    assert_eq!(fake.received()[0]["method"], "devices.list");

    let (fake, client) = connect_fake().await;
    fake.reply_with_error(
        "devices.list",
        json!({ "code": -32603, "message": "internal" }),
    );
    assert_eq!(
        list_devices(Some(client), &store).await,
        ListOutcome::Failed { code: Some(-32603) }
    );
    assert_eq!(list_devices(None, &store).await, ListOutcome::NotReady);
}

#[tokio::test]
async fn an_unrelated_notification_does_not_disturb_a_delayed_list() {
    let (fake, client) = connect_fake().await;
    fake.reply_delayed(
        "devices.list",
        json!({ "devices": [] }),
        Duration::from_millis(10),
    );
    fake.notify(
        "event",
        json!({ "type": "future_thing", "session": "s1", "fields": {} }),
    )
    .await;
    let dir = tempdir().unwrap();
    let store = store(&dir);

    assert_eq!(
        list_devices(Some(client), &store).await,
        ListOutcome::Listed { devices: vec![] }
    );
    fake.wait_for_requests(1).await;
    fake.close().await;
}

#[tokio::test]
async fn p17_forget_with_an_empty_result_sends_the_exact_id_and_drops_the_nickname() {
    let (fake, client) = connect_fake().await;
    fake.reply_with("devices.forget", json!({}));
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("pixel-7", Some("Work phone")).unwrap();

    assert_eq!(
        forget_device(Some(client), "pixel-7", &store).await,
        ForgetOutcome::Forgotten
    );
    assert_eq!(fake.received()[0]["method"], "devices.forget");
    assert_eq!(
        fake.received()[0]["params"],
        json!({ "device_id": "pixel-7" })
    );
    assert!(store.load().is_empty());
}

#[tokio::test]
async fn forget_accepts_a_reply_with_no_result_field_at_all() {
    let (fake, client) = connect_fake().await;
    // v1.1.0 omits `result` on success; the client maps it to Value::Null.
    fake.send_raw(b"{\"jsonrpc\":\"2.0\",\"id\":1}\n").await;
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("pixel-7", Some("Work phone")).unwrap();

    assert_eq!(
        forget_device(Some(client), "pixel-7", &store).await,
        ForgetOutcome::Forgotten
    );
    assert!(store.load().is_empty());
}

#[tokio::test]
async fn forget_error_mapping_and_nickname_retention() {
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("pixel-7", Some("Work phone")).unwrap();

    let (fake, client) = connect_fake().await;
    fake.reply_with_error(
        "devices.forget",
        json!({ "code": -32012, "message": "not paired" }),
    );
    assert_eq!(
        forget_device(Some(client), "pixel-7", &store).await,
        ForgetOutcome::NotPaired
    );
    assert!(
        store.load().is_empty(),
        "a missing pin drops the nickname too"
    );

    store.set("pixel-7", Some("Work phone")).unwrap();
    let (fake, client) = connect_fake().await;
    fake.reply_with_error(
        "devices.forget",
        json!({ "code": -32603, "message": "internal" }),
    );
    assert_eq!(
        forget_device(Some(client), "pixel-7", &store).await,
        ForgetOutcome::Failed { code: Some(-32603) }
    );
    assert_eq!(
        store.load().get("pixel-7").map(String::as_str),
        Some("Work phone"),
        "a real failure keeps the nickname"
    );
    assert_eq!(fake.received()[0]["method"], "devices.forget");
}

#[tokio::test]
async fn invalid_ids_never_call_the_daemon() {
    let (fake, client) = connect_fake().await;
    let dir = tempdir().unwrap();
    let store = store(&dir);
    for id in ["", "a\u{0}b"] {
        assert_eq!(
            forget_device(Some(client.clone()), id, &store).await,
            ForgetOutcome::Invalid,
            "id {id:?}"
        );
        assert_eq!(
            set_nickname(&store, id, "Work"),
            NicknameOutcome::Invalid,
            "id {id:?}"
        );
    }
    assert_eq!(
        forget_device(None, "pixel-7", &store).await,
        ForgetOutcome::NotReady
    );
    assert!(fake.received().is_empty());
}

#[tokio::test]
async fn a_rename_never_changes_the_id_key_or_the_daemon_list() {
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("pixel-7", Some("Old")).unwrap();
    assert_eq!(
        set_nickname(&store, "pixel-7", "  New name  "),
        NicknameOutcome::Saved {
            nickname: Some("New name".into())
        }
    );
    assert_eq!(
        store.load().get("pixel-7").map(String::as_str),
        Some("New name")
    );

    let (fake, client) = connect_fake().await;
    fake.reply_with(
        "devices.list",
        json!({ "devices": [{ "id": "pixel-7", "paired": true, "source": "state" }] }),
    );
    assert_eq!(
        list_devices(Some(client), &store).await,
        ListOutcome::Listed {
            devices: vec![DeviceRow {
                device_id: "pixel-7".into(),
                paired: true,
                source: "state".into(),
                nickname: Some("New name".into()),
            }]
        }
    );
    assert_eq!(fake.received()[0]["method"], "devices.list");
    assert_eq!(
        set_nickname(&store, "pixel-7", ""),
        NicknameOutcome::Saved { nickname: None }
    );
}

#[tokio::test]
async fn p08_presence_lists_granted_devices_in_daemon_order_and_drops_bridge_only_fields() {
    let (fake, client) = connect_fake().await;
    fake.reply_with(
        "devices.presence",
        json!({ "devices": [
            {
                "device_id": "dev-A",
                "online": true,
                "connected_at": "2026-12-12T05:42:11.475115573Z",
                "transport": "tcp",
                "sessions": 2
            },
            { "device_id": "dev-B", "online": false, "sessions": 0 }
        ]}),
    );
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("dev-A", Some("Lab phone")).unwrap();

    let outcome = timeout(TEST_TIMEOUT, device_presence(Some(client), &store))
        .await
        .expect("presence finishes");
    assert_eq!(
        outcome,
        PresenceOutcome::Listed {
            devices: vec![
                PresenceRow {
                    device_id: "dev-A".into(),
                    online: true,
                    sessions: 2,
                    nickname: Some("Lab phone".into()),
                },
                PresenceRow {
                    device_id: "dev-B".into(),
                    online: false,
                    sessions: 0,
                    nickname: None,
                },
            ]
        }
    );

    let received = fake.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0]["method"], "devices.presence");
    assert!(
        received[0].get("params").is_none(),
        "devices.presence takes no params"
    );

    let serialized = serde_json::to_string(&outcome).expect("presence serializes");
    assert!(!serialized.contains("transport"), "{serialized}");
    assert!(!serialized.contains("connected_at"), "{serialized}");
}

#[tokio::test]
async fn presence_empty_skips_invalid_ids_and_rejects_malformed_rows() {
    let dir = tempdir().unwrap();
    let store = store(&dir);

    let (fake, client) = connect_fake().await;
    fake.reply_with("devices.presence", json!({ "devices": [] }));
    assert_eq!(
        device_presence(Some(client), &store).await,
        PresenceOutcome::Listed { devices: vec![] }
    );

    let (fake, client) = connect_fake().await;
    fake.reply_with(
        "devices.presence",
        json!({ "devices": [
            { "device_id": "", "online": true, "sessions": 0 },
            { "device_id": "bad\u{0}id", "online": true, "sessions": 0 },
            { "device_id": "dev-A", "online": false, "sessions": 0 }
        ]}),
    );
    assert_eq!(
        device_presence(Some(client), &store).await,
        PresenceOutcome::Listed {
            devices: vec![PresenceRow {
                device_id: "dev-A".into(),
                online: false,
                sessions: 0,
                nickname: None,
            }]
        }
    );
    assert_eq!(fake.received()[0]["method"], "devices.presence");

    for broken in [
        json!({ "devices": 5 }),
        json!({}),
        json!({ "devices": [{ "device_id": "dev-A", "online": "yes", "sessions": 0 }] }),
        json!({ "devices": [{ "device_id": "dev-A", "online": true, "sessions": -1 }] }),
        json!({ "devices": [{ "device_id": "dev-A", "online": true, "sessions": 4_294_967_296i64 }] }),
    ] {
        let (fake, client) = connect_fake().await;
        fake.reply_with("devices.presence", broken);
        assert_eq!(
            device_presence(Some(client), &store).await,
            PresenceOutcome::Failed { code: None }
        );
    }
}

#[tokio::test]
async fn presence_maps_corporate_errors_without_crossing_error_text() {
    let dir = tempdir().unwrap();
    let store = store(&dir);
    for (code, expected) in [
        (-32010, PresenceOutcome::SignInNeeded),
        (-32015, PresenceOutcome::SignInNeeded),
        (-32016, PresenceOutcome::SignInNeeded),
        (-32014, PresenceOutcome::Revoked),
        (-32603, PresenceOutcome::Failed { code: Some(-32603) }),
        (-32011, PresenceOutcome::Failed { code: Some(-32011) }),
    ] {
        let (fake, client) = connect_fake().await;
        fake.reply_with_error(
            "devices.presence",
            json!({ "code": code, "message": "secret detail" }),
        );
        assert_eq!(
            device_presence(Some(client), &store).await,
            expected,
            "code {code}"
        );
    }
    assert_eq!(
        device_presence(None, &store).await,
        PresenceOutcome::NotReady
    );
}

#[tokio::test]
async fn presence_times_out_through_the_short_test_seam() {
    let (fake, client) = connect_fake().await;
    fake.reply_delayed(
        "devices.presence",
        json!({ "devices": [] }),
        Duration::from_millis(200),
    );
    let dir = tempdir().unwrap();
    let store = store(&dir);
    assert_eq!(
        device_presence_with_timeout(Some(client), &store, Duration::from_millis(20)).await,
        PresenceOutcome::TimedOut
    );
}

#[tokio::test]
async fn a_nickname_change_leaves_the_presence_fields_unchanged() {
    let (fake, client) = connect_fake().await;
    let result = json!({ "devices": [
        { "device_id": "dev-A", "online": true, "sessions": 3 }
    ]});
    fake.reply_with("devices.presence", result.clone());
    fake.reply_with("devices.presence", result);
    let dir = tempdir().unwrap();
    let store = store(&dir);
    store.set("dev-A", Some("Old")).unwrap();

    let first = device_presence(Some(client.clone()), &store).await;
    store.set("dev-A", Some("New")).unwrap();
    let second = device_presence(Some(client), &store).await;

    let PresenceOutcome::Listed { devices: before } = first else {
        panic!("the first presence call must list");
    };
    let PresenceOutcome::Listed { devices: after } = second else {
        panic!("the second presence call must list");
    };
    assert_eq!(before.len(), 1);
    assert_eq!(after.len(), 1);
    assert_eq!(before[0].device_id, after[0].device_id);
    assert_eq!(before[0].online, after[0].online);
    assert_eq!(before[0].sessions, after[0].sessions);
    assert_eq!(before[0].nickname.as_deref(), Some("Old"));
    assert_eq!(after[0].nickname.as_deref(), Some("New"));
    assert_eq!(fake.received().len(), 2);
}
