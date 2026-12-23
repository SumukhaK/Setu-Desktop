//! DT-12 settings validation, store, config and apply tests (P16, AD-5, P17).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use setu_desktop::commands::corporate::{ensure_settings_allowed, MANAGED_SETTINGS};
use setu_desktop::commands::settings::{
    apply_label, apply_settings, build_config, settings_view, validate, ApplyOutcome, Problem,
    SettingsField, SettingsInput,
};
use setu_desktop::daemon::{
    read_attach_record, write_attach_record, DaemonConfig, DaemonState, Supervisor,
    SupervisorOptions, Workspace,
};
use setu_desktop::store::settings::{ConnectionSettings, SettingsStore};
use tokio::time::timeout;

const TEST_TIMEOUT: Duration = Duration::from_secs(5);
static ENV_LOCK: Mutex<()> = Mutex::new(());

struct FakeEnv {
    _lock: MutexGuard<'static, ()>,
}

impl Drop for FakeEnv {
    fn drop(&mut self) {
        std::env::remove_var("FAKE_DAEMON_ARGS_FILE");
        std::env::remove_var("FAKE_DAEMON_NO_READY");
        std::env::remove_var("FAKE_DAEMON_EXIT_AFTER_MS");
    }
}

fn lock_env() -> FakeEnv {
    FakeEnv {
        _lock: ENV_LOCK.lock().unwrap_or_else(PoisonError::into_inner),
    }
}

fn fake_daemon_path() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-setu-daemon"))
}

fn input(label: &str, relay: &str, pin: &str, proxy: &str) -> SettingsInput {
    SettingsInput {
        label: label.into(),
        relay: relay.into(),
        relay_pin: pin.into(),
        proxy: proxy.into(),
        relay_ca: String::new(),
        audit: false,
    }
}

fn empty() -> SettingsInput {
    input("", "", "", "")
}

fn invalid(input: &SettingsInput, fallback: Option<&str>) -> InvalidTuple {
    match validate(input, fallback) {
        Ok(_) => panic!("expected an invalid setting"),
        Err(invalid) => (invalid.field, invalid.problem),
    }
}

fn has_pair(argv: &[String], flag: &str, value: &str) -> bool {
    argv.windows(2)
        .any(|pair| pair[0] == flag && pair[1] == value)
}

type InvalidTuple = (SettingsField, Problem);

fn pin64() -> String {
    "0123456789abcdef".repeat(4)
}

fn fast_options() -> SupervisorOptions {
    SupervisorOptions {
        ready_timeout: Duration::from_millis(500),
        backoff_base: Duration::from_millis(20),
        backoff_max: Duration::from_millis(60),
    }
}

async fn wait_ready(rx: &mut tokio::sync::watch::Receiver<DaemonState>) -> (u64, u32, bool) {
    timeout(
        TEST_TIMEOUT,
        rx.wait_for(|state| matches!(state, DaemonState::Ready { .. })),
    )
    .await
    .expect("Ready in time")
    .expect("watch alive");
    let state = rx.borrow_and_update().clone();
    match state {
        DaemonState::Ready {
            generation,
            pid,
            attached,
            ..
        } => (generation, pid, attached),
        _ => panic!("expected Ready"),
    }
}

async fn wait_generation_above(
    rx: &mut tokio::sync::watch::Receiver<DaemonState>,
    generation: u64,
) -> (u64, u32) {
    timeout(TEST_TIMEOUT, rx.wait_for(move |state| {
        matches!(state, DaemonState::Ready { generation: g, .. } if *g > generation)
    }))
    .await
    .expect("new Ready in time")
    .expect("watch alive");
    let state = rx.borrow_and_update().clone();
    match state {
        DaemonState::Ready {
            generation, pid, ..
        } => (generation, pid),
        _ => panic!("expected Ready"),
    }
}

fn base_config() -> DaemonConfig {
    DaemonConfig {
        daemon_path: fake_daemon_path(),
        relay: "127.0.0.1:7000".into(),
        label: None,
        adb_path: None,
        relay_pin: None,
        relay_ca: None,
        proxy: None,
        corporate: None,
        audit: false,
    }
}

