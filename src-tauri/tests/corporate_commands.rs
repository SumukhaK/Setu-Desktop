//! DT-14 corporate commands: SSO, identity validation, workspace switch and
//! rotation, against two FakeDaemons, an in-process fake IdP/token service and
//! a fake browser (P12, D01).

mod support;

use std::net::{SocketAddr, TcpListener as StdTcpListener, TcpStream as StdTcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use serde_json::{json, Value};
use setu_desktop::commands::corporate::{
    apply_sign_in_outcome, corporate_config, ensure_settings_allowed, sign_in, sign_out,
    start_rotation, status, validate_identity, workspace_switch, Browser, BrowserUnavailable,
    CorporateStatus, IdentityState, Problem, RotationHandle, RotationUpdate, SignInFlight,
    SignInOutcome, SignInRequest, SignOutOutcome, SignOutRequest, SignedIn, SwitchOutcome,
    MANAGED_SETTINGS,
};
use setu_desktop::commands::session::connect_with_device;
use setu_desktop::commands::PendingConnect;
use setu_desktop::daemon::{
    write_attach_record, AttachRecord, DaemonConfig, DaemonState, Supervisor, SupervisorOptions,
    Workspace,
};
use setu_desktop::identity::profile::CorporateProfile;
use setu_desktop::identity::rotation::{self, TickOutcome, TickRequest};
use setu_desktop::identity::{self, token_file};
use setu_desktop::rpc::RpcClient;
use setu_desktop::store::workspace::{WorkspaceMode, WorkspaceStore};
use support::fake_daemon::FakeDaemon;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TEST_TIMEOUT: Duration = Duration::from_secs(30);

fn pin() -> String {
    "0123456789abcdef".repeat(4)
}

// ---------------------------------------------------------------------------
// Fake IdP + org token service on one loopback listener.
// ---------------------------------------------------------------------------

struct FakeIdp {
    addr: SocketAddr,
    requests: Arc<Mutex<Vec<Value>>>,
}

impl FakeIdp {
    async fn start(reject_token: bool) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind idp");
        let addr = listener.local_addr().expect("addr");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let issued = Arc::new(AtomicUsize::new(0));
        let shared = Self {
            addr,
            requests: Arc::clone(&requests),
        };
        let requests = Arc::clone(&requests);
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let requests = Arc::clone(&requests);
                let issued = Arc::clone(&issued);
                tokio::spawn(async move {
                    serve(stream, requests, issued, reject_token).await;
                });
            }
        });
        shared
    }

    fn authorize_url(&self) -> String {
        format!("http://{}/authorize", self.addr)
    }

    fn token_endpoint(&self) -> String {
        format!("http://{}/token", self.addr)
    }

    fn token_service_url(&self) -> String {
        format!("http://{}/v1/identity", self.addr)
    }

    fn requests(&self) -> Vec<Value> {
        self.requests.lock().expect("requests").clone()
    }

    fn post_count(&self, path: &str) -> usize {
        self.requests()
            .iter()
            .filter(|request| request["method"] == "POST" && request["path"] == path)
            .count()
    }
}

fn id_token(subject: &str) -> String {
    let header = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("{}");
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(json!({ "sub": subject }).to_string());
    format!("{header}.{payload}.sig")
}

async fn serve(
    mut stream: tokio::net::TcpStream,
    requests: Arc<Mutex<Vec<Value>>>,
    issued: Arc<AtomicUsize>,
    reject_token: bool,
) {
    let Some(request) = read_request(&mut stream).await else {
        return;
    };
    let (method, target, body) = request;
    let (path, query) = target
        .split_once('?')
        .map_or((target.as_str(), ""), |(path, query)| (path, query));
    let body_json: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    requests.lock().expect("requests").push(json!({
        "method": method,
        "path": path,
        "query": query,
        "body": body_json,
        "raw_body": body,
    }));
    match (method.as_str(), path) {
        ("GET", "/authorize") => {
            let state = query_value(query, "state").unwrap_or_default();
            let redirect = query_value(query, "redirect_uri").unwrap_or_default();
            let location = format!("{redirect}?code=THE-CODE&state={state}");
            respond(&mut stream, "302 Found", "", &[("Location", &location)]).await;
        }
        ("POST", "/token") => {
            if reject_token {
                respond(&mut stream, "400 Bad Request", "", &[]).await;
                return;
            }
            let count = issued.fetch_add(1, Ordering::SeqCst) + 1;
            let tokens = json!({
                "id_token": id_token("alice"),
                "access_token": format!("OIDC-ACCESS-{count}"),
                "refresh_token": format!("OIDC-REFRESH-{count}"),
            });
            respond(&mut stream, "200 OK", &tokens.to_string(), &[]).await;
        }
        ("POST", "/v1/identity") => {
            let token = format!(
                "SETU-JWT-{}",
                body_json["public_key"].as_str().unwrap_or("")
            );
            respond(
                &mut stream,
                "200 OK",
                &json!({ "token": token }).to_string(),
                &[],
            )
            .await;
        }
        _ => respond(&mut stream, "404 Not Found", "", &[]).await,
    }
}

fn query_value(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        (name == key).then(|| percent_decode(value))
    })
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn read_request(stream: &mut tokio::net::TcpStream) -> Option<(String, String, String)> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 2048];
    loop {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&buffer[..read]);
        if let Some(end) = bytes
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|index| index + 4)
        {
            let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
            let length = head
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
            while bytes.len() < end + length {
                let read = stream.read(&mut buffer).await.ok()?;
                if read == 0 {
                    break;
                }
                bytes.extend_from_slice(&buffer[..read]);
            }
            let mut parts = head.lines().next()?.split_whitespace();
            let method = parts.next()?.to_owned();
            let target = parts.next()?.to_owned();
            let body = String::from_utf8_lossy(&bytes[end..]).into_owned();
            return Some((method, target, body));
        }
    }
}

