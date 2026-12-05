//! DT-12: validate daemon start settings in Rust, then save and restart.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::commands::quit::end_all_sessions;
use crate::daemon::{DaemonConfig, DaemonState, RestartOutcome, Supervisor};
use crate::log::redact;
use crate::store::settings::{ConnectionSettings, SettingsStore};

#[derive(Deserialize)]
pub struct SettingsInput {
    pub label: String,
    pub relay: String,
    pub relay_pin: String,
    pub proxy: String,
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SettingsField {
    Label,
    Relay,
    RelayPin,
    Proxy,
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    Format,
    TooLong,
    NeedsWss,
    HasCredentials,
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
pub struct Invalid {
    pub field: SettingsField,
    pub problem: Problem,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct SettingsView {
    pub label: String,
    pub relay: String,
    pub relay_pin: String,
    pub proxy: String,
    pub default_label: Option<String>,
    pub default_relay: Option<String>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ApplyOutcome {
    Applied,
    SavedForNextStart,
    SavedNotOwned,
    Invalid {
        field: SettingsField,
        problem: Problem,
    },
    SaveFailed,
}

fn invalid(field: SettingsField, problem: Problem) -> Invalid {
    Invalid { field, problem }
}

fn valid_port(port: &str) -> bool {
    !port.is_empty()
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port
            .parse::<u32>()
            .is_ok_and(|value| (1..=65535).contains(&value))
}

/// `host:port` with a DNS/reg-name host or a bracketed IPv6-ish literal.
fn valid_host_port(value: &str) -> bool {
    if let Some(rest) = value.strip_prefix('[') {
        let Some((host, port)) = rest.split_once("]:") else {
            return false;
        };
        return !host.is_empty()
            && host
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || matches!(byte, b':' | b'.'))
            && valid_port(port);
    }
    let Some((host, port)) = value.split_once(':') else {
        return false;
    };
    if port.contains(':') {
        return false;
    }
    !host.is_empty()
        && host
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
        && valid_port(port)
}

fn authority_before<'a>(value: &'a str, stops: &[char]) -> (&'a str, &'a str) {
    let end = value.find(stops).unwrap_or(value.len());
    (&value[..end], &value[end..])
}

fn validate_relay(value: &str) -> Result<Option<String>, Invalid> {
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().any(char::is_whitespace) {
        return Err(invalid(SettingsField::Relay, Problem::Format));
    }
    if let Some((scheme, rest)) = value.split_once("://") {
        if !scheme.eq_ignore_ascii_case("ws") && !scheme.eq_ignore_ascii_case("wss") {
            return Err(invalid(SettingsField::Relay, Problem::Format));
        }
        let (authority, _) = authority_before(rest, &['/', '?', '#']);
        if authority.is_empty() {
            return Err(invalid(SettingsField::Relay, Problem::Format));
        }
        if authority.contains('@') {
            return Err(invalid(SettingsField::Relay, Problem::HasCredentials));
        }
        return Ok(Some(value.to_owned()));
    }
    if !valid_host_port(value) {
        return Err(invalid(SettingsField::Relay, Problem::Format));
    }
    Ok(Some(value.to_owned()))
}

fn validate_pin(value: &str) -> Result<Option<String>, Invalid> {
    if value.is_empty() {
        return Ok(None);
    }
    let compact = value.replace(':', "");
    if compact.len() != 64 || !compact.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(invalid(SettingsField::RelayPin, Problem::Format));
    }
    Ok(Some(compact.to_ascii_lowercase()))
}

fn validate_proxy(value: &str) -> Result<Option<String>, Invalid> {
    if value.is_empty() {
        return Ok(None);
    }
    let lower = value.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(invalid(SettingsField::Proxy, Problem::Format));
    }
    let Some(scheme_end) = value.find("://") else {
        return Err(invalid(SettingsField::Proxy, Problem::Format));
    };
    let rest = &value[scheme_end + 3..];
    let (authority, suffix) = authority_before(rest, &['/']);
    if authority.contains('@') {
        return Err(invalid(SettingsField::Proxy, Problem::HasCredentials));
    }
    if !valid_host_port(authority) {
        return Err(invalid(SettingsField::Proxy, Problem::Format));
    }
    if !suffix.is_empty() && suffix != "/" {
        return Err(invalid(SettingsField::Proxy, Problem::Format));
    }
    Ok(Some(value.to_owned()))
}

