//! Real-SDK smoke test. It needs SETU_E2E_BIN_DIR with `setu` and
//! `setu-daemon` built from Setu-SDK v1.1.0; otherwise it reports a skip.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use setu_desktop::commands::audit::{
    audit_status, export_report, AuditOutcome, ExportInput, ExportOutcome, Integrity, ReportFormat,
};
use setu_desktop::commands::session::{connect_with_device, stop_session, StopOutcome};
use setu_desktop::commands::{
    connect_with_code, device_presence, forget_device, list_devices, set_nickname, ConnectOutcome,
    ForgetOutcome, ListOutcome, NicknameOutcome, PendingConnect, PresenceOutcome, PresenceRow,
};
use setu_desktop::daemon::{
    connect_authenticated, parse as parse_ready, DaemonConfig, DaemonState, Supervisor,
    SupervisorOptions, Workspace,
};
use setu_desktop::events::{self, HubEvent, HubMessage};
use setu_desktop::rpc::RpcClient;
use setu_desktop::store::nicknames::NicknameStore;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream as AsyncTcpStream;
use tokio::sync::mpsc;
use tokio::time::timeout;

const STEP: Duration = Duration::from_secs(15);
// The SDK's default dead-peer detection is 20 s before a path_down, so a hub
// wait needs to span that window rather than just the relay outage itself.
const HUB_WAIT: Duration = Duration::from_secs(30);
const WHOLE: Duration = Duration::from_secs(55);

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free loopback port");
    let port = listener.local_addr().expect("listener address").port();
    drop(listener);
    port
}

type CodeChannel = Arc<Mutex<std::sync::mpsc::Receiver<(String, String)>>>;

/// Kills the child on every exit path, including a panic.
struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Echoes every 24-byte frame the agent sends through the ADB tunnel.
fn start_echo() -> (SocketAddr, std::sync::mpsc::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind echo server");
    let addr = listener.local_addr().expect("echo address");
    let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if stop_rx.try_recv().is_ok() {
                break;
            }
            let Ok(mut stream) = stream else {
                break;
            };
            std::thread::spawn(move || loop {
                let mut frame = [0u8; 24];
                if stream.read_exact(&mut frame).is_err() || stream.write_all(&frame).is_err() {
                    break;
                }
            });
        }
    });

    (addr, stop_tx)
}

fn start_relay(bin_dir: &Path, port: u16, state: &Path) -> ChildGuard {
    let args = [
        "relay",
        "--listen",
        &format!("127.0.0.1:{port}"),
        "--state",
        state.to_str().expect("utf-8 state path"),
    ];
    let child = Command::new(bin_dir.join("setu"))
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start setu relay");
    ChildGuard(child)
}

fn start_device(
    bin_dir: &Path,
    relay_port: u16,
    echo_port: u16,
    state: &Path,
) -> (ChildGuard, CodeChannel) {
    let args = [
        "device",
        "--relay",
        &format!("127.0.0.1:{relay_port}"),
        "--adbd",
        &format!("127.0.0.1:{echo_port}"),
        "--name",
        "phone",
        "--state",
        state.to_str().expect("utf-8 state path"),
    ];
    let mut child = Command::new(bin_dir.join("setu"))
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start setu device agent");
    let stdout = child.stdout.take().expect("agent stdout");
    let (code_tx, code_rx) = std::sync::mpsc::channel::<(String, String)>();

    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(event) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if event.get("event").and_then(|value| value.as_str()) != Some("pairing_code") {
                continue;
            }
            let code = event.get("code").and_then(|value| value.as_str());
            let device_id = event.get("device_id").and_then(|value| value.as_str());
            if let (Some(code), Some(device_id)) = (code, device_id) {
                // The agent rotates a code after a failed attempt or a relay
                // reconnect; the newest one is the one the relay knows.
                if code_tx
                    .send((code.to_owned(), device_id.to_owned()))
                    .is_err()
                {
                    break;
                }
            }
        }
    });

    (ChildGuard(child), Arc::new(Mutex::new(code_rx)))
}

fn ready_client(supervisor: &Supervisor) -> Option<RpcClient> {
    match &*supervisor.subscribe().borrow() {
        DaemonState::Ready { client, .. } => Some(client.clone()),
        _ => None,
    }
}

async fn next_hub(rx: &mut mpsc::UnboundedReceiver<HubMessage>) -> HubMessage {
    timeout(HUB_WAIT, rx.recv())
        .await
        .expect("a hub message in time")
        .expect("the hub channel is open")
}