async fn respond(
    stream: &mut tokio::net::TcpStream,
    status: &str,
    body: &str,
    headers: &[(&str, &str)],
) {
    let mut extra = String::new();
    for (name, value) in headers {
        extra.push_str(&format!("{name}: {value}\r\n"));
    }
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

// ---------------------------------------------------------------------------
// Fake browser: requests the authorize URL and follows the 302.
// ---------------------------------------------------------------------------

struct HttpBrowser {
    addr: SocketAddr,
}

impl Browser for HttpBrowser {
    fn open(&self, url: &str) -> Result<(), BrowserUnavailable> {
        // Return at once, like the real launcher: the test callback server is
        // only started after this returns, so the request runs off-thread.
        let addr = self.addr;
        let url = url.to_owned();
        std::thread::spawn(move || {
            let _ = open_following(addr, &url);
        });
        Ok(())
    }
}

fn open_following(addr: SocketAddr, url: &str) -> Result<(), ()> {
    let (host, target) = split_http_url(url)?;
    let first = http_get(addr, &host, &target)?;
    let location = header(&first, "location").ok_or(())?;
    let (host, target) = split_http_url(&location)?;
    // The redirect points at 127.0.0.1:<redirect_port>.
    let addr: SocketAddr = host.parse().map_err(|_| ())?;
    let response = http_get(addr, &host, &target)?;
    if response.starts_with("HTTP/1.1 200") {
        Ok(())
    } else {
        Err(())
    }
}

fn split_http_url(url: &str) -> Result<(String, String), ()> {
    let rest = url.strip_prefix("http://").ok_or(())?;
    let (authority, target) = rest
        .split_once('/')
        .map_or((rest, "/".to_owned()), |(authority, target)| {
            (authority, format!("/{target}"))
        });
    Ok((authority.to_owned(), target))
}

fn header(response: &str, name: &str) -> Option<String> {
    let head = response.split("\r\n\r\n").next()?;
    head.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
}

fn http_get(addr: SocketAddr, host: &str, target: &str) -> Result<String, ()> {
    let mut stream =
        StdTcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|_| ())?;
    use std::io::{Read, Write};
    let request = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).map_err(|_| ())?;
    let mut response = String::new();
    stream.read_to_string(&mut response).map_err(|_| ())?;
    Ok(response)
}

// ---------------------------------------------------------------------------
// Profile + helpers.
// ---------------------------------------------------------------------------

fn profile(idp: &FakeIdp, redirect_port: u16) -> (CorporateProfile, TempDir) {
    let dir = tempfile::tempdir().expect("policy dir");
    std::fs::write(dir.path().join("policy.json"), "{}").expect("policy");
    let policy = dir
        .path()
        .join("policy.json")
        .to_string_lossy()
        .replace('\\', "\\\\");
    let json = json!({
        "version": 1,
        "org": "Northstar QA",
        "org_slug": "northstar-qa",
        "relay": "wss://relay.northstar.example:7000",
        "relay_pin": pin(),
        "policy_file": policy,
        "oidc": {
            "authorization_endpoint": idp.authorize_url(),
            "token_endpoint": idp.token_endpoint(),
            "client_id": "setu-desktop",
            "scopes": ["openid", "profile", "offline_access"],
            "redirect_port": redirect_port,
        },
        "token_service_url": idp.token_service_url(),
    });
    (
        CorporateProfile::parse(&json.to_string()).expect("valid profile"),
        dir,
    )
}

fn set_token_ok(daemon: &FakeDaemon) {
    daemon.reply_with(
        "auth.set_token",
        json!({
            "subject": "alice",
            "token_id": "t-123",
            "expires_at": "2026-12-08T10:30:00Z",
        }),
    );
}

async fn sign_in_once(
    daemon: &FakeDaemon,
    cached_subject: Option<&str>,
) -> (
    setu_desktop::commands::corporate::SignInResult,
    TempDir,
    FakeIdp,
    u16,
) {
    let idp = FakeIdp::start(false).await;
    let listener = StdTcpListener::bind("127.0.0.1:0").expect("bind redirect");
    let redirect_port = listener.local_addr().expect("redirect addr").port();
    let (profile, policy_dir) = profile(&idp, redirect_port);
    let dir = tempfile::tempdir().expect("identity dir");
    let identity_path = dir.path().join("identity.jwt");
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let http = identity::http_client().expect("http");
    let browser = HttpBrowser { addr: idp.addr };
    let flight = SignInFlight::default();
    let result = tokio::time::timeout(
        TEST_TIMEOUT,
        sign_in(SignInRequest {
            profile: &profile,
            client,
            identity_file: &identity_path,
            cached_subject,
            http: &http,
            browser: &browser,
            flight: &flight,
            listener: Some(listener),
        }),
    )
    .await
    .expect("sign-in finishes");
    drop(policy_dir);
    (result, dir, idp, redirect_port)
}