/// The only validator. Empty fields become `None`; fields are checked in the
/// contract's order and the first failure wins.
pub fn validate(
    input: &SettingsInput,
    fallback_relay: Option<&str>,
) -> Result<ConnectionSettings, Invalid> {
    let label = input.label.trim();
    if label.chars().count() > 64 {
        return Err(invalid(SettingsField::Label, Problem::TooLong));
    }
    if label.chars().any(char::is_control) {
        return Err(invalid(SettingsField::Label, Problem::Format));
    }
    let label = if label.is_empty() {
        None
    } else {
        Some(label.to_owned())
    };

    let relay = validate_relay(input.relay.trim())?;
    let relay_pin = validate_pin(input.relay_pin.trim())?;
    if relay_pin.is_some() {
        let effective = relay.as_deref().or(fallback_relay).unwrap_or("");
        if !effective.to_ascii_lowercase().starts_with("wss://") {
            return Err(invalid(SettingsField::RelayPin, Problem::NeedsWss));
        }
    }
    let proxy = validate_proxy(input.proxy.trim())?;

    Ok(ConnectionSettings {
        label,
        relay,
        relay_pin,
        proxy,
    })
}

pub fn build_config(
    daemon_path: PathBuf,
    fallback_relay: Option<String>,
    settings: &ConnectionSettings,
    computer_name: Option<String>,
) -> Option<DaemonConfig> {
    let relay = settings.relay.clone().or(fallback_relay)?;
    Some(DaemonConfig {
        daemon_path,
        relay,
        label: settings.label.clone().or(computer_name),
        adb_path: None,
        relay_pin: settings.relay_pin.clone(),
        proxy: settings.proxy.clone(),
        corporate: None,
    })
}

pub fn settings_view(
    settings: &ConnectionSettings,
    fallback_relay: Option<&str>,
    computer_name: Option<&str>,
) -> SettingsView {
    SettingsView {
        label: settings.label.clone().unwrap_or_default(),
        relay: settings.relay.clone().unwrap_or_default(),
        relay_pin: settings.relay_pin.clone().unwrap_or_default(),
        proxy: settings.proxy.clone().unwrap_or_default(),
        default_label: computer_name.map(str::to_owned),
        default_relay: fallback_relay.map(redact),
    }
}

fn current_client(supervisor: &Supervisor) -> Option<crate::rpc::RpcClient> {
    match &*supervisor.subscribe().borrow() {
        DaemonState::Ready { client, .. } => Some(client.clone()),
        _ => None,
    }
}

pub async fn apply_settings(
    store: &SettingsStore,
    supervisor: Option<&Supervisor>,
    input: &SettingsInput,
    fallback_relay: Option<String>,
    daemon_path: PathBuf,
    computer_name: Option<String>,
) -> ApplyOutcome {
    let settings = match validate(input, fallback_relay.as_deref()) {
        Ok(settings) => settings,
        Err(error) => {
            return ApplyOutcome::Invalid {
                field: error.field,
                problem: error.problem,
            }
        }
    };
    if store.save(&settings).is_err() {
        return ApplyOutcome::SaveFailed;
    }
    let Some(supervisor) = supervisor else {
        return ApplyOutcome::SavedForNextStart;
    };
    let Some(config) = build_config(daemon_path, fallback_relay, &settings, computer_name) else {
        return ApplyOutcome::SavedForNextStart;
    };
    if matches!(
        &*supervisor.subscribe().borrow(),
        DaemonState::Ready { attached: true, .. }
    ) {
        return ApplyOutcome::SavedNotOwned;
    }

    let client = current_client(supervisor);
    let _ = tokio::time::timeout(Duration::from_secs(5), end_all_sessions(client)).await;
    match supervisor.restart_with(config).await {
        RestartOutcome::Restarting => ApplyOutcome::Applied,
        RestartOutcome::NotOwned => ApplyOutcome::SavedNotOwned,
    }
}