fn settings_file(state: &Path) -> PathBuf {
    state.join("desktop-settings.json")
}

#[test]
fn empty_input_is_all_none() {
    let settings = validate(&empty(), None).expect("empty is valid");
    assert!(settings == ConnectionSettings::default());
}

#[test]
fn label_length_and_control_characters_are_checked() {
    assert!(validate(&input(&"x".repeat(64), "", "", ""), None).is_ok());
    assert_eq!(
        invalid(&input(&"x".repeat(65), "", "", ""), None),
        (SettingsField::Label, Problem::TooLong)
    );
    assert_eq!(
        invalid(&input("a\u{7}b", "", "", ""), None),
        (SettingsField::Label, Problem::Format)
    );
}

#[test]
fn accepted_relay_forms() {
    for relay in [
        "wss://relay.example.test",
        "WS://10.0.0.5:7000/x",
        "relay.example.test:443",
        "[::1]:7000",
    ] {
        let settings = validate(&input("", relay, "", ""), None).expect(relay);
        assert_eq!(settings.relay.as_deref(), Some(relay.trim()));
    }
}

#[test]
fn rejected_relay_forms() {
    for relay in [
        "ftp://x",
        "wss://",
        "relay:0",
        "relay:65536",
        "relay",
        "wss://a b",
    ] {
        assert_eq!(
            invalid(&input("", relay, "", ""), None),
            (SettingsField::Relay, Problem::Format),
            "relay {relay:?}"
        );
    }
    let with_credentials = format!("wss://{}:{}@relay.example.test", "alice", "pw");
    assert_eq!(
        invalid(&input("", &with_credentials, "", ""), None),
        (SettingsField::Relay, Problem::HasCredentials)
    );
}

#[test]
fn pins_normalize_and_need_a_wss_relay() {
    let bare = pin64();
    let colonized = bare
        .as_bytes()
        .chunks(2)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or(""))
        .collect::<Vec<_>>()
        .join(":");
    let from_bare = validate(&input("", "wss://relay.example.test", &bare, ""), None).unwrap();
    let from_colons =
        validate(&input("", "wss://relay.example.test", &colonized, ""), None).unwrap();
    assert_eq!(from_bare.relay_pin.as_deref(), Some(bare.as_str()));
    assert!(from_colons == from_bare);

    assert_eq!(
        invalid(
            &input("", "wss://relay.example.test", &bare[..63], ""),
            None
        ),
        (SettingsField::RelayPin, Problem::Format)
    );
    let with_g = format!("g{}", &bare[1..]);
    assert_eq!(
        invalid(&input("", "wss://relay.example.test", &with_g, ""), None),
        (SettingsField::RelayPin, Problem::Format)
    );
    assert_eq!(
        invalid(&input("", "ws://relay.example.test", &bare, ""), None),
        (SettingsField::RelayPin, Problem::NeedsWss)
    );
    assert!(validate(&input("", "", &bare, ""), Some("wss://relay.example.test")).is_ok());
    assert_eq!(
        invalid(&input("", "", &bare, ""), Some("relay:7000")),
        (SettingsField::RelayPin, Problem::NeedsWss)
    );
}

#[test]
fn proxy_rules() {
    for proxy in ["http://proxy.example.test:8080", "https://p:3128/"] {
        assert!(validate(&input("", "", "", proxy), None).is_ok(), "{proxy}");
    }
    for proxy in [
        "socks5://p:1",
        "http://p",
        "http://p:8080/path",
        "http://p:8080//",
    ] {
        assert_eq!(
            invalid(&input("", "", "", proxy), None),
            (SettingsField::Proxy, Problem::Format),
            "proxy {proxy:?}"
        );
    }
    let with_credentials = format!("http://{}:{}@proxy.example.test:8080", "alice", "pw");
    assert_eq!(
        invalid(&input("", "", "", &with_credentials), None),
        (SettingsField::Proxy, Problem::HasCredentials)
    );
}