// ---------------------------------------------------------------------------
// Sign-in.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread")]
async fn sign_in_success_reads_the_key_calls_set_token_once_and_writes_the_file() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "PUBLIC-KEY" }));
    set_token_ok(&daemon);

    let (result, dir, idp, redirect_port) = sign_in_once(&daemon, None).await;
    match &result.outcome {
        SignInOutcome::SignedIn {
            subject,
            expires_at,
        } => {
            assert_eq!(subject, "alice");
            assert_eq!(expires_at, "2026-12-08T10:30:00Z");
        }
        other => panic!("expected signed_in, got {other:?}"),
    }
    let identity_path = dir.path().join("identity.jwt");
    assert_eq!(
        token_file::read(&identity_path).as_deref(),
        Some("SETU-JWT-PUBLIC-KEY")
    );
    let requests = daemon.received();
    assert_eq!(
        requests
            .iter()
            .filter(|request| request["method"] == "auth.set_token")
            .count(),
        1
    );
    assert_eq!(
        requests.first().expect("first request")["method"],
        "identity.public_key"
    );
    // The pre-bound test listener does not change the registered redirect URI:
    // it still carries the profile's port.
    let authorize = idp
        .requests()
        .into_iter()
        .find(|request| request["path"] == "/authorize")
        .expect("authorize request");
    let redirect = query_value(authorize["query"].as_str().expect("query"), "redirect_uri")
        .expect("redirect uri");
    assert_eq!(
        redirect,
        format!("http://127.0.0.1:{redirect_port}/callback")
    );
    // The refresh token is native-only: it never appears in the outcome JSON.
    assert!(result.refresh_token.is_some());
    let json = serde_json::to_string(&result.outcome).expect("json");
    assert!(!json.contains("OIDC-REFRESH"));
    assert!(!json.contains("SETU-JWT"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_expired_set_token_is_expired() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "KEY" }));
    daemon.reply_with_error(
        "auth.set_token",
        json!({ "code": -32016, "message": "expired" }),
    );

    let (result, ..) = sign_in_once(&daemon, None).await;
    assert!(matches!(result.outcome, SignInOutcome::Expired));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invalid_set_token_with_no_cached_subject_is_invalid() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "KEY" }));
    daemon.reply_with_error(
        "auth.set_token",
        json!({ "code": -32015, "message": "invalid" }),
    );

    let (result, ..) = sign_in_once(&daemon, None).await;
    assert!(matches!(result.outcome, SignInOutcome::InvalidToken));
    assert!(
        !daemon
            .received()
            .iter()
            .any(|request| request["method"] == "session.list"),
        "no live-session check without a cached subject"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_different_cached_subject_with_a_live_session_is_its_own_outcome() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "KEY" }));
    daemon.reply_with_error(
        "auth.set_token",
        json!({ "code": -32015, "message": "different subject" }),
    );
    daemon.reply_with(
        "session.list",
        json!({ "sessions": [{
            "session_id": "s1",
            "adb_addr": "127.0.0.1:41377",
            "device_id": "pixel-7",
            "started": "t0",
        }] }),
    );

    let (result, ..) = sign_in_once(&daemon, Some("bob")).await;
    assert!(matches!(result.outcome, SignInOutcome::DifferentSubject));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invalid_token_with_a_live_session_but_no_cached_subject_stays_invalid() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "KEY" }));
    daemon.reply_with_error(
        "auth.set_token",
        json!({ "code": -32015, "message": "invalid" }),
    );
    daemon.reply_with(
        "session.list",
        json!({ "sessions": [{
            "session_id": "s1",
            "adb_addr": "127.0.0.1:41377",
            "device_id": "pixel-7",
            "started": "t0",
        }] }),
    );

    let (result, ..) = sign_in_once(&daemon, Some("")).await;
    assert!(matches!(result.outcome, SignInOutcome::InvalidToken));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_internal_daemon_error_is_daemon_error() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "KEY" }));
    daemon.reply_with_error(
        "auth.set_token",
        json!({ "code": -32603, "message": "internal" }),
    );

    let (result, ..) = sign_in_once(&daemon, None).await;
    assert!(matches!(result.outcome, SignInOutcome::DaemonError));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_session_list_during_the_check_is_daemon_unavailable() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("identity.public_key", json!({ "public_key": "KEY" }));
    daemon.reply_with_error(
        "auth.set_token",
        json!({ "code": -32015, "message": "different subject" }),
    );
    daemon.reply_with_error(
        "session.list",
        json!({ "code": -32011, "message": "unavailable" }),
    );

    let (result, ..) = sign_in_once(&daemon, Some("bob")).await;
    assert!(matches!(result.outcome, SignInOutcome::DaemonUnavailable));
}

#[tokio::test]
async fn a_second_sign_in_is_in_progress() {
    let daemon = FakeDaemon::start().await;
    let flight = SignInFlight::default();
    let _guard = flight.try_begin().expect("first claim");
    let idp = FakeIdp::start(false).await;
    let listener = StdTcpListener::bind("127.0.0.1:0").expect("bind redirect");
    let redirect_port = listener.local_addr().expect("redirect addr").port();
    let (profile, _policy) = profile(&idp, redirect_port);
    let dir = tempfile::tempdir().expect("identity dir");
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let http = identity::http_client().expect("http");
    let browser = HttpBrowser { addr: idp.addr };
    let result = sign_in(SignInRequest {
        profile: &profile,
        client,
        identity_file: &dir.path().join("identity.jwt"),
        cached_subject: None,
        http: &http,
        browser: &browser,
        flight: &flight,
        listener: Some(listener),
    })
    .await;
    assert!(matches!(result.outcome, SignInOutcome::InProgress));
}

