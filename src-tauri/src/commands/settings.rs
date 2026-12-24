//! DT-12: validate daemon start settings in Rust, then save and restart.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::commands::quit::end_all_sessions;
use crate::daemon::config::RelayProblem;
use crate::daemon::config::{authority_before, valid_host_port, validate_pin, validate_relay};
use crate::daemon::{DaemonConfig, DaemonState, RestartOutcome, Supervisor};
use crate::log::redact;
use crate::store::settings::{ConnectionSettings, SettingsStore};

#[derive(Deserialize)]
pub struct SettingsInput {
    pub label: String,
    pub relay: String,
    pub relay_pin: String,
    pub proxy: String,
    pub relay_ca: String,
    pub audit: bool,
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SettingsField {
    Label,
    Relay,
    RelayPin,
    RelayCa,
    Proxy,
}

#[derive(Clone, Copy, Serialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    Format,
    TooLong,
    NeedsWss,
    HasCredentials,
    Unreadable,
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
    pub relay_ca: String,
    pub audit: bool,
    pub default_label: Option<String>,
    pub default_relay: Option<String>,
}

#[derive(Clone, Serialize, PartialEq, Debug)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ApplyOutcome {
    Applied,
    /// The shell restarts the app: a first relay was saved with nothing running
    /// (BF-05), or the relay was cleared and the service was stopped (BF-07).
    Relaunching,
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

fn validate_label(value: &str) -> Result<Option<String>, Invalid> {
    let label = value.trim();
    if label.chars().count() > 64 {
        return Err(invalid(SettingsField::Label, Problem::TooLong));
    }
    if label.chars().any(char::is_control) {
        return Err(invalid(SettingsField::Label, Problem::Format));
    }
    Ok((!label.is_empty()).then(|| label.to_owned()))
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

/// The path alone: `load` runs this too, and a file that has since moved must
/// not reset the other settings. `check_relay_ca` reads the file at Apply.
fn validate_relay_ca(value: &str) -> Result<Option<String>, Invalid> {
    if value.is_empty() {
        return Ok(None);
    }
    if !Path::new(value).is_absolute() || value.chars().any(char::is_control) {
        return Err(invalid(SettingsField::RelayCa, Problem::Unreadable));
    }
    Ok(Some(value.to_owned()))
}

/// The daemon exits at start when it can't read a certificate from the file.
fn check_relay_ca(path: &str) -> Result<(), Invalid> {
    let bytes =
        std::fs::read(path).map_err(|_| invalid(SettingsField::RelayCa, Problem::Unreadable))?;
    let marker = b"-----BEGIN CERTIFICATE-----";
    if !bytes.windows(marker.len()).any(|window| window == marker) {
        return Err(invalid(SettingsField::RelayCa, Problem::Format));
    }
    Ok(())
}

/// The only validator. Empty fields become `None`; fields are checked in the
/// contract's order and the first failure wins.
pub fn validate(
    input: &SettingsInput,
    fallback_relay: Option<&str>,
) -> Result<ConnectionSettings, Invalid> {
    let label = validate_label(&input.label)?;

    let relay = validate_relay(input.relay.trim()).map_err(|problem| {
        invalid(
            SettingsField::Relay,
            match problem {
                RelayProblem::Format => Problem::Format,
                RelayProblem::HasCredentials => Problem::HasCredentials,
            },
        )
    })?;
    let relay_pin = validate_pin(input.relay_pin.trim())
        .map_err(|_| invalid(SettingsField::RelayPin, Problem::Format))?;
    let wss = relay
        .as_deref()
        .or(fallback_relay)
        .is_some_and(|relay| relay.to_ascii_lowercase().starts_with("wss://"));
    if relay_pin.is_some() && !wss {
        return Err(invalid(SettingsField::RelayPin, Problem::NeedsWss));
    }
    let relay_ca = validate_relay_ca(input.relay_ca.trim())?;
    if relay_ca.is_some() && !wss {
        return Err(invalid(SettingsField::RelayCa, Problem::NeedsWss));
    }
    let proxy = validate_proxy(input.proxy.trim())?;

    Ok(ConnectionSettings {
        label,
        relay,
        relay_pin,
        proxy,
        relay_ca,
        audit: input.audit,
    })
}

pub fn build_config(
    daemon_path: PathBuf,
    fallback_relay: Option<String>,
    settings: &ConnectionSettings,
    computer_name: Option<String>,
    adb_path: Option<PathBuf>,
) -> Option<DaemonConfig> {
    let relay = settings.relay.clone().or(fallback_relay)?;
    Some(DaemonConfig {
        daemon_path,
        relay,
        label: settings.label.clone().or(computer_name),
        adb_path,
        relay_pin: settings.relay_pin.clone(),
        relay_ca: settings.relay_ca.as_ref().map(PathBuf::from),
        proxy: settings.proxy.clone(),
        corporate: None,
        audit: settings.audit,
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
        relay_ca: settings.relay_ca.clone().unwrap_or_default(),
        audit: settings.audit,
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
    adb_path: Option<PathBuf>,
) -> ApplyOutcome {
    let checked = validate(input, fallback_relay.as_deref()).and_then(|settings| {
        settings
            .relay_ca
            .as_deref()
            .map_or(Ok(()), check_relay_ca)?;
        Ok(settings)
    });
    let settings = match checked {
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
    let config = build_config(
        daemon_path,
        fallback_relay,
        &settings,
        computer_name,
        adb_path,
    );
    let Some(supervisor) = supervisor else {
        return if config.is_some() {
            ApplyOutcome::Relaunching
        } else {
            ApplyOutcome::SavedForNextStart
        };
    };
    if !supervisor.can_stop() {
        return ApplyOutcome::SavedNotOwned;
    }

    let client = current_client(supervisor);
    let _ = tokio::time::timeout(Duration::from_secs(5), end_all_sessions(client)).await;
    let Some(config) = config else {
        // The relay was cleared: stop using the old one now, and come back up
        // on the no-relay page (BF-07).
        supervisor.stop().await;
        return ApplyOutcome::Relaunching;
    };
    match supervisor.restart_with(config).await {
        RestartOutcome::Restarting => ApplyOutcome::Applied,
        RestartOutcome::NotOwned => ApplyOutcome::SavedNotOwned,
    }
}

/// Corporate: only the computer name is the user's to change. The Solo
/// connection values in the same file are kept as they are.
pub async fn apply_label(
    store: &SettingsStore,
    supervisor: &Supervisor,
    label: &str,
    fallback_relay: Option<&str>,
    config_for: impl FnOnce(Option<String>) -> DaemonConfig,
) -> ApplyOutcome {
    let label = match validate_label(label) {
        Ok(label) => label,
        Err(error) => {
            return ApplyOutcome::Invalid {
                field: error.field,
                problem: error.problem,
            }
        }
    };
    let mut settings = store.load(fallback_relay);
    settings.label.clone_from(&label);
    if store.save(&settings).is_err() {
        return ApplyOutcome::SaveFailed;
    }
    if !supervisor.can_stop() {
        return ApplyOutcome::SavedNotOwned;
    }
    let client = current_client(supervisor);
    let _ = tokio::time::timeout(Duration::from_secs(5), end_all_sessions(client)).await;
    match supervisor.restart_with(config_for(label)).await {
        RestartOutcome::Restarting => ApplyOutcome::Applied,
        RestartOutcome::NotOwned => ApplyOutcome::SavedNotOwned,
    }
}