#[test]
fn the_first_field_in_rule_order_wins() {
    let with_credentials = format!("http://{}:{}@proxy.example.test:8080", "alice", "pw");
    let result = invalid(
        &input(&"x".repeat(65), "ftp://x", "bad", &with_credentials),
        None,
    );
    assert_eq!(result, (SettingsField::Label, Problem::TooLong));
    assert_eq!(
        invalid(&input("", "ftp://x", "bad", &with_credentials), None),
        (SettingsField::Relay, Problem::Format)
    );
    assert_eq!(
        invalid(&input("", "", "bad", &with_credentials), None),
        (SettingsField::RelayPin, Problem::Format)
    );
}

#[test]
fn build_config_prefers_settings_and_keeps_optional_flags() {
    let settings = ConnectionSettings {
        label: Some("Work laptop".into()),
        relay: Some("wss://relay.example.test".into()),
        relay_pin: Some("ab".repeat(32)),
        proxy: Some("http://proxy.example.test:8080".into()),
        relay_ca: None,
        audit: false,
    };
    let config = build_config(
        fake_daemon_path(),
        Some("127.0.0.1:7000".into()),
        &settings,
        Some("machine".into()),
        Some("sdk/adb".into()),
    )
    .expect("configured");
    assert_eq!(config.adb_path.as_deref(), Some(Path::new("sdk/adb")));
    assert_eq!(config.relay, "wss://relay.example.test");
    assert_eq!(config.label.as_deref(), Some("Work laptop"));
    let tmp = tempfile::tempdir().unwrap();
    let args = config.to_args(tmp.path());
    let as_strings: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert!(has_pair(&as_strings, "--relay-pin", &"ab".repeat(32)));
    assert!(has_pair(
        &as_strings,
        "--proxy",
        "http://proxy.example.test:8080"
    ));

    assert!(build_config(
        fake_daemon_path(),
        None,
        &ConnectionSettings::default(),
        None,
        None
    )
    .is_none());
    let fallback_label = build_config(
        fake_daemon_path(),
        Some("127.0.0.1:7000".into()),
        &ConnectionSettings::default(),
        Some("machine".into()),
        None,
    )
    .expect("fallback relay");
    assert_eq!(fallback_label.label.as_deref(), Some("machine"));
}