// ---------------------------------------------------------------------------
// Startup identity validation.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_identity_file_maps_to_each_startup_state() {
    let dir = tempfile::tempdir().expect("dir");
    let identity_path = dir.path().join("identity.jwt");

    let daemon = FakeDaemon::start().await;
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    token_file::ensure(&identity_path).expect("empty file");
    assert!(matches!(
        validate_identity(Some(client.clone()), &identity_path).await,
        IdentityState::SignedOut
    ));

    set_token_ok(&daemon);
    token_file::write(&identity_path, "TOKEN").expect("token");
    match validate_identity(Some(client.clone()), &identity_path).await {
        IdentityState::SignedIn {
            subject,
            expires_at,
        } => {
            assert_eq!(subject, "alice");
            assert_eq!(expires_at, "2026-12-08T10:30:00Z");
        }
        _ => panic!("expected signed_in"),
    }

    let expired = FakeDaemon::start().await;
    let (expired_client, _notifications) =
        RpcClient::connect(expired.addr()).await.expect("client");
    expired.reply_with_error(
        "auth.set_token",
        json!({ "code": -32016, "message": "expired" }),
    );
    assert!(matches!(
        validate_identity(Some(expired_client), &identity_path).await,
        IdentityState::Expired
    ));
}

// ---------------------------------------------------------------------------
// Workspace switch.
// ---------------------------------------------------------------------------

fn session_list(count: usize) -> Value {
    let sessions: Vec<Value> = (0..count)
        .map(|index| {
            json!({
                "session_id": format!("s{}", index + 1),
                "adb_addr": "127.0.0.1:41377",
                "device_id": format!("dev-{}", index + 1),
                "started": "t0",
            })
        })
        .collect();
    json!({ "sessions": sessions })
}

#[tokio::test]
async fn a_switch_with_live_sessions_is_refused() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("session.list", session_list(2));
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let store = WorkspaceStore::new(dir.path());
    let outcome = workspace_switch(
        Some(client),
        &PendingConnect::default(),
        false,
        &store,
        WorkspaceMode::Corporate,
    )
    .await;
    assert!(matches!(outcome, SwitchOutcome::LiveSessions { count: 2 }));
    assert_eq!(store.load(), WorkspaceMode::Solo);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_with_a_pending_connect_is_refused() {
    // Two fakes: one holds the pending connect, one answers the switch.
    let connector = FakeDaemon::start().await;
    connector.reply_delayed(
        "session.connect",
        json!({
            "session_id": "s1",
            "adb_addr": "127.0.0.1:41377",
            "device_id": "dev-1",
            "started": "t0",
        }),
        Duration::from_secs(30),
    );
    let control = FakeDaemon::start().await;
    control.reply_with("session.list", session_list(0));
    let (connect_client, _notifications) =
        RpcClient::connect(connector.addr()).await.expect("client");
    let (control_client, _notifications) =
        RpcClient::connect(control.addr()).await.expect("client");
    let pending = Arc::new(PendingConnect::default());
    let shared = Arc::clone(&pending);
    let task =
        tokio::spawn(
            async move { connect_with_device(Some(connect_client), "dev-1", &shared).await },
        );
    connector.wait_for_requests(1).await;

    let dir = tempfile::tempdir().expect("dir");
    let store = WorkspaceStore::new(dir.path());
    let outcome = workspace_switch(
        Some(control_client),
        &pending,
        false,
        &store,
        WorkspaceMode::Corporate,
    )
    .await;
    assert!(matches!(outcome, SwitchOutcome::PendingConnect));
    assert_eq!(store.load(), WorkspaceMode::Solo);
    task.abort();
}

#[tokio::test]
async fn a_failed_session_list_does_not_switch() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with_error(
        "session.list",
        json!({ "code": -32011, "message": "unavailable" }),
    );
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let store = WorkspaceStore::new(dir.path());
    let outcome = workspace_switch(
        Some(client),
        &PendingConnect::default(),
        false,
        &store,
        WorkspaceMode::Corporate,
    )
    .await;
    assert!(matches!(outcome, SwitchOutcome::Unavailable));
    assert_eq!(store.load(), WorkspaceMode::Solo);
}

#[tokio::test]
async fn a_switch_without_a_running_service_goes_ahead() {
    let dir = tempfile::tempdir().expect("dir");
    let store = WorkspaceStore::new(dir.path());
    let outcome = workspace_switch(
        None,
        &PendingConnect::default(),
        false,
        &store,
        WorkspaceMode::Corporate,
    )
    .await;
    assert_eq!(outcome, SwitchOutcome::Restarting { attached: false });
    assert_eq!(store.load(), WorkspaceMode::Corporate);
}

