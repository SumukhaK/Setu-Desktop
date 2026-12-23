//! Solo device list, forget, desktop-local nicknames and corporate presence.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{from_value, json, Value};

use crate::rpc::{RpcClient, SetuError};
use crate::store::nicknames::{normalize_nickname, NicknameStore};

const PRESENCE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct DeviceRow {
    pub device_id: String,
    pub paired: bool,
    pub source: String,
    pub nickname: Option<String>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ListOutcome {
    Listed { devices: Vec<DeviceRow> },
    NotReady,
    Failed { code: Option<i64> },
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ForgetOutcome {
    Forgotten,
    NotPaired,
    NotReady,
    Invalid,
    Failed { code: Option<i64> },
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum NicknameOutcome {
    Saved { nickname: Option<String> },
    Invalid,
    Failed,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct PresenceRow {
    pub device_id: String,
    pub online: bool,
    pub sessions: u32,
    pub nickname: Option<String>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PresenceOutcome {
    Listed { devices: Vec<PresenceRow> },
    NotReady,
    SignInNeeded,
    Revoked,
    TimedOut,
    Failed { code: Option<i64> },
}

pub fn valid_device_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 256 && !id.chars().any(char::is_control)
}

#[derive(Deserialize)]
struct DaemonDevice {
    id: String,
    paired: bool,
    source: String,
}

#[derive(Deserialize)]
struct DeviceList {
    devices: Vec<DaemonDevice>,
}

pub async fn list_devices(client: Option<RpcClient>, store: &NicknameStore) -> ListOutcome {
    let Some(client) = client else {
        return ListOutcome::NotReady;
    };
    let value = match client.call("devices.list", None).await {
        Ok(value) => value,
        Err(error) => return ListOutcome::Failed { code: error.code() },
    };
    let Ok(list) = from_value::<DeviceList>(value) else {
        return ListOutcome::Failed { code: None };
    };
    let nicknames = store.load();
    let devices = list
        .devices
        .into_iter()
        .map(|device| DeviceRow {
            device_id: device.id.clone(),
            paired: device.paired,
            source: device.source,
            nickname: nicknames.get(&device.id).cloned(),
        })
        .collect();
    ListOutcome::Listed { devices }
}

#[derive(Deserialize)]
struct DaemonPresence {
    device_id: String,
    online: bool,
    sessions: u32,
}

#[derive(Deserialize)]
struct PresenceList {
    devices: Vec<DaemonPresence>,
}

fn presence_error(code: Option<i64>) -> PresenceOutcome {
    match code {
        Some(-32010 | -32015 | -32016) => PresenceOutcome::SignInNeeded,
        Some(-32014) => PresenceOutcome::Revoked,
        code => PresenceOutcome::Failed { code },
    }
}

pub async fn device_presence(client: Option<RpcClient>, store: &NicknameStore) -> PresenceOutcome {
    device_presence_with_timeout(client, store, PRESENCE_TIMEOUT).await
}

/// The timeout is a parameter so tests never wait 10 s.
pub(crate) async fn device_presence_with_timeout(
    client: Option<RpcClient>,
    store: &NicknameStore,
    limit: Duration,
) -> PresenceOutcome {
    let Some(client) = client else {
        return PresenceOutcome::NotReady;
    };
    let value = match tokio::time::timeout(limit, client.call("devices.presence", None)).await {
        Err(_) => return PresenceOutcome::TimedOut,
        Ok(Err(error)) => return presence_error(error.code()),
        Ok(Ok(value)) => value,
    };
    let Ok(list) = from_value::<PresenceList>(value) else {
        return PresenceOutcome::Failed { code: None };
    };
    let nicknames = store.load();
    let devices = list
        .devices
        .into_iter()
        .filter(|device| valid_device_id(&device.device_id))
        .map(|device| PresenceRow {
            nickname: nicknames.get(&device.device_id).cloned(),
            device_id: device.device_id,
            online: device.online,
            sessions: device.sessions,
        })
        .collect();
    PresenceOutcome::Listed { devices }
}

pub async fn forget_device(
    client: Option<RpcClient>,
    device_id: &str,
    store: &NicknameStore,
) -> ForgetOutcome {
    if !valid_device_id(device_id) {
        return ForgetOutcome::Invalid;
    }
    let Some(client) = client else {
        return ForgetOutcome::NotReady;
    };
    let params: Value = json!({ "device_id": device_id });
    match client.call("devices.forget", Some(params)).await {
        Ok(_) => {
            let _ = store.set(device_id, None);
            ForgetOutcome::Forgotten
        }
        Err(SetuError::NotPaired) => {
            let _ = store.set(device_id, None);
            ForgetOutcome::NotPaired
        }
        Err(error) => ForgetOutcome::Failed { code: error.code() },
    }
}

pub fn set_nickname(store: &NicknameStore, device_id: &str, raw: &str) -> NicknameOutcome {
    if !valid_device_id(device_id) {
        return NicknameOutcome::Invalid;
    }
    let Ok(nickname) = normalize_nickname(raw) else {
        return NicknameOutcome::Invalid;
    };
    match store.set(device_id, nickname.as_deref()) {
        Ok(()) => NicknameOutcome::Saved { nickname },
        Err(_) => NicknameOutcome::Failed,
    }
}

#[cfg(test)]
mod tests {
    use std::future::pending;
    use std::time::Duration;

    use tokio::net::TcpListener;

    use super::*;

    #[tokio::test]
    async fn a_daemon_that_never_answers_presence_times_out() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.expect("accept");
            pending::<()>().await;
        });
        let (client, _notifications) = RpcClient::connect(addr).await.expect("client");
        let dir = tempfile::tempdir().expect("dir");
        let store = NicknameStore::new(dir.path());
        assert_eq!(
            device_presence_with_timeout(Some(client), &store, Duration::from_millis(20)).await,
            PresenceOutcome::TimedOut
        );
        server.abort();
    }
}