#[test]
fn settings_round_trip_and_invalid_files_load_default() {
    let tmp = tempfile::tempdir().unwrap();
    let state = Workspace::Solo.state_dir(tmp.path());
    let store = SettingsStore::new(&state);
    let settings = ConnectionSettings {
        label: Some("Desk".into()),
        relay: Some("wss://relay.example.test".into()),
        relay_pin: Some(pin64()),
        proxy: Some("http://proxy.example.test:8080".into()),
        relay_ca: None,
        audit: false,
    };
    store.save(&settings).unwrap();
    assert!(store.load(None) == settings);
    assert!(!settings_file(&state).with_extension("json.tmp").exists());

    std::fs::remove_file(settings_file(&state)).unwrap();
    assert!(store.load(None) == ConnectionSettings::default());

    std::fs::write(settings_file(&state), "not json").unwrap();
    assert!(store.load(None) == ConnectionSettings::default());

    std::fs::write(settings_file(&state), r#"{"version":2,"label":"x"}"#).unwrap();
    assert!(store.load(None) == ConnectionSettings::default());

    let credentialed = format!("http://{}:{}@proxy.example.test:8080", "alice", "pw");
    std::fs::write(
        settings_file(&state),
        format!(r#"{{"version":1,"proxy":"{credentialed}"}}"#),
    )
    .unwrap();
    assert!(store.load(None) == ConnectionSettings::default());
}

#[test]
fn pin_saved_for_the_built_in_wss_relay_survives_a_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let state = Workspace::Solo.state_dir(tmp.path());
    let store = SettingsStore::new(&state);
    let fallback = "wss://relay.example.test";
    let input = SettingsInput {
        label: "Desk".into(),
        relay: String::new(),
        relay_pin: pin64(),
        proxy: "http://proxy.example.test:8080".into(),
        relay_ca: String::new(),
        audit: false,
    };
    let settings = validate(&input, Some(fallback)).expect("pin for built-in wss relay");
    store.save(&settings).unwrap();

    // Same built-in relay at the next start: the pin, name and proxy all load.
    assert!(store.load(Some(fallback)) == settings);
    // The built-in relay is no longer wss: the pin can't apply, so nothing does.
    assert!(store.load(Some("relay.example.test:7000")) == ConnectionSettings::default());
}

#[tokio::test]
async fn without_a_supervisor_apply_relaunches_once_a_relay_is_known() {
    let tmp = tempfile::tempdir().unwrap();
    let state = Workspace::Solo.state_dir(tmp.path());
    let store = SettingsStore::new(&state);

    let invalid_outcome = apply_settings(
        &store,
        None,
        &input("", "ftp://x", "", ""),
        Some("127.0.0.1:7000".into()),
        fake_daemon_path(),
        None,
        None,
    )
    .await;
    assert_eq!(
        invalid_outcome,
        ApplyOutcome::Invalid {
            field: SettingsField::Relay,
            problem: Problem::Format
        }
    );
    assert!(!settings_file(&state).exists());

    let saved = apply_settings(
        &store,
        None,
        &input("Desk", "wss://relay.example.test", "", ""),
        Some("127.0.0.1:7000".into()),
        fake_daemon_path(),
        None,
        None,
    )
    .await;
    assert_eq!(saved, ApplyOutcome::Relaunching);
    assert_eq!(store.load(None).label.as_deref(), Some("Desk"));

    // Still no relay anywhere: a restart would change nothing.
    let no_relay = apply_settings(
        &store,
        None,
        &input("Bench", "", "", ""),
        None,
        fake_daemon_path(),
        None,
        None,
    )
    .await;
    assert_eq!(no_relay, ApplyOutcome::SavedForNextStart);
    assert_eq!(store.load(None).label.as_deref(), Some("Bench"));
}

#[tokio::test]
async fn applying_restarts_an_owned_daemon_with_the_new_argv() {
    let _env = lock_env();
    let tmp = tempfile::tempdir().unwrap();
    let app_data = tmp.path().to_path_buf();
    let state = Workspace::Solo.state_dir(&app_data);
    let args_file = tmp.path().join("args.jsonl");
    std::env::set_var("FAKE_DAEMON_ARGS_FILE", &args_file);

    let supervisor = Supervisor::start(Workspace::Solo, app_data, base_config(), fast_options());
    let mut rx = supervisor.subscribe();
    let (generation, _pid, _) = wait_ready(&mut rx).await;

    let store = SettingsStore::new(&state);
    let pin = pin64();
    let outcome = apply_settings(
        &store,
        Some(&supervisor),
        &input("Renamed", "wss://relay.example.test", &pin, ""),
        Some("127.0.0.1:7000".into()),
        fake_daemon_path(),
        None,
        None,
    )
    .await;
    assert_eq!(outcome, ApplyOutcome::Applied);

    let (new_generation, _) = wait_generation_above(&mut rx, generation).await;
    assert!(new_generation > generation);

    let text = std::fs::read_to_string(&args_file).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.len() >= 2, "second argv line missing: {text}");
    let second: Vec<String> = serde_json::from_str(lines[1]).unwrap();
    assert!(has_pair(&second, "--label", "Renamed"));
    assert!(has_pair(&second, "--relay-pin", &pin));
    assert!(has_pair(&second, "--relay", "wss://relay.example.test"));

    supervisor.stop().await;
}

#[tokio::test]
async fn clearing_the_relay_stops_the_owned_daemon_and_relaunches() {
    let _env = lock_env();
    let tmp = tempfile::tempdir().unwrap();
    let app_data = tmp.path().to_path_buf();
    let state = Workspace::Solo.state_dir(&app_data);
    let supervisor = Supervisor::start(Workspace::Solo, app_data, base_config(), fast_options());
    let mut rx = supervisor.subscribe();
    wait_ready(&mut rx).await;

    let store = SettingsStore::new(&state);
    let outcome = apply_settings(
        &store,
        Some(&supervisor),
        &empty(),
        None,
        fake_daemon_path(),
        None,
        None,
    )
    .await;
    let stopped = matches!(&*rx.borrow(), DaemonState::Stopped);
    supervisor.stop().await;

    assert_eq!(outcome, ApplyOutcome::Relaunching);
    assert!(stopped, "the old relay's daemon must not keep running");
    assert!(store.load(None).relay.is_none());
}