#[tokio::test]
async fn a_clear_switch_persists_and_reports_the_attachment() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("session.list", session_list(0));
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let store = WorkspaceStore::new(dir.path());
    let outcome = workspace_switch(
        Some(client),
        &PendingConnect::default(),
        false,
        &store,
        WorkspaceMode::Corporate,
    )
    .await;
    assert!(matches!(
        outcome,
        SwitchOutcome::Restarting { attached: false }
    ));
    assert_eq!(store.load(), WorkspaceMode::Corporate);
    let text = std::fs::read_to_string(dir.path().join("setu").join("desktop-workspace.json"))
        .expect("workspace file");
    assert!(text.contains("corporate"));
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_after_an_attached_switch_leaves_the_daemon_reachable() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("auth", json!({ "ok": true }));
    let app_data = tempfile::tempdir().expect("app data");
    let state = Workspace::Solo.state_dir(app_data.path());
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::write(state.join("daemon.token"), "ipc-token").expect("token");
    write_attach_record(
        &state,
        &AttachRecord {
            listen: daemon.addr(),
            pid: 4321,
            version: "1.1.0".into(),
        },
    )
    .expect("record");

    let config = DaemonConfig {
        daemon_path: PathBuf::from("setu-daemon"),
        relay: "127.0.0.1:7000".into(),
        label: None,
        adb_path: None,
        relay_pin: None,
        relay_ca: None,
        proxy: None,
        corporate: None,
        audit: false,
    };
    let supervisor = Supervisor::start(
        Workspace::Solo,
        app_data.path().to_path_buf(),
        config,
        SupervisorOptions {
            ready_timeout: Duration::from_secs(5),
            backoff_base: Duration::from_millis(20),
            backoff_max: Duration::from_millis(60),
        },
    );
    let mut states = supervisor.subscribe();
    let ready = tokio::time::timeout(
        TEST_TIMEOUT,
        states.wait_for(|state| matches!(state, DaemonState::Ready { attached: true, .. })),
    )
    .await
    .expect("ready in time")
    .expect("watch alive");
    let (attached, client) = match &*ready {
        DaemonState::Ready {
            attached, client, ..
        } => (*attached, client.clone()),
        _ => panic!("expected Ready"),
    };
    drop(ready);
    assert!(attached);

    daemon.reply_with("session.list", session_list(0));
    let store = WorkspaceStore::new(app_data.path());
    let outcome = workspace_switch(
        Some(client.clone()),
        &PendingConnect::default(),
        attached,
        &store,
        WorkspaceMode::Corporate,
    )
    .await;
    assert!(matches!(
        outcome,
        SwitchOutcome::Restarting { attached: true }
    ));

    supervisor.stop().await;
    // The held client proves the daemon was never killed by the switch.
    daemon.reply_with(
        "identity.public_key",
        json!({ "public_key": "STILL-ALIVE" }),
    );
    let probe = tokio::time::timeout(TEST_TIMEOUT, client.call("identity.public_key", None))
        .await
        .expect("probe finishes")
        .expect("probe succeeds");
    assert_eq!(probe["public_key"], "STILL-ALIVE");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_state_published_before_a_subscriber_is_kept() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("auth", json!({ "ok": true }));
    let app_data = tempfile::tempdir().expect("app data");
    let state = Workspace::Solo.state_dir(app_data.path());
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::write(state.join("daemon.token"), "ipc-token").expect("token");
    write_attach_record(
        &state,
        &AttachRecord {
            listen: daemon.addr(),
            pid: 4321,
            version: "1.1.0".into(),
        },
    )
    .expect("record");

    let config = DaemonConfig {
        daemon_path: PathBuf::from("setu-daemon"),
        relay: "127.0.0.1:7000".into(),
        label: None,
        adb_path: None,
        relay_pin: None,
        relay_ca: None,
        proxy: None,
        corporate: None,
        audit: false,
    };
    let supervisor = Supervisor::start(
        Workspace::Solo,
        app_data.path().to_path_buf(),
        config,
        SupervisorOptions {
            ready_timeout: Duration::from_secs(5),
            backoff_base: Duration::from_millis(20),
            backoff_max: Duration::from_millis(60),
        },
    );
    // Deliberately no subscriber yet: the supervisor publishes Ready (and then
    // Stopped on stop) with zero receivers, the window the parallel flake hit.
    daemon.wait_for_requests(1).await;
    supervisor.stop().await;

    let states = supervisor.subscribe();
    assert!(
        matches!(*states.borrow(), DaemonState::Stopped),
        "the supervisor dropped a state published with no subscribers"
    );
}

// ---------------------------------------------------------------------------
// Status and rotation.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_status_reports_configuration_and_the_missing_profile_problem() {
    let idp = FakeIdp::start(false).await;
    let (profile, _policy) = profile(&idp, 45871);
    let configured = status(
        Some(&profile),
        WorkspaceMode::Corporate,
        true,
        None,
        false,
        None,
        None,
    );
    assert!(configured.configured);
    assert_eq!(configured.mode, WorkspaceMode::Corporate);
    assert_eq!(configured.org.as_deref(), Some("Northstar QA"));
    assert_eq!(
        configured.relay.as_deref(),
        Some("relay.northstar.example:7000")
    );
    assert!(configured.starting);
    assert_eq!(configured.label, None);

    let missing = status(
        None,
        WorkspaceMode::Corporate,
        false,
        None,
        false,
        None,
        None,
    );
    assert_eq!(missing.mode, WorkspaceMode::Solo);
    assert!(!missing.configured);
    assert_eq!(missing.problem, Some(Problem::Profile));

    let solo = status(
        Some(&profile),
        WorkspaceMode::Solo,
        false,
        None,
        false,
        None,
        Some("Lab Mac".into()),
    );
    assert_eq!(solo.mode, WorkspaceMode::Solo);
    assert!(solo.configured);
    assert_eq!(solo.problem, None);
    assert_eq!(solo.label, None, "Solo never reports a corporate label");
    let _: CorporateStatus = solo;
}

#[test]
fn the_status_serializes_the_corporate_label_and_hides_it_in_solo() {
    let profile = config_profile();
    let corporate = status(
        Some(&profile),
        WorkspaceMode::Corporate,
        true,
        None,
        false,
        None,
        Some("Lab Mac".into()),
    );
    assert_eq!(corporate.label.as_deref(), Some("Lab Mac"));
    let json = serde_json::to_value(&corporate).expect("status serializes");
    assert_eq!(json["label"], "Lab Mac");

    let solo = status(
        Some(&profile),
        WorkspaceMode::Solo,
        false,
        None,
        false,
        None,
        Some("Lab Mac".into()),
    );
    let json = serde_json::to_value(&solo).expect("status serializes");
    assert_eq!(json["label"], serde_json::Value::Null);
}