fn cnxn_header() -> [u8; 24] {
    let words: [u32; 6] = [
        0x4e58_4e43,
        0x0100_0000,
        4096,
        0,
        0,
        0x4e58_4e43 ^ 0xffff_ffff,
    ];
    let mut header = [0u8; 24];
    for (index, word) in words.iter().enumerate() {
        header[index * 4..index * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    header
}

/// Path events are per tunnel, and a tunnel exists only while an ADB TCP
/// connection to `adb_addr` is open. Keep one connection open across the
/// outage, as adb does, or the daemon has no tunnel to report as down.
async fn open_tunnel(addr: SocketAddr) -> AsyncTcpStream {
    timeout(STEP, AsyncTcpStream::connect(addr))
        .await
        .expect("connect to adb_addr in time")
        .expect("connect to adb_addr")
}

async fn roundtrip(stream: &mut AsyncTcpStream) {
    let header = cnxn_header();
    timeout(STEP, stream.write_all(&header))
        .await
        .expect("write the header in time")
        .expect("write the header");
    let mut reply = [0u8; 24];
    timeout(STEP, stream.read_exact(&mut reply))
        .await
        .expect("read the echo in time")
        .expect("read the echo");
    assert_eq!(reply, header, "the tunnel must echo the 24-byte header");
}

#[tokio::test(flavor = "multi_thread")]
async fn real_daemon_smoke_test() {
    let Ok(bin_dir) = std::env::var("SETU_E2E_BIN_DIR") else {
        println!("SETU_E2E_BIN_DIR not set; skipping real-daemon smoke test");
        return;
    };
    timeout(WHOLE, run(PathBuf::from(bin_dir)))
        .await
        .expect("the smoke test finishes in under 55 seconds");
}

async fn run(bin_dir: PathBuf) {
    let tmp = TempDir::new().expect("a temporary workspace");
    let relay_port = free_port();
    let (echo_addr, echo_stop) = start_echo();
    let relay_state = tmp.path().join("relay");
    let device_state = tmp.path().join("device");
    std::fs::create_dir_all(&relay_state).expect("relay state dir");
    std::fs::create_dir_all(&device_state).expect("device state dir");

    let mut relay = Some(start_relay(&bin_dir, relay_port, &relay_state));
    let (device, codes) = start_device(&bin_dir, relay_port, echo_addr.port(), &device_state);
    let first_codes = Arc::clone(&codes);
    let (mut code, device_id) = timeout(
        Duration::from_secs(10),
        tokio::task::spawn_blocking(move || {
            let receiver = first_codes.lock().expect("pairing code channel");
            receiver.recv()
        }),
    )
    .await
    .expect("a pairing code from the phone agent")
    .expect("the agent stdout channel is open")
    .expect("a code and device id");

    let app_data = tmp.path().join("appdata");
    let config = DaemonConfig {
        daemon_path: bin_dir.join("setu-daemon"),
        relay: format!("127.0.0.1:{relay_port}"),
        label: Some("e2e".to_owned()),
        adb_path: None,
        relay_pin: None,
        relay_ca: None,
        proxy: None,
        corporate: None,
        audit: false,
    };
    let supervisor = Supervisor::start(
        Workspace::Solo,
        app_data.clone(),
        config,
        SupervisorOptions::default(),
    );
    let mut states = supervisor.subscribe();
    timeout(STEP, async {
        loop {
            if matches!(&*states.borrow_and_update(), DaemonState::Ready { .. }) {
                break;
            }
            states.changed().await.expect("the supervisor is alive");
        }
    })
    .await
    .expect("the daemon reaches Ready");

    let (_hub, mut messages) =
        events::start(supervisor.subscribe(), Workspace::Solo.state_dir(&app_data));
    match next_hub(&mut messages).await {
        HubMessage::Snapshot { sessions, .. } => {
            assert!(sessions.is_empty(), "a fresh daemon has no sessions");
        }
        other => panic!("expected the first snapshot, got {other:?}"),
    }

    // The agent rotates a code after a reconnect; pair with the newest one.
    tokio::time::sleep(Duration::from_millis(100)).await;
    {
        let receiver = codes.lock().expect("pairing code channel");
        while let Ok((newer, _)) = receiver.try_recv() {
            code = newer;
        }
    }

    let pending = PendingConnect::default();
    let outcome = timeout(
        STEP,
        connect_with_code(ready_client(&supervisor), &code, &pending),
    )
    .await
    .expect("pairing finishes");
    let (session_id, addr) = match outcome {
        ConnectOutcome::Connected {
            session_id,
            adb_addr,
            ..
        } => {
            let addr = adb_addr
                .parse::<SocketAddr>()
                .expect("a loopback ADB endpoint");
            assert!(addr.ip().is_loopback());
            (session_id, addr)
        }
        other => panic!("expected Connected, got {other:?}"),
    };

    let mut seen = std::collections::HashSet::new();
    timeout(STEP, async {
        while seen.len() < 2 {
            match next_hub(&mut messages).await {
                HubMessage::Event {
                    event: HubEvent::Listening { session, .. },
                    ..
                } if session == session_id => {
                    seen.insert("listening");
                }
                HubMessage::Event {
                    event: HubEvent::SessionUp { session, .. },
                    ..
                } if session == session_id => {
                    seen.insert("session_up");
                }
                _ => {}
            }
        }
    })
    .await
    .expect("Listening and SessionUp for the paired session");

    let mut tunnel = open_tunnel(addr).await;
    roundtrip(&mut tunnel).await;

    // The relay disappears for four seconds, then returns on the same port.
    relay.take().expect("a running relay");
    tokio::time::sleep(Duration::from_secs(4)).await;
    let _relay_after_outage = start_relay(&bin_dir, relay_port, &relay_state);

    let mut down_tunnel: Option<String> = None;
    timeout(Duration::from_secs(35), async {
        loop {
            match next_hub(&mut messages).await {
                HubMessage::Event {
                    event: HubEvent::PathDown { tunnel_id, .. },
                    ..
                } => {
                    if down_tunnel.is_none() {
                        down_tunnel = Some(tunnel_id);
                    }
                }
                HubMessage::Event {
                    event:
                        HubEvent::PathUp {
                            tunnel_id,
                            transport,
                            ..
                        },
                    ..
                } if down_tunnel.as_deref() == Some(tunnel_id.as_str()) => {
                    assert_eq!(transport, "relay-tcp", "the path rejoined over TCP");
                    break;
                }
                _ => {}
            }
        }
    })
    .await
    .expect("PathDown then PathUp on one tunnel id");
    roundtrip(&mut tunnel).await;
    drop(tunnel);

    let stopped = timeout(STEP, stop_session(ready_client(&supervisor), &session_id))
        .await
        .expect("session.stop finishes");
    assert_eq!(stopped, StopOutcome::Stopped);
    timeout(Duration::from_secs(5), async {
        loop {
            if let HubMessage::Event {
                event: HubEvent::SessionDown { session, abnormal },
                ..
            } = next_hub(&mut messages).await
            {
                if session == session_id {
                    assert!(!abnormal, "a normal stop is not abnormal");
                    break;
                }
            }
        }
    })
    .await
    .expect("SessionDown for the stopped session");

    let store = NicknameStore::new(&Workspace::Solo.state_dir(&app_data));
    assert_eq!(
        set_nickname(&store, &device_id, "  E2E "),
        NicknameOutcome::Saved {
            nickname: Some("E2E".to_owned())
        }
    );
    match timeout(STEP, list_devices(ready_client(&supervisor), &store))
        .await
        .expect("devices.list finishes")
    {
        ListOutcome::Listed { devices } => {
            assert_eq!(devices.len(), 1, "one pinned device");
            assert_eq!(devices[0].device_id, device_id);
            assert_eq!(devices[0].nickname.as_deref(), Some("E2E"));
        }
        other => panic!("expected Listed, got {other:?}"),
    }

    let pending = PendingConnect::default();
    let second = timeout(
        STEP,
        connect_with_device(ready_client(&supervisor), &device_id, &pending),
    )
    .await
    .expect("device connect finishes");
    let second_id = match second {
        ConnectOutcome::Connected { session_id, .. } => session_id,
        other => panic!("expected Connected by device, got {other:?}"),
    };
    assert_eq!(
        timeout(STEP, stop_session(ready_client(&supervisor), &second_id))
            .await
            .expect("second stop finishes"),
        StopOutcome::Stopped
    );

    assert_eq!(
        timeout(
            STEP,
            forget_device(ready_client(&supervisor), &device_id, &store)
        )
        .await
        .expect("forget finishes"),
        ForgetOutcome::Forgotten
    );
    assert_eq!(
        timeout(
            STEP,
            forget_device(ready_client(&supervisor), &device_id, &store)
        )
        .await
        .expect("second forget finishes"),
        ForgetOutcome::NotPaired
    );
    match timeout(STEP, list_devices(ready_client(&supervisor), &store))
        .await
        .expect("devices.list after forget finishes")
    {
        ListOutcome::Listed { devices } => assert!(devices.is_empty()),
        other => panic!("expected an empty Listed, got {other:?}"),
    }
    let pending = PendingConnect::default();
    assert_eq!(
        timeout(
            STEP,
            connect_with_device(ready_client(&supervisor), &device_id, &pending),
        )
        .await
        .expect("connect after forget finishes"),
        ConnectOutcome::NotPaired
    );

    supervisor.stop().await;
    let _ = echo_stop.send(());
    drop(device);
}
#[tokio::test(flavor = "multi_thread")]
async fn real_daemon_audit_chain_states() {
    let Ok(bin_dir) = std::env::var("SETU_E2E_BIN_DIR") else {
        println!("SETU_E2E_BIN_DIR not set; skipping real-daemon audit test");
        return;
    };
    timeout(WHOLE, run_audit(PathBuf::from(bin_dir)))
        .await
        .expect("the audit e2e finishes in time");
}

async fn run_audit(bin_dir: PathBuf) {
    let tmp = TempDir::new().expect("audit temp workspace");
    let state = tmp.path().join("audit-state");
    std::fs::create_dir_all(&state).expect("audit state dir");
    let mut child = Command::new(bin_dir.join("setu-daemon"))
        .args([
            "--listen",
            "127.0.0.1:0",
            "--state",
            state.to_str().expect("utf-8 state path"),
            "--relay",
            "127.0.0.1:9",
            "--audit",
            "on",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start setu-daemon with audit on");
    let stdout = child.stdout.take().expect("daemon stdout");
    let _guard = ChildGuard(child);
    let line = tokio::task::spawn_blocking(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read daemon_ready");
        line
    })
    .await
    .expect("ready line task");
    let ready = parse_ready(line.trim()).expect("daemon_ready parses");
    let (client, _notifications) = timeout(STEP, connect_authenticated(ready.listen, &state))
        .await
        .expect("audit connect finishes")
        .expect("audit connect succeeds");

    match timeout(STEP, audit_status(Some(client.clone())))
        .await
        .expect("audit status finishes")
    {
        AuditOutcome::Status { chain, .. } => assert_eq!(chain.integrity, Integrity::Verified),
        other => panic!("expected a verified status, got {other:?}"),
    }

    let key_path = state.join("audit-anchor.key");
    let key = std::fs::read(&key_path).expect("anchor key exists");
    std::fs::remove_file(&key_path).expect("remove anchor key");
    match timeout(STEP, audit_status(Some(client.clone())))
        .await
        .expect("audit status finishes")
    {
        AuditOutcome::Status { chain, .. } => {
            assert_eq!(chain.integrity, Integrity::Unverified);
            assert!(!chain.warnings.is_empty(), "expected a key warning");
        }
        other => panic!("expected unverified, got {other:?}"),
    }
    std::fs::write(&key_path, key).expect("restore anchor key");
    match timeout(STEP, audit_status(Some(client.clone())))
        .await
        .expect("audit status finishes")
    {
        AuditOutcome::Status { chain, .. } => assert_eq!(chain.integrity, Integrity::Verified),
        other => panic!("expected verified again, got {other:?}"),
    }

    std::fs::write(state.join("audit.anchor"), "{\"version\":1}").expect("tamper anchor");
    match timeout(STEP, audit_status(Some(client.clone())))
        .await
        .expect("audit status finishes")
    {
        AuditOutcome::Status { chain, .. } => assert_eq!(chain.integrity, Integrity::Tampered),
        other => panic!("expected tampered, got {other:?}"),
    }

    let downloads = TempDir::new().expect("export temp dir");
    let outcome = timeout(
        STEP,
        export_report(
            Some(client),
            downloads.path(),
            &ExportInput {
                format: ReportFormat::Csv,
                since: "".into(),
                until: "".into(),
            },
            1234,
        ),
    )
    .await
    .expect("audit export finishes");
    let ExportOutcome::Saved { path, .. } = outcome else {
        panic!("expected a saved CSV, got {outcome:?}");
    };
    let text = std::fs::read_to_string(&path).expect("exported CSV");
    assert!(
        text.starts_with("seq,ts,event,role,user,token_id,device,session,transport,op,path,command,sha256,bytes_up,bytes_down,duration_ms,result,reason,prev_event_hash,event_hash"),
        "unexpected CSV header: {text}"
    );
}

// ---------------------------------------------------------------------------
// DT-14 corporate: identity file watch, token rotation and rejection (P12).
// ---------------------------------------------------------------------------

fn sdk_bin(bin_dir: &Path, name: &str) -> PathBuf {
    if cfg!(windows) {
        bin_dir.join(format!("{name}.exe"))
    } else {
        bin_dir.join(name)
    }
}

fn testidp(bin_dir: &Path, args: &[&str]) -> String {
    let output = Command::new(sdk_bin(bin_dir, "genadb-testidp"))
        .args(args)
        .output()
        .expect("run genadb-testidp");
    assert!(
        output.status.success(),
        "genadb-testidp {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn issue_token(bin_dir: &Path, idp_dir: &Path, key: &str, ttl: &str) -> String {
    testidp(
        bin_dir,
        &[
            "issue",
            "--dir",
            idp_dir.to_str().expect("utf-8 idp path"),
            "--sub",
            "alice",
            "--typ",
            "user",
            "--key",
            key,
            "--ttl",
            ttl,
        ],
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn real_daemon_corporate_rotation() {
    let Ok(bin_dir) = std::env::var("SETU_E2E_BIN_DIR") else {
        println!("SETU_E2E_BIN_DIR not set; skipping real-daemon corporate test");
        return;
    };
    let bin_dir = PathBuf::from(bin_dir);
    if !sdk_bin(&bin_dir, "genadb-testidp").exists() {
        println!("genadb-testidp not built; skipping real-daemon corporate test");
        return;
    }
    timeout(Duration::from_secs(120), run_corporate(bin_dir))
        .await
        .expect("the corporate e2e finishes in time");
}

async fn run_corporate(bin_dir: PathBuf) {
    let tmp = TempDir::new().expect("corporate temp workspace");
    let state = tmp.path().join("corp-state");
    let idp_dir = tmp.path().join("idp");
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::create_dir_all(&idp_dir).expect("idp dir");

    testidp(
        &bin_dir,
        &[
            "init",
            "--dir",
            idp_dir.to_str().expect("utf-8 idp path"),
            "--relay-id",
            "e2e-relay",
            "--grant",
            "alice:dev-A",
        ],
    );
    let policy = idp_dir.join("policy.json");
    let identity = state.join("identity.jwt");

    let spawn = |identity: &Path| {
        let child = Command::new(sdk_bin(&bin_dir, "setu-daemon"))
            .args([
                "--listen",
                "127.0.0.1:0",
                "--state",
                state.to_str().expect("utf-8 state path"),
                "--mode",
                "corporate",
                "--identity-file",
                identity.to_str().expect("utf-8 identity path"),
                "--policy",
                policy.to_str().expect("utf-8 policy path"),
                "--relay",
                "127.0.0.1:9",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("start corporate setu-daemon");
        child
    };

    // A missing identity file exits the daemon.
    let missing = tmp.path().join("missing.jwt");
    let mut child = spawn(&missing);
    let status = tokio::task::spawn_blocking(move || child.wait())
        .await
        .expect("wait task")
        .expect("wait");
    assert!(!status.success(), "a missing identity file must exit");

    // An empty file is accepted; the daemon is ready and the key is readable
    // before any token exists.
    std::fs::write(&identity, "").expect("empty identity file");
    let mut child = spawn(&identity);
    let stdout = child.stdout.take().expect("daemon stdout");
    let guard = ChildGuard(child);
    let line = tokio::task::spawn_blocking(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read daemon_ready");
        line
    })
    .await
    .expect("ready line task");
    let ready = parse_ready(line.trim()).expect("daemon_ready parses");
    let (control, _notifications) = timeout(STEP, connect_authenticated(ready.listen, &state))
        .await
        .expect("corporate connect finishes")
        .expect("corporate connect succeeds");
    let key = timeout(STEP, control.call("identity.public_key", None))
        .await
        .expect("identity.public_key finishes")
        .expect("identity.public_key succeeds")["public_key"]
        .as_str()
        .expect("public key")
        .to_owned();
    assert_eq!(key.len(), 43, "base64url Ed25519 public key");

    // The hub gets its own connection, as AD-10 requires.
    let (_states_tx, states_rx) = tokio::sync::watch::channel(DaemonState::Ready {
        client: control.clone(),
        listen: ready.listen,
        generation: 1,
        pid: 0,
        attached: true,
    });
    let (_hub, mut messages) = events::start(states_rx, state.clone());
    match next_hub(&mut messages).await {
        HubMessage::Snapshot { sessions, .. } => assert!(sessions.is_empty()),
        other => panic!("expected the first snapshot, got {other:?}"),
    }

    let first = issue_token(&bin_dir, &idp_dir, &key, "600");
    let info = timeout(
        STEP,
        control.call(
            "auth.set_token",
            Some(serde_json::json!({ "token": first })),
        ),
    )
    .await
    .expect("set_token finishes")
    .expect("set_token succeeds");
    assert_eq!(info["subject"], "alice");
    assert!(info["expires_at"]
        .as_str()
        .is_some_and(|exp| !exp.is_empty()));

    // `auth.set_token` itself emits token_updated; consume it so the file
    // rotation below is the next credential event.
    timeout(Duration::from_secs(10), async {
        loop {
            if let HubMessage::Event {
                event: HubEvent::TokenUpdated { .. },
                ..
            } = next_hub(&mut messages).await
            {
                return;
            }
        }
    })
    .await
    .expect("the set_token event");

    // A rewritten identity file rotates live: token_updated within 10 s.
    let second = issue_token(&bin_dir, &idp_dir, &key, "601");
    std::fs::write(&identity, &second).expect("rotate the identity file");
    let updated = timeout(Duration::from_secs(10), async {
        loop {
            if let HubMessage::Event {
                event:
                    HubEvent::TokenUpdated {
                        subject,
                        expires_at,
                    },
                ..
            } = next_hub(&mut messages).await
            {
                return (subject, expires_at);
            }
        }
    })
    .await
    .expect("token_updated in 10 s");
    assert_eq!(updated.0, "alice");
    assert!(!updated.1.is_empty());
    let serialized = serde_json::to_string(&HubEvent::TokenUpdated {
        subject: updated.0.clone(),
        expires_at: updated.1.clone(),
    })
    .expect("json");
    assert!(
        !serialized.contains("token_id"),
        "token_id must not cross: {serialized}"
    );
    timeout(STEP, control.call("version", None))
        .await
        .expect("version finishes")
        .expect("the daemon stays alive");

    // Rewriting the same content emits nothing.
    std::fs::write(&identity, &second).expect("same content");
    assert!(
        timeout(Duration::from_secs(6), messages.recv())
            .await
            .is_err(),
        "the same identity content must not emit"
    );

    // A malformed file is rejected with a field-free typed event.
    std::fs::write(&identity, "not-a-jwt").expect("bad identity");
    timeout(Duration::from_secs(10), async {
        loop {
            if let HubMessage::Event {
                event: HubEvent::IdentityRejected,
                ..
            } = next_hub(&mut messages).await
            {
                return;
            }
        }
    })
    .await
    .expect("identity_rejected in 10 s");

    // The old token still works after the rejected file.
    timeout(
        STEP,
        control.call(
            "auth.set_token",
            Some(serde_json::json!({ "token": second })),
        ),
    )
    .await
    .expect("old token finishes")
    .expect("the old token is still accepted");

    // An expired token is -32016.
    let expired = issue_token(&bin_dir, &idp_dir, &key, "-60");
    let error = timeout(
        STEP,
        control.call(
            "auth.set_token",
            Some(serde_json::json!({ "token": expired })),
        ),
    )
    .await
    .expect("expired set_token finishes")
    .expect_err("an expired token is rejected");
    assert_eq!(error.code(), Some(-32016));

    drop(guard);
}

// ---------------------------------------------------------------------------
// DT-15 corporate presence: granted devices, online/offline and revocation (P08).
// ---------------------------------------------------------------------------

fn start_corporate_relay(bin_dir: &Path, port: u16, state: &Path, policy: &Path) -> ChildGuard {
    start_corporate_relay_with_admin(bin_dir, port, state, policy, None)
}

fn start_corporate_relay_with_admin(
    bin_dir: &Path,
    port: u16,
    state: &Path,
    policy: &Path,
    admin: Option<(u16, &str)>,
) -> ChildGuard {
    let mut args = vec![
        "relay".to_owned(),
        "--mode".to_owned(),
        "corporate".to_owned(),
        "--policy".to_owned(),
        policy.to_string_lossy().into_owned(),
        "--listen".to_owned(),
        format!("127.0.0.1:{port}"),
        "--state".to_owned(),
        state.to_string_lossy().into_owned(),
    ];
    if let Some((admin_port, admin_token)) = admin {
        args.extend([
            "--admin".to_owned(),
            format!("127.0.0.1:{admin_port}"),
            "--admin-token".to_owned(),
            admin_token.to_owned(),
        ]);
    }
    let child = Command::new(sdk_bin(bin_dir, "setu"))
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start corporate setu relay");
    ChildGuard(child)
}

async fn wait_for_relay(port: u16) {
    timeout(Duration::from_secs(10), async {
        loop {
            if AsyncTcpStream::connect(("127.0.0.1", port)).await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the corporate relay listens in 10 s");
}

fn issue_device_token(bin_dir: &Path, idp_dir: &Path, device: &str, key: &str) -> String {
    testidp(
        bin_dir,
        &[
            "issue",
            "--dir",
            idp_dir.to_str().expect("utf-8 idp path"),
            "--sub",
            device,
            "--typ",
            "device",
            "--key",
            key,
        ],
    )
}

fn keygen(bin_dir: &Path, state: &Path) -> String {
    let output = Command::new(sdk_bin(bin_dir, "setu"))
        .args([
            "keygen",
            "--state",
            state.to_str().expect("utf-8 device state path"),
        ])
        .output()
        .expect("run setu keygen");
    assert!(
        output.status.success(),
        "setu keygen failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find_map(|value| {
            value
                .get("pubkey")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        })
        .expect("keygen prints a pubkey")
}

async fn poll_presence<F>(
    client: &RpcClient,
    store: &NicknameStore,
    mut ready: F,
) -> Vec<PresenceRow>
where
    F: FnMut(&[PresenceRow]) -> bool,
{
    timeout(Duration::from_secs(15), async {
        loop {
            if let PresenceOutcome::Listed { devices } =
                device_presence(Some(client.clone()), store).await
            {
                if ready(&devices) {
                    return devices;
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("presence reaches the expected state in 15 s")
}

#[tokio::test(flavor = "multi_thread")]
async fn real_daemon_corporate_presence() {
    let Ok(bin_dir) = std::env::var("SETU_E2E_BIN_DIR") else {
        println!("SETU_E2E_BIN_DIR not set; skipping real-daemon corporate presence test");
        return;
    };
    let bin_dir = PathBuf::from(bin_dir);
    if !sdk_bin(&bin_dir, "genadb-testidp").exists() {
        println!("genadb-testidp not built; skipping real-daemon corporate presence test");
        return;
    }
    timeout(Duration::from_secs(150), run_presence(bin_dir))
        .await
        .expect("the corporate presence e2e finishes in time");
}

async fn admin_revoke(admin_port: u16, admin_token: &str, device: &str) -> String {
    let authorization = format!("Authorization: Bearer {admin_token}");
    let body = serde_json::json!({ "device": device }).to_string();
    timeout(STEP, async {
        loop {
            if let Ok(mut stream) = AsyncTcpStream::connect(("127.0.0.1", admin_port)).await {
                let request = format!(
                    "POST /v1/revoke HTTP/1.1\r\nHost: 127.0.0.1\r\n{authorization}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                if stream.write_all(request.as_bytes()).await.is_ok() {
                    let mut response = String::new();
                    if stream.read_to_string(&mut response).await.is_ok()
                        && response.starts_with("HTTP/1.1 200")
                    {
                        return response;
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the relay admin API answers in 15 s")
}

#[tokio::test(flavor = "multi_thread")]
async fn real_daemon_corporate_recovery() {
    let Ok(bin_dir) = std::env::var("SETU_E2E_BIN_DIR") else {
        println!("SETU_E2E_BIN_DIR not set; skipping real-daemon corporate recovery test");
        return;
    };
    let bin_dir = PathBuf::from(bin_dir);
    if !sdk_bin(&bin_dir, "genadb-testidp").exists() {
        println!("genadb-testidp not built; skipping real-daemon corporate recovery test");
        return;
    }
    timeout(Duration::from_secs(150), run_recovery(bin_dir))
        .await
        .expect("the corporate recovery e2e finishes in time");
}

async fn run_recovery(bin_dir: PathBuf) {
    let tmp = TempDir::new().expect("recovery temp workspace");
    let idp_dir = tmp.path().join("idp");
    let relay_state = tmp.path().join("relay-state");
    let state = tmp.path().join("corp-state");
    let device_state = tmp.path().join("dev-a");
    for dir in [&idp_dir, &relay_state, &state, &device_state] {
        std::fs::create_dir_all(dir).expect("recovery state dir");
    }
    let (echo_addr, echo_stop) = start_echo();

    testidp(
        &bin_dir,
        &[
            "init",
            "--dir",
            idp_dir.to_str().expect("utf-8 idp path"),
            "--relay-id",
            "e2e-relay",
            "--grant",
            "alice:dev-A",
            "--grant",
            "bob:",
        ],
    );
    let policy = idp_dir.join("policy.json");
    let relay_port = free_port();
    let admin_port = free_port();
    let admin_token = format!("e2e-admin-{}-{admin_port}", std::process::id());
    let relay = start_corporate_relay_with_admin(
        &bin_dir,
        relay_port,
        &relay_state,
        &policy,
        Some((admin_port, &admin_token)),
    );
    wait_for_relay(relay_port).await;

    let identity = state.join("identity.jwt");
    std::fs::write(&identity, "").expect("empty identity file");
    let mut child = Command::new(sdk_bin(&bin_dir, "setu-daemon"))
        .args([
            "--listen",
            "127.0.0.1:0",
            "--state",
            state.to_str().expect("utf-8 state path"),
            "--mode",
            "corporate",
            "--identity-file",
            identity.to_str().expect("utf-8 identity path"),
            "--policy",
            policy.to_str().expect("utf-8 policy path"),
            "--relay",
            &format!("127.0.0.1:{relay_port}"),
            "--label",
            "recovery-e2e",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start corporate setu-daemon");
    let stdout = child.stdout.take().expect("daemon stdout");
    let guard = ChildGuard(child);
    let line = tokio::task::spawn_blocking(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read daemon_ready");
        line
    })
    .await
    .expect("ready line task");
    let ready = parse_ready(line.trim()).expect("daemon_ready parses");
    let (control, _notifications) = timeout(STEP, connect_authenticated(ready.listen, &state))
        .await
        .expect("corporate recovery connect finishes")
        .expect("corporate recovery connect succeeds");

    let key = timeout(STEP, control.call("identity.public_key", None))
        .await
        .expect("identity.public_key finishes")
        .expect("identity.public_key succeeds")["public_key"]
        .as_str()
        .expect("public key")
        .to_owned();
    let token = issue_token(&bin_dir, &idp_dir, &key, "600");
    let info = timeout(
        STEP,
        control.call(
            "auth.set_token",
            Some(serde_json::json!({ "token": token })),
        ),
    )
    .await
    .expect("auth.set_token finishes")
    .expect("auth.set_token succeeds");
    assert_eq!(info["subject"], "alice");

    let pending = PendingConnect::default();
    let outcome = timeout(
        STEP,
        connect_with_device(Some(control.clone()), "dev-B", &pending),
    )
    .await
    .expect("dev-B connect finishes");
    assert_eq!(
        outcome,
        ConnectOutcome::NoGrant,
        "an ungranted device is no_grant"
    );

    let pending = PendingConnect::default();
    let outcome = timeout(
        STEP,
        connect_with_device(Some(control.clone()), "dev-A", &pending),
    )
    .await
    .expect("offline dev-A connect finishes");
    assert_eq!(
        outcome,
        ConnectOutcome::Unavailable,
        "a granted offline device is unavailable"
    );

    let device_key = keygen(&bin_dir, &device_state);
    let enroll = issue_device_token(&bin_dir, &idp_dir, "dev-A", &device_key);
    let device = Command::new(sdk_bin(&bin_dir, "setu"))
        .args([
            "device",
            "--mode",
            "corporate",
            "--relay",
            &format!("127.0.0.1:{relay_port}"),
            "--enroll",
            &enroll,
            "--policy",
            policy.to_str().expect("utf-8 policy path"),
            "--state",
            device_state.to_str().expect("utf-8 device state path"),
            "--adbd",
            &format!("127.0.0.1:{}", echo_addr.port()),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start corporate device agent");
    let device = ChildGuard(device);

    let store = NicknameStore::new(&state);
    poll_presence(&control, &store, |devices| {
        devices
            .iter()
            .any(|device| device.device_id == "dev-A" && device.online)
    })
    .await;

    let pending = PendingConnect::default();
    let outcome = timeout(
        STEP,
        connect_with_device(Some(control.clone()), "dev-A", &pending),
    )
    .await
    .expect("online dev-A connect finishes");
    assert!(matches!(outcome, ConnectOutcome::Connected { .. }));

    let session_id = match &outcome {
        ConnectOutcome::Connected { session_id, .. } => session_id.clone(),
        other => panic!("expected connected, got {other:?}"),
    };
    assert_eq!(
        timeout(STEP, stop_session(Some(control.clone()), &session_id))
            .await
            .expect("session.stop finishes"),
        StopOutcome::Stopped
    );

    let response = admin_revoke(admin_port, &admin_token, "dev-A").await;
    let (_, body) = response
        .split_once("\r\n\r\n")
        .expect("admin response has a body");
    let revoked: serde_json::Value = serde_json::from_str(body).expect("admin JSON");
    assert_eq!(revoked["ok"], true, "{revoked}");

    let pending = PendingConnect::default();
    let outcome = timeout(
        STEP,
        connect_with_device(Some(control.clone()), "dev-A", &pending),
    )
    .await
    .expect("revoked dev-A connect finishes");
    assert_eq!(
        outcome,
        ConnectOutcome::Revoked,
        "a revoked device is revoked"
    );

    drop(device);
    drop(echo_stop);
    drop(guard);
    drop(relay);
}

async fn run_presence(bin_dir: PathBuf) {
    let tmp = TempDir::new().expect("presence temp workspace");
    let idp_dir = tmp.path().join("idp");
    let relay_state = tmp.path().join("relay-state");
    let state = tmp.path().join("corp-state");
    let device_state = tmp.path().join("dev-a");
    for dir in [&idp_dir, &relay_state, &state, &device_state] {
        std::fs::create_dir_all(dir).expect("presence state dir");
    }

    testidp(
        &bin_dir,
        &[
            "init",
            "--dir",
            idp_dir.to_str().expect("utf-8 idp path"),
            "--relay-id",
            "e2e-relay",
            "--grant",
            "alice:dev-A,dev-B",
            "--grant",
            "bob:",
        ],
    );
    let policy = idp_dir.join("policy.json");
    let relay_port = free_port();
    let relay = start_corporate_relay(&bin_dir, relay_port, &relay_state, &policy);
    wait_for_relay(relay_port).await;

    let identity = state.join("identity.jwt");
    std::fs::write(&identity, "").expect("empty identity file");
    let mut child = Command::new(sdk_bin(&bin_dir, "setu-daemon"))
        .args([
            "--listen",
            "127.0.0.1:0",
            "--state",
            state.to_str().expect("utf-8 state path"),
            "--mode",
            "corporate",
            "--identity-file",
            identity.to_str().expect("utf-8 identity path"),
            "--policy",
            policy.to_str().expect("utf-8 policy path"),
            "--relay",
            &format!("127.0.0.1:{relay_port}"),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start corporate setu-daemon");
    let stdout = child.stdout.take().expect("daemon stdout");
    let guard = ChildGuard(child);
    let line = tokio::task::spawn_blocking(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        reader.read_line(&mut line).expect("read daemon_ready");
        line
    })
    .await
    .expect("ready line task");
    let ready = parse_ready(line.trim()).expect("daemon_ready parses");
    let (control, _notifications) = timeout(STEP, connect_authenticated(ready.listen, &state))
        .await
        .expect("corporate presence connect finishes")
        .expect("corporate presence connect succeeds");

    let store = NicknameStore::new(&state);
    store.set("dev-A", Some("Lab phone")).expect("nickname");
    assert_eq!(
        device_presence(Some(control.clone()), &store).await,
        PresenceOutcome::SignInNeeded,
        "a corporate daemon without a token denies presence"
    );

    let key = timeout(STEP, control.call("identity.public_key", None))
        .await
        .expect("identity.public_key finishes")
        .expect("identity.public_key succeeds")["public_key"]
        .as_str()
        .expect("public key")
        .to_owned();
    let token = issue_token(&bin_dir, &idp_dir, &key, "600");
    let info = timeout(
        STEP,
        control.call(
            "auth.set_token",
            Some(serde_json::json!({ "token": token })),
        ),
    )
    .await
    .expect("auth.set_token finishes")
    .expect("auth.set_token succeeds");
    assert_eq!(info["subject"], "alice");

    let devices = poll_presence(&control, &store, |_| true).await;
    assert_eq!(devices.len(), 2, "both granted devices are listed");
    assert_eq!(devices[0].device_id, "dev-A");
    assert!(!devices[0].online);
    assert_eq!(devices[0].sessions, 0);
    assert_eq!(devices[0].nickname.as_deref(), Some("Lab phone"));
    assert_eq!(devices[1].device_id, "dev-B");
    assert!(!devices[1].online);

    let device_key = keygen(&bin_dir, &device_state);
    let enroll = issue_device_token(&bin_dir, &idp_dir, "dev-A", &device_key);
    let device = Command::new(sdk_bin(&bin_dir, "setu"))
        .args([
            "device",
            "--mode",
            "corporate",
            "--relay",
            &format!("127.0.0.1:{relay_port}"),
            "--enroll",
            &enroll,
            "--policy",
            policy.to_str().expect("utf-8 policy path"),
            "--state",
            device_state.to_str().expect("utf-8 device state path"),
            "--adbd",
            "127.0.0.1:9",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("start corporate device agent");
    let device = ChildGuard(device);

    let devices = poll_presence(&control, &store, |devices| {
        devices
            .iter()
            .any(|device| device.device_id == "dev-A" && device.online)
    })
    .await;
    assert!(devices[0].online);
    assert!(!devices[1].online, "dev-B stays offline");

    drop(device);
    let devices = poll_presence(&control, &store, |devices| {
        devices
            .iter()
            .any(|device| device.device_id == "dev-A" && !device.online)
    })
    .await;
    assert!(!devices[0].online);

    drop(guard);
    drop(relay);
}