#[tokio::test]
async fn an_attached_daemon_is_saved_not_restarted() {
    let _env = lock_env();
    let tmp = tempfile::tempdir().unwrap();
    let app_data = tmp.path().to_path_buf();
    let state = Workspace::Solo.state_dir(&app_data);

    let owner = Supervisor::start(
        Workspace::Solo,
        app_data.clone(),
        base_config(),
        fast_options(),
    );
    let mut owner_rx = owner.subscribe();
    let (_owner_generation, _, _) = wait_ready(&mut owner_rx).await;
    // A record that names some other program: this daemon isn't ours to stop.
    let mut record = read_attach_record(&state).expect("record");
    record.pid = std::process::id();
    write_attach_record(&state, &record).expect("rewrite record");

    let attached = Supervisor::start(Workspace::Solo, app_data, base_config(), fast_options());
    let mut attached_rx = attached.subscribe();
    let (attached_generation, attached_pid, is_attached) = wait_ready(&mut attached_rx).await;
    assert!(is_attached);
    assert_eq!(attached_pid, std::process::id());

    let store = SettingsStore::new(&state);
    let outcome = apply_settings(
        &store,
        Some(&attached),
        &input("Renamed", "wss://relay.example.test", "", ""),
        Some("127.0.0.1:7000".into()),
        fake_daemon_path(),
        None,
        None,
    )
    .await;
    assert_eq!(outcome, ApplyOutcome::SavedNotOwned);
    match &*attached_rx.borrow() {
        DaemonState::Ready {
            generation,
            pid,
            attached,
            ..
        } => {
            assert_eq!(*generation, attached_generation);
            assert_eq!(*pid, attached_pid);
            assert!(attached);
        }
        _ => panic!("expected Ready"),
    }
    assert!(store.load(None).label.as_deref() == Some("Renamed"));

    owner.stop().await;
    attached.stop().await;
}

#[test]
fn corporate_settings_are_managed_by_the_organization() {
    assert_eq!(ensure_settings_allowed(true), Err(MANAGED_SETTINGS));
    assert_eq!(ensure_settings_allowed(false), Ok(()));
}

#[test]
fn settings_view_defaults_are_redacted_and_empty_when_absent() {
    let settings = ConnectionSettings {
        label: None,
        relay: None,
        relay_pin: None,
        proxy: None,
        relay_ca: None,
        audit: false,
    };
    let view = settings_view(&settings, Some("wss://relay.example.test"), Some("machine"));
    assert_eq!(view.label, "");
    assert_eq!(view.relay, "");
    assert_eq!(view.relay_pin, "");
    assert_eq!(view.proxy, "");
    assert_eq!(view.default_label.as_deref(), Some("machine"));
    assert_eq!(
        view.default_relay.as_deref(),
        Some("wss://relay.example.test")
    );
}