#[test]
fn corporate_config_uses_the_saved_label_then_the_computer_name() {
    let profile = config_profile();
    let identity = PathBuf::from("corporate").join("identity.jwt");
    let config = corporate_config(
        PathBuf::from("setu-daemon"),
        &profile,
        Some("Lab Mac".into()),
        Some("HOST-NAME".into()),
        identity.clone(),
        None,
    );
    assert_eq!(config.relay, profile.relay);
    assert_eq!(config.label.as_deref(), Some("Lab Mac"));
    assert_eq!(
        config.relay_pin.as_deref(),
        Some(profile.relay_pin.as_str())
    );
    assert!(config.proxy.is_none());
    assert!(config.adb_path.is_none());
    let corporate = config.corporate.as_ref().expect("corporate flags");
    assert_eq!(corporate.identity_file, identity);
    assert_eq!(corporate.policy_file, profile.policy_file);

    let args = config.to_args(Path::new("state"));
    let label_at = args
        .iter()
        .position(|arg| arg == "--label")
        .expect("--label");
    assert_eq!(args[label_at + 1].to_string_lossy(), "Lab Mac");
    for flag in [
        "--relay",
        "--relay-pin",
        "--mode",
        "--identity-file",
        "--policy",
    ] {
        assert!(args.iter().any(|arg| arg == flag), "missing {flag}");
    }

    let fallback = corporate_config(
        PathBuf::from("setu-daemon"),
        &profile,
        None,
        Some("HOST-NAME".into()),
        identity.clone(),
        None,
    );
    assert_eq!(fallback.label.as_deref(), Some("HOST-NAME"));

    let bare = corporate_config(
        PathBuf::from("setu-daemon"),
        &profile,
        None,
        None,
        identity,
        Some("sdk/adb".into()),
    );
    assert_eq!(bare.adb_path.as_deref(), Some(Path::new("sdk/adb")));
    assert_eq!(bare.label, None);
    assert!(
        !bare
            .to_args(Path::new("state"))
            .iter()
            .any(|arg| arg == "--label"),
        "no --label when both sources are absent"
    );
}

fn config_profile() -> CorporateProfile {
    CorporateProfile {
        org: "Northstar QA".into(),
        org_slug: "northstar-qa".into(),
        relay: "wss://relay.northstar.example:7000".into(),
        relay_pin: pin(),
        relay_ca: Some(PathBuf::from("relay-ca.pem")),
        policy_file: PathBuf::from("policy.json"),
        authorization_endpoint: "https://idp.northstar.example/authorize".into(),
        token_endpoint: "https://idp.northstar.example/token".into(),
        client_id: "setu-desktop".into(),
        scopes: vec!["openid".into(), "profile".into()],
        redirect_port: 45871,
        token_service_url: "https://idp.northstar.example/token-service".into(),
    }
}

#[test]
fn corporate_settings_are_managed_by_the_organization() {
    assert_eq!(ensure_settings_allowed(true), Err(MANAGED_SETTINGS));
    assert_eq!(ensure_settings_allowed(false), Ok(()));
}

#[test]
fn every_sign_in_outcome_respects_a_prior_signed_in_state() {
    let prior = SignedIn {
        subject: "alice".into(),
        expires_at: "2026-12-08T10:30:00Z".into(),
    };

    let signed_in = SignInOutcome::SignedIn {
        subject: "bob".into(),
        expires_at: "2026-12-09T11:00:00Z".into(),
    };
    let update = apply_sign_in_outcome(Some(&prior), true, Some(Problem::Expired), &signed_in);
    assert_eq!(
        update.signed_in,
        Some(SignedIn {
            subject: "bob".into(),
            expires_at: "2026-12-09T11:00:00Z".into(),
        })
    );
    assert!(!update.needs_sign_in);
    assert_eq!(update.problem, None);

    let save_failed = SignInOutcome::SaveFailed {
        subject: "bob".into(),
        expires_at: "2026-12-09T11:00:00Z".into(),
    };
    let update = apply_sign_in_outcome(Some(&prior), true, Some(Problem::Expired), &save_failed);
    assert_eq!(
        update.signed_in,
        Some(SignedIn {
            subject: "bob".into(),
            expires_at: "2026-12-09T11:00:00Z".into(),
        })
    );
    assert!(!update.needs_sign_in);
    assert_eq!(update.problem, None);

    // A rejected new credential never clears a still-valid old token.
    for (outcome, problem) in [
        (SignInOutcome::Expired, Some(Problem::Expired)),
        (SignInOutcome::InvalidToken, Some(Problem::InvalidToken)),
        (
            SignInOutcome::CredentialRejected,
            Some(Problem::InvalidToken),
        ),
        (SignInOutcome::DifferentSubject, None),
    ] {
        let update = apply_sign_in_outcome(Some(&prior), false, None, &outcome);
        assert_eq!(
            update.signed_in,
            Some(prior.clone()),
            "cleared the subject for {outcome:?}"
        );
        assert!(update.needs_sign_in, "no recovery for {outcome:?}");
        assert_eq!(update.problem, problem, "wrong problem for {outcome:?}");
    }

    // With no prior token there is nothing to keep.
    for outcome in [
        SignInOutcome::Expired,
        SignInOutcome::InvalidToken,
        SignInOutcome::CredentialRejected,
        SignInOutcome::DifferentSubject,
    ] {
        let update = apply_sign_in_outcome(None, false, None, &outcome);
        assert!(update.signed_in.is_none(), "kept a subject for {outcome:?}");
        assert!(update.needs_sign_in, "no recovery for {outcome:?}");
    }

    // Outcomes that are not about the credential leave the status alone.
    for outcome in [
        SignInOutcome::InProgress,
        SignInOutcome::NotCorporate,
        SignInOutcome::DaemonUnavailable,
        SignInOutcome::DaemonError,
        SignInOutcome::IssuerRejected,
        SignInOutcome::PortUnavailable,
        SignInOutcome::BrowserUnavailable,
        SignInOutcome::Cancelled,
        SignInOutcome::TimedOut,
    ] {
        let update =
            apply_sign_in_outcome(Some(&prior), true, Some(Problem::InvalidToken), &outcome);
        assert_eq!(update.signed_in, Some(prior.clone()));
        assert!(update.needs_sign_in);
        assert_eq!(update.problem, Some(Problem::InvalidToken));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_refresh_calls_set_token_and_writes_the_file() {
    let idp = FakeIdp::start(false).await;
    let (profile, _policy) = profile(&idp, 45871);
    let daemon = FakeDaemon::start().await;
    set_token_ok(&daemon);
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let identity_path = dir.path().join("identity.jwt");
    token_file::write(&identity_path, "OLD").expect("old");
    let http = identity::http_client().expect("http");

    let outcome = rotation::tick(TickRequest {
        http: &http,
        profile: &profile,
        public_key: "PUBLIC-KEY",
        client: &client,
        identity_file: &identity_path,
        refresh_token: "OIDC-REFRESH-1",
    })
    .await;
    match outcome {
        TickOutcome::Refreshed {
            subject,
            expires_at,
            refresh_token,
        } => {
            assert_eq!(subject, "alice");
            assert_eq!(expires_at, "2026-12-08T10:30:00Z");
            assert!(refresh_token.is_some());
        }
        TickOutcome::NeedsSignIn => panic!("expected a refresh"),
    }
    assert_eq!(
        token_file::read(&identity_path).as_deref(),
        Some("SETU-JWT-PUBLIC-KEY")
    );
    assert_eq!(idp.post_count("/v1/identity"), 1);
    assert_eq!(
        daemon
            .received()
            .iter()
            .filter(|request| request["method"] == "auth.set_token")
            .count(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_refresh_sets_needs_sign_in_and_leaves_the_file_alone() {
    let idp = FakeIdp::start(true).await;
    let (profile, _policy) = profile(&idp, 45871);
    let daemon = FakeDaemon::start().await;
    let (client, _notifications) = RpcClient::connect(daemon.addr()).await.expect("client");
    let dir = tempfile::tempdir().expect("dir");
    let identity_path = dir.path().join("identity.jwt");
    token_file::write(&identity_path, "OLD").expect("old");
    let http = identity::http_client().expect("http");

    let outcome = rotation::tick(TickRequest {
        http: &http,
        profile: &profile,
        public_key: "PUBLIC-KEY",
        client: &client,
        identity_file: &identity_path,
        refresh_token: "OIDC-REFRESH-1",
    })
    .await;
    assert!(matches!(outcome, TickOutcome::NeedsSignIn));
    assert_eq!(token_file::read(&identity_path).as_deref(), Some("OLD"));
    assert_eq!(
        daemon
            .received()
            .iter()
            .filter(|request| request["method"] == "auth.set_token")
            .count(),
        0
    );
}

#[test]
fn every_bridge_outcome_uses_snake_case_tags() {
    let cases = [
        SignInOutcome::InProgress,
        SignInOutcome::NotCorporate,
        SignInOutcome::DaemonUnavailable,
        SignInOutcome::DaemonError,
        SignInOutcome::IssuerRejected,
        SignInOutcome::Expired,
        SignInOutcome::InvalidToken,
        SignInOutcome::DifferentSubject,
        SignInOutcome::CredentialRejected,
        SignInOutcome::PortUnavailable,
        SignInOutcome::BrowserUnavailable,
        SignInOutcome::Cancelled,
        SignInOutcome::TimedOut,
    ];
    for outcome in cases {
        let value = serde_json::to_value(outcome).expect("json");
        let tag = value["outcome"].as_str().expect("outcome tag");
        assert!(
            tag.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{tag}"
        );
    }
    let switches = [
        SwitchOutcome::Restarting { attached: true },
        SwitchOutcome::LiveSessions { count: 1 },
        SwitchOutcome::PendingConnect,
        SwitchOutcome::Unavailable,
        SwitchOutcome::SaveFailed,
    ];
    for outcome in switches {
        let value = serde_json::to_value(outcome).expect("json");
        assert!(value["outcome"].is_string());
    }
}

#[tokio::test]
async fn the_fake_daemon_notification_helpers_are_available() {
    let daemon = FakeDaemon::start().await;
    daemon.notify("event", json!({ "type": "listening" })).await;
    daemon.send_raw(b"\n").await;
    daemon.close().await;
}

// ---------------------------------------------------------------------------
// Sign-out.
// ---------------------------------------------------------------------------

fn corporate_daemon(identity_file: &Path) -> DaemonConfig {
    corporate_config(
        PathBuf::from(env!("CARGO_BIN_EXE_fake-setu-daemon")),
        &config_profile(),
        None,
        None,
        identity_file.to_path_buf(),
        None,
    )
}

fn quick_options() -> SupervisorOptions {
    SupervisorOptions {
        ready_timeout: Duration::from_secs(5),
        backoff_base: Duration::from_millis(20),
        backoff_max: Duration::from_millis(60),
    }
}

async fn ready_above(supervisor: &Supervisor, above: u64) -> u64 {
    let mut states = supervisor.subscribe();
    let state = tokio::time::timeout(
        TEST_TIMEOUT,
        states.wait_for(
            |state| matches!(state, DaemonState::Ready { generation, .. } if *generation > above),
        ),
    )
    .await
    .expect("Ready in time")
    .expect("supervisor alive");
    match &*state {
        DaemonState::Ready { generation, .. } => *generation,
        _ => unreachable!(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_empties_the_identity_file_and_restarts_the_daemon() {
    let app_data = tempfile::tempdir().expect("app data");
    let identity = app_data.path().join("identity.jwt");
    token_file::write(&identity, "SETU-JWT").expect("token");
    let supervisor = Supervisor::start(
        Workspace::corporate("northstar-qa").expect("slug"),
        app_data.path().to_path_buf(),
        corporate_daemon(&identity),
        quick_options(),
    );
    let first = ready_above(&supervisor, 0).await;

    let rotation: Mutex<Option<RotationHandle>> = Mutex::new(Some(idle_rotation(&identity)));
    let outcome = sign_out(SignOutRequest {
        supervisor: &supervisor,
        config: corporate_daemon(&identity),
        identity_file: &identity,
        flight: &SignInFlight::default(),
        pending: &PendingConnect::default(),
        rotation: &rotation,
    })
    .await;

    assert_eq!(outcome, SignOutOutcome::SignedOut);
    assert!(identity.exists(), "the daemon needs the file to start");
    assert_eq!(token_file::read(&identity), None);
    assert!(rotation.lock().expect("slot").is_none());
    ready_above(&supervisor, first).await;
    supervisor.stop().await;
}

fn idle_rotation(identity: &Path) -> RotationHandle {
    start_rotation(
        config_profile(),
        || None,
        identity.to_path_buf(),
        "PUBLIC-KEY".into(),
        "2999-01-01T00:00:00Z".into(),
        "REFRESH".into(),
        |_| {},
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_of_an_attached_daemon_says_so() {
    let daemon = FakeDaemon::start().await;
    daemon.reply_with("auth", json!({ "ok": true }));
    daemon.reply_with("session.list", json!({ "sessions": [] }));
    let app_data = tempfile::tempdir().expect("app data");
    let workspace = Workspace::corporate("northstar-qa").expect("slug");
    let state = workspace.state_dir(app_data.path());
    std::fs::create_dir_all(&state).expect("state dir");
    std::fs::write(state.join("daemon.token"), "ipc-token").expect("ipc token");
    write_attach_record(
        &state,
        &AttachRecord {
            listen: daemon.addr(),
            pid: 4321,
            version: "1.1.0".into(),
        },
    )
    .expect("record");
    let identity = state.join("identity.jwt");
    token_file::write(&identity, "SETU-JWT").expect("token");
    let supervisor = Supervisor::start(
        workspace,
        app_data.path().to_path_buf(),
        corporate_daemon(&identity),
        quick_options(),
    );
    ready_above(&supervisor, 0).await;

    let outcome = sign_out(SignOutRequest {
        supervisor: &supervisor,
        config: corporate_daemon(&identity),
        identity_file: &identity,
        flight: &SignInFlight::default(),
        pending: &PendingConnect::default(),
        rotation: &Mutex::new(None),
    })
    .await;
    supervisor.stop().await;

    assert_eq!(outcome, SignOutOutcome::SignedOutNotOwned);
    assert_eq!(token_file::read(&identity), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_waits_for_a_running_sign_in() {
    let app_data = tempfile::tempdir().expect("app data");
    let identity = app_data.path().join("identity.jwt");
    token_file::write(&identity, "SETU-JWT").expect("token");
    let supervisor = Supervisor::start(
        Workspace::corporate("northstar-qa").expect("slug"),
        app_data.path().to_path_buf(),
        corporate_daemon(&identity),
        quick_options(),
    );
    let flight = SignInFlight::default();
    let _guard = flight.try_begin().expect("a sign-in is running");

    let outcome = sign_out(SignOutRequest {
        supervisor: &supervisor,
        config: corporate_daemon(&identity),
        identity_file: &identity,
        flight: &flight,
        pending: &PendingConnect::default(),
        rotation: &Mutex::new(None),
    })
    .await;
    supervisor.stop().await;

    assert_eq!(outcome, SignOutOutcome::InProgress);
    assert_eq!(token_file::read(&identity).as_deref(), Some("SETU-JWT"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_uses_the_daemon_that_is_running_at_that_moment() {
    let idp = FakeIdp::start(false).await;
    let (profile, _policy) = profile(&idp, 45871);
    let before = FakeDaemon::start().await;
    set_token_ok(&before);
    let after = FakeDaemon::start().await;
    set_token_ok(&after);
    let (old, _old_events) = RpcClient::connect(before.addr()).await.expect("client");
    let (new, _new_events) = RpcClient::connect(after.addr()).await.expect("client");
    let current = Arc::new(Mutex::new(Some(old)));
    let dir = tempfile::tempdir().expect("dir");
    let expiry = time::OffsetDateTime::now_utc() + time::Duration::seconds(5 * 60 + 2);
    let expiry = expiry
        .format(&time::format_description::well_known::Rfc3339)
        .expect("expiry");
    let (updates, mut updated) = tokio::sync::mpsc::unbounded_channel();

    let slot = Arc::clone(&current);
    let rotation = start_rotation(
        profile,
        move || slot.lock().expect("client").clone(),
        dir.path().join("identity.jwt"),
        "PUBLIC-KEY".into(),
        expiry,
        "OIDC-REFRESH-1".into(),
        move |update| {
            let _ = updates.send(update);
        },
    );
    // The daemon restarts between the sign-in and the refresh.
    *current.lock().expect("client") = Some(new);

    let update = tokio::time::timeout(TEST_TIMEOUT, updated.recv())
        .await
        .expect("an update")
        .expect("rotation alive");
    rotation.stop().await;
    assert!(matches!(update, RotationUpdate::Refreshed { .. }));
    assert!(before.received().is_empty());
}