#[tokio::test]
async fn a_corporate_name_change_restarts_the_daemon_and_keeps_the_solo_relay() {
    let _env = lock_env();
    let tmp = tempfile::tempdir().unwrap();
    let app_data = tmp.path().to_path_buf();
    let args_file = tmp.path().join("args.jsonl");
    std::env::set_var("FAKE_DAEMON_ARGS_FILE", &args_file);
    let store = SettingsStore::new(&Workspace::Solo.state_dir(&app_data));
    let solo = validate(&input("Old", "wss://solo.example.test", "", ""), None)
        .unwrap_or_else(|_| panic!("valid settings"));
    store.save(&solo).unwrap();

    let supervisor = Supervisor::start(Workspace::Solo, app_data, base_config(), fast_options());
    let mut rx = supervisor.subscribe();
    let (generation, _, _) = wait_ready(&mut rx).await;

    let rejected = apply_label(&store, &supervisor, &"x".repeat(65), None, |_| {
        panic!("a rejected name never restarts the daemon")
    })
    .await;
    assert_eq!(
        rejected,
        ApplyOutcome::Invalid {
            field: SettingsField::Label,
            problem: Problem::TooLong
        }
    );

    let outcome = apply_label(&store, &supervisor, "  Lab bench ", None, |label| {
        DaemonConfig {
            label,
            ..base_config()
        }
    })
    .await;
    assert_eq!(outcome, ApplyOutcome::Applied);
    wait_generation_above(&mut rx, generation).await;
    supervisor.stop().await;

    let text = std::fs::read_to_string(&args_file).unwrap();
    let last: Vec<String> = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert!(has_pair(&last, "--label", "Lab bench"));
    let saved = store.load(None);
    assert_eq!(saved.label.as_deref(), Some("Lab bench"));
    assert_eq!(saved.relay.as_deref(), Some("wss://solo.example.test"));
}

#[test]
fn a_relay_ca_needs_wss_and_an_absolute_path() {
    let ca = std::env::temp_dir().join("relay-ca.pem");
    let with = |relay: &str, relay_ca: &str| SettingsInput {
        relay_ca: relay_ca.into(),
        ..input("", relay, "", "")
    };
    let ca = ca.to_string_lossy().into_owned();
    let saved = validate(&with("wss://relay.example:7000", &format!(" {ca} ")), None).ok();
    assert_eq!(saved.and_then(|saved| saved.relay_ca), Some(ca.clone()));
    assert!(validate(&with("", &ca), Some("wss://built-in.example")).is_ok());
    assert_eq!(
        invalid(&with("relay.example:7000", &ca), None),
        (SettingsField::RelayCa, Problem::NeedsWss)
    );
    assert_eq!(
        invalid(&with("wss://relay.example:7000", "relay-ca.pem"), None),
        (SettingsField::RelayCa, Problem::Unreadable)
    );
}

#[tokio::test]
async fn apply_reads_the_relay_ca_and_a_later_loss_keeps_the_other_settings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let store = SettingsStore::new(dir.path());
    let ca = dir.path().join("relay-ca.pem");
    let input = SettingsInput {
        relay_ca: ca.to_string_lossy().into_owned(),
        audit: true,
        ..input("Desk", "wss://relay.example:7000", "", "")
    };
    let apply = || apply_settings(&store, None, &input, None, fake_daemon_path(), None, None);
    let refused = |problem| ApplyOutcome::Invalid {
        field: SettingsField::RelayCa,
        problem,
    };

    assert_eq!(apply().await, refused(Problem::Unreadable));
    std::fs::write(&ca, "not a certificate").expect("write");
    assert_eq!(apply().await, refused(Problem::Format));
    assert!(!settings_file(dir.path()).exists(), "nothing was saved");

    std::fs::write(&ca, "-----BEGIN CERTIFICATE-----\n").expect("write");
    assert_eq!(apply().await, ApplyOutcome::Relaunching);

    std::fs::remove_file(&ca).expect("remove");
    let loaded = store.load(None);
    assert_eq!(loaded.relay.as_deref(), Some("wss://relay.example:7000"));
    assert_eq!(loaded.label.as_deref(), Some("Desk"));
    assert!(loaded.audit);
    let config = build_config(fake_daemon_path(), None, &loaded, None, None).expect("config");
    assert_eq!(config.relay_ca, Some(ca));
    assert!(config.audit);
}

#[test]
fn a_settings_file_from_before_these_fields_still_loads() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(
        settings_file(dir.path()),
        r#"{"version":1,"label":"Desk","relay":"127.0.0.1:7000","relay_pin":null,"proxy":null}"#,
    )
    .expect("write");
    let loaded = SettingsStore::new(dir.path()).load(None);
    assert_eq!(loaded.relay.as_deref(), Some("127.0.0.1:7000"));
    assert_eq!(loaded.relay_ca, None);
    assert!(!loaded.audit, "audit is off unless the user turns it on");
}
