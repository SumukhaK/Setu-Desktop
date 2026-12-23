//! DT-14 corporate commands, kept free of Tauri (AD-1).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use serde_json::json;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::commands::quit::end_all_sessions;
use crate::commands::session::{cancel_pending, PendingConnect};
use crate::daemon::{CorporateFlags, DaemonConfig, DaemonState, RestartOutcome, Supervisor};
use crate::events::parse_session_list;
use crate::identity::profile::CorporateProfile;
use crate::identity::rotation::{self, TickOutcome, TickRequest};
use crate::identity::{issuer_client, oidc, parse_token_info, token_file};
use crate::rpc::{RpcClient, SetuError};
use crate::store::workspace::{WorkspaceMode, WorkspaceStore};

pub const MANAGED_SETTINGS: &str = "Settings are managed by your organization.";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    Profile,
    Expired,
    InvalidToken,
    Daemon,
}

#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct SignedIn {
    pub subject: String,
    pub expires_at: String,
}

/// The secret-free corporate status the window renders. No token and no
/// `token_id` (AD-11).
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct CorporateStatus {
    pub configured: bool,
    pub mode: WorkspaceMode,
    pub org: Option<String>,
    pub relay: Option<String>,
    pub starting: bool,
    pub signed_in: Option<SignedIn>,
    pub needs_sign_in: bool,
    pub problem: Option<Problem>,
    pub label: Option<String>,
}

/// The corporate daemon argv, built here so the flags are unit-testable.
pub fn corporate_config(
    daemon_path: PathBuf,
    profile: &CorporateProfile,
    saved_label: Option<String>,
    computer_name: Option<String>,
    identity_file: PathBuf,
    adb_path: Option<PathBuf>,
) -> DaemonConfig {
    DaemonConfig {
        daemon_path,
        relay: profile.relay.clone(),
        label: saved_label.or(computer_name),
        adb_path,
        relay_pin: Some(profile.relay_pin.clone()),
        relay_ca: profile.relay_ca.clone(),
        proxy: None,
        corporate: Some(CorporateFlags {
            identity_file,
            policy_file: profile.policy_file.clone(),
        }),
        audit: false,
    }
}

/// Effective mode: corporate only when the persisted choice has a valid
/// profile. A persisted corporate mode without one stays Solo and reports the
/// profile problem.
pub fn status(
    profile: Option<&CorporateProfile>,
    persisted: WorkspaceMode,
    starting: bool,
    signed_in: Option<SignedIn>,
    needs_sign_in: bool,
    problem: Option<Problem>,
    label: Option<String>,
) -> CorporateStatus {
    let configured = profile.is_some();
    let corporate = persisted == WorkspaceMode::Corporate && configured;
    let problem = if persisted == WorkspaceMode::Corporate && !configured {
        Some(Problem::Profile)
    } else {
        problem
    };
    CorporateStatus {
        configured,
        mode: if corporate {
            WorkspaceMode::Corporate
        } else {
            WorkspaceMode::Solo
        },
        org: profile.map(|profile| profile.org.clone()),
        relay: profile.map(|profile| relay_host(&profile.relay)),
        starting: corporate && starting,
        signed_in,
        needs_sign_in,
        problem,
        label: if corporate { label } else { None },
    }
}

fn relay_host(relay: &str) -> String {
    let rest = relay.split_once("://").map_or(relay, |(_, rest)| rest);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    rest[..end].to_owned()
}

#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum SignInOutcome {
    SignedIn { subject: String, expires_at: String },
    SaveFailed { subject: String, expires_at: String },
    InProgress,
    NotCorporate,
    DaemonUnavailable,
    DaemonError,
    IssuerRejected,
    Expired,
    InvalidToken,
    DifferentSubject,
    CredentialRejected,
    PortUnavailable,
    BrowserUnavailable,
    Cancelled,
    TimedOut,
}

/// The native result: the bridge outcome plus the memory-only refresh token
/// and the public key needed to start rotation. No `Debug` (AD-5).
pub struct SignInResult {
    pub outcome: SignInOutcome,
    pub refresh_token: Option<String>,
    pub public_key: Option<String>,
    pub expires_at: Option<String>,
}

impl SignInResult {
    fn plain(outcome: SignInOutcome) -> Self {
        Self {
            outcome,
            refresh_token: None,
            public_key: None,
            expires_at: None,
        }
    }
}

/// The status fields a sign-in outcome may change. No secrets.
#[derive(Clone, PartialEq, Debug)]
pub struct SignInStatusUpdate {
    pub signed_in: Option<SignedIn>,
    pub needs_sign_in: bool,
    pub problem: Option<Problem>,
}

/// A rejected new credential never clears a still-valid old token: the daemon
/// keeps it, so the signed-in subject/expiry stay. Only a failure with no
/// prior signed-in state is a signed-out state (P12).
pub fn apply_sign_in_outcome(
    signed_in: Option<&SignedIn>,
    needs_sign_in: bool,
    problem: Option<Problem>,
    outcome: &SignInOutcome,
) -> SignInStatusUpdate {
    match outcome {
        SignInOutcome::SignedIn {
            subject,
            expires_at,
        }
        | SignInOutcome::SaveFailed {
            subject,
            expires_at,
        } => SignInStatusUpdate {
            signed_in: Some(SignedIn {
                subject: subject.clone(),
                expires_at: expires_at.clone(),
            }),
            needs_sign_in: false,
            problem: None,
        },
        SignInOutcome::Expired => SignInStatusUpdate {
            signed_in: signed_in.cloned(),
            needs_sign_in: true,
            problem: Some(Problem::Expired),
        },
        SignInOutcome::InvalidToken | SignInOutcome::CredentialRejected => SignInStatusUpdate {
            signed_in: signed_in.cloned(),
            needs_sign_in: true,
            problem: Some(Problem::InvalidToken),
        },
        // The copy comes from the outcome itself; there is no separate code.
        SignInOutcome::DifferentSubject => SignInStatusUpdate {
            signed_in: signed_in.cloned(),
            needs_sign_in: true,
            problem: None,
        },
        _ => SignInStatusUpdate {
            signed_in: signed_in.cloned(),
            needs_sign_in,
            problem,
        },
    }
}

/// The browser could not be opened.
#[derive(Debug)]
pub struct BrowserUnavailable;

/// The system browser. Tests replace it with an HTTP client that follows the
/// authorize redirect, so CI never opens a browser.
pub trait Browser: Sync {
    fn open(&self, url: &str) -> Result<(), BrowserUnavailable>;
}

pub struct SystemBrowser;

impl Browser for SystemBrowser {
    fn open(&self, url: &str) -> Result<(), BrowserUnavailable> {
        opener::open(url).map_err(|_| BrowserUnavailable)
    }
}

/// Single-flight: a second sign-in while one is running is `in_progress`.
#[derive(Default)]
pub struct SignInFlight(AtomicBool);

pub struct FlightGuard<'a>(&'a SignInFlight);

impl SignInFlight {
    pub fn try_begin(&self) -> Option<FlightGuard<'_>> {
        self.0
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| FlightGuard(self))
    }
}

impl Drop for FlightGuard<'_> {
    fn drop(&mut self) {
        self.0 .0.store(false, Ordering::SeqCst);
    }
}

pub struct SignInRequest<'a> {
    pub profile: &'a CorporateProfile,
    pub client: RpcClient,
    pub identity_file: &'a Path,
    pub cached_subject: Option<&'a str>,
    pub http: &'a reqwest::Client,
    pub browser: &'a dyn Browser,
    pub flight: &'a SignInFlight,
    /// A listener the caller already bound for the redirect. Tests pass one to
    /// remove the probe-then-bind race; production passes `None`.
    pub listener: Option<std::net::TcpListener>,
}

/// Authorization Code + PKCE in the system browser, then the org token
/// service, `auth.set_token`, and an atomic identity-file write.
pub async fn sign_in(request: SignInRequest<'_>) -> SignInResult {
    let Some(_flight) = request.flight.try_begin() else {
        return SignInResult::plain(SignInOutcome::InProgress);
    };

    let public_key = match request.client.call("identity.public_key", None).await {
        Ok(value) => value
            .get("public_key")
            .and_then(serde_json::Value::as_str)
            .filter(|key| !key.is_empty())
            .map(str::to_owned),
        Err(_) => None,
    };
    let Some(public_key) = public_key else {
        return SignInResult::plain(SignInOutcome::DaemonError);
    };

    let Some(pkce) = oidc::generate_pkce() else {
        return SignInResult::plain(SignInOutcome::DaemonError);
    };
    let (Some(state), Some(nonce)) = (oidc::random_token(), oidc::random_token()) else {
        return SignInResult::plain(SignInOutcome::DaemonError);
    };

    // Bind before opening the browser: the redirect URI must match the
    // registration, so there is no random-port fallback. A caller that already
    // bound the port hands its listener over instead.
    let listener = match request.listener {
        Some(listener) => match listener
            .set_nonblocking(true)
            .and_then(|()| tokio::net::TcpListener::from_std(listener))
        {
            Ok(listener) => listener,
            Err(_) => return SignInResult::plain(SignInOutcome::PortUnavailable),
        },
        None => {
            match tokio::net::TcpListener::bind(("127.0.0.1", request.profile.redirect_port)).await
            {
                Ok(listener) => listener,
                Err(_) => return SignInResult::plain(SignInOutcome::PortUnavailable),
            }
        }
    };
    let redirect_uri = format!(
        "http://127.0.0.1:{}/callback",
        request.profile.redirect_port
    );
    let url = oidc::authorize_url(
        &request.profile.authorization_endpoint,
        &oidc::AuthorizeParams {
            client_id: &request.profile.client_id,
            redirect_uri: &redirect_uri,
            scopes: &request.profile.scopes,
            state: &state,
            nonce: &nonce,
            challenge: pkce.challenge(),
        },
    );
    if request.browser.open(&url).is_err() {
        return SignInResult::plain(SignInOutcome::BrowserUnavailable);
    }

    let code = match oidc::wait_for_callback(listener, &state, Duration::from_secs(300)).await {
        oidc::CallbackOutcome::Code(code) => code,
        oidc::CallbackOutcome::Cancelled => return SignInResult::plain(SignInOutcome::Cancelled),
        oidc::CallbackOutcome::TimedOut => return SignInResult::plain(SignInOutcome::TimedOut),
    };

    let tokens = match oidc::exchange_code(
        request.http,
        &request.profile.token_endpoint,
        &code,
        &redirect_uri,
        &request.profile.client_id,
        pkce.verifier(),
    )
    .await
    {
        Ok(tokens) => tokens,
        Err(_) => return SignInResult::plain(SignInOutcome::IssuerRejected),
    };
    let setu_token = match issuer_client::exchange(
        request.http,
        &request.profile.token_service_url,
        &tokens.id_token,
        tokens.access_token.as_deref(),
        &public_key,
    )
    .await
    {
        Ok(token) => token,
        Err(_) => return SignInResult::plain(SignInOutcome::IssuerRejected),
    };

    let called = request
        .client
        .call("auth.set_token", Some(json!({ "token": setu_token })))
        .await;
    let info = match called {
        Ok(value) => match parse_token_info(&value) {
            Some(info) => info,
            None => return SignInResult::plain(SignInOutcome::DaemonError),
        },
        Err(SetuError::TokenExpired) => return SignInResult::plain(SignInOutcome::Expired),
        Err(SetuError::TokenInvalid) => {
            // Only a known, differing cached subject with a live session is a
            // different-subject switch; otherwise the token is just invalid.
            let oidc_subject = oidc::id_token_subject(&tokens.id_token);
            let differs = matches!(
                (request.cached_subject.filter(|s| !s.is_empty()), oidc_subject),
                (Some(cached), Some(subject)) if cached != subject
            );
            if differs {
                match request.client.call("session.list", None).await {
                    Ok(value) => match parse_session_list(&value) {
                        Ok(sessions) if !sessions.is_empty() => {
                            return SignInResult::plain(SignInOutcome::DifferentSubject)
                        }
                        Ok(_) => {}
                        Err(_) => return SignInResult::plain(SignInOutcome::DaemonUnavailable),
                    },
                    Err(_) => return SignInResult::plain(SignInOutcome::DaemonUnavailable),
                }
            }
            return SignInResult::plain(SignInOutcome::InvalidToken);
        }
        Err(SetuError::Protocol { code: -32603, .. }) => {
            return SignInResult::plain(SignInOutcome::DaemonError)
        }
        Err(SetuError::Denied { code: -32010, .. }) => {
            return SignInResult::plain(SignInOutcome::CredentialRejected)
        }
        Err(_) => return SignInResult::plain(SignInOutcome::DaemonError),
    };

    let signed_in = SignInOutcome::SignedIn {
        subject: info.subject.clone(),
        expires_at: info.expires_at.clone(),
    };
    let refresh_token = tokens.refresh_token;
    match token_file::write(request.identity_file, &setu_token) {
        Ok(()) => SignInResult {
            outcome: signed_in,
            refresh_token,
            public_key: Some(public_key),
            expires_at: Some(info.expires_at),
        },
        Err(_) => SignInResult {
            outcome: SignInOutcome::SaveFailed {
                subject: info.subject,
                expires_at: info.expires_at.clone(),
            },
            refresh_token,
            public_key: Some(public_key),
            expires_at: Some(info.expires_at),
        },
    }
}

/// Cache-free startup validation of `<state_dir>/identity.jwt`.
#[derive(Clone, PartialEq, Debug)]
pub enum IdentityState {
    SignedOut,
    SignedIn { subject: String, expires_at: String },
    Expired,
    Invalid,
    DaemonError,
}

pub async fn validate_identity(client: Option<RpcClient>, identity_file: &Path) -> IdentityState {
    let Some(token) = token_file::read(identity_file) else {
        return IdentityState::SignedOut;
    };
    let Some(client) = client else {
        return IdentityState::DaemonError;
    };
    match client
        .call("auth.set_token", Some(json!({ "token": token })))
        .await
    {
        Ok(value) => match parse_token_info(&value) {
            Some(info) => IdentityState::SignedIn {
                subject: info.subject,
                expires_at: info.expires_at,
            },
            None => IdentityState::DaemonError,
        },
        Err(SetuError::TokenExpired) => IdentityState::Expired,
        Err(SetuError::TokenInvalid) => IdentityState::Invalid,
        Err(_) => IdentityState::DaemonError,
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum SwitchOutcome {
    Restarting { attached: bool },
    LiveSessions { count: usize },
    PendingConnect,
    Unavailable,
    SaveFailed,
}

/// The pure switch: list live sessions, check the pending slot, persist the
/// choice. The wrapper owns stopping and restarting the app.
///
/// Without a running service there is no session to protect, so the switch
/// goes ahead. A fresh install has no Solo relay and starts no service, and
/// that must not keep anyone out of Corporate.
pub async fn workspace_switch(
    client: Option<RpcClient>,
    pending: &PendingConnect,
    attached: bool,
    store: &WorkspaceStore,
    mode: WorkspaceMode,
) -> SwitchOutcome {
    if let Some(client) = client {
        let sessions = match client.call("session.list", None).await {
            Ok(value) => match parse_session_list(&value) {
                Ok(sessions) => sessions,
                Err(_) => return SwitchOutcome::Unavailable,
            },
            Err(_) => return SwitchOutcome::Unavailable,
        };
        if !sessions.is_empty() {
            return SwitchOutcome::LiveSessions {
                count: sessions.len(),
            };
        }
    }
    if pending.is_pending() {
        return SwitchOutcome::PendingConnect;
    }
    if store.save(mode).is_err() {
        return SwitchOutcome::SaveFailed;
    }
    SwitchOutcome::Restarting { attached }
}

/// The one managed-settings guard; the Tauri wrapper calls it before touching
/// the daemon.
pub fn ensure_settings_allowed(corporate: bool) -> Result<(), &'static str> {
    if corporate {
        Err(MANAGED_SETTINGS)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum SignOutOutcome {
    SignedOut,
    /// The token is gone from this computer, but a daemon this app didn't
    /// start keeps its copy in memory until it stops.
    SignedOutNotOwned,
    /// A sign-in is waiting for the browser.
    InProgress,
    Failed,
}

pub struct SignOutRequest<'a> {
    pub supervisor: &'a Supervisor,
    pub config: DaemonConfig,
    pub identity_file: &'a Path,
    pub flight: &'a SignInFlight,
    pub pending: &'a PendingConnect,
    pub rotation: &'a Mutex<Option<RotationHandle>>,
}

/// Forget this computer's corporate credential: stop the refresh, end every
/// session, empty the identity file, then restart the daemon, because v1.1.0
/// has no call that clears the token it holds in memory.
pub async fn sign_out(request: SignOutRequest<'_>) -> SignOutOutcome {
    let Some(_flight) = request.flight.try_begin() else {
        return SignOutOutcome::InProgress;
    };
    cancel_pending(request.pending);
    let rotation = request
        .rotation
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    if let Some(rotation) = rotation {
        rotation.stop().await;
    }
    let client = match &*request.supervisor.subscribe().borrow() {
        DaemonState::Ready { client, .. } => Some(client.clone()),
        _ => None,
    };
    let _ = tokio::time::timeout(Duration::from_secs(5), end_all_sessions(client)).await;
    if token_file::write(request.identity_file, "").is_err() {
        return SignOutOutcome::Failed;
    }
    match request.supervisor.restart_with(request.config).await {
        RestartOutcome::Restarting => SignOutOutcome::SignedOut,
        RestartOutcome::NotOwned => SignOutOutcome::SignedOutNotOwned,
    }
}

/// Resolve a Ready daemon within `timeout`. Used by the sign-in wrapper.
pub async fn wait_ready(supervisor: &Supervisor, timeout: Duration) -> Option<RpcClient> {
    let mut states = supervisor.subscribe();
    let ready = tokio::time::timeout(
        timeout,
        states.wait_for(|state| matches!(state, DaemonState::Ready { .. })),
    )
    .await
    .ok()?
    .ok()?;
    match &*ready {
        DaemonState::Ready { client, .. } => Some(client.clone()),
        _ => None,
    }
}

/// One background update to the corporate status.
#[derive(Clone, PartialEq, Debug)]
pub enum RotationUpdate {
    Refreshed { subject: String, expires_at: String },
    NeedsSignIn,
}

pub struct RotationHandle {
    cancel: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl RotationHandle {
    /// Cancel the task and wait until it has ended, so a refresh that is
    /// writing the identity file can't overwrite what the caller does next.
    pub async fn stop(mut self) {
        self.cancel();
        let _ = self.task.await;
    }

    /// Stop the task; cancelling a finished task is harmless.
    pub fn cancel(&mut self) {
        if let Some(sender) = self.cancel.take() {
            let _ = sender.send(());
        }
        self.task.abort();
    }
}

/// One refresh over the daemon connection that is live now. Without one the
/// refresh token is not spent.
async fn refresh_once(
    client: Option<RpcClient>,
    http: &reqwest::Client,
    profile: &CorporateProfile,
    public_key: &str,
    identity_file: &Path,
    refresh_token: &str,
) -> TickOutcome {
    let Some(client) = client else {
        return TickOutcome::NeedsSignIn;
    };
    rotation::tick(TickRequest {
        http,
        profile,
        public_key,
        client: &client,
        identity_file,
        refresh_token,
    })
    .await
}

/// Refresh five minutes before expiry; on a failure retry once after 60 s,
/// then emit `needs_sign_in` and stop. Refresh tokens stay in memory.
///
/// `client` is asked for the current daemon connection at every refresh: the
/// daemon can restart between two refreshes, and the old connection dies with
/// it.
pub fn start_rotation(
    profile: CorporateProfile,
    client: impl Fn() -> Option<RpcClient> + Send + 'static,
    identity_file: PathBuf,
    public_key: String,
    expires_at: String,
    refresh_token: String,
    on_update: impl Fn(RotationUpdate) + Send + 'static,
) -> RotationHandle {
    let (cancel, mut cancelled) = oneshot::channel();
    let task = tokio::spawn(async move {
        let Ok(http) = crate::identity::http_client() else {
            on_update(RotationUpdate::NeedsSignIn);
            return;
        };
        let mut expires_at = expires_at;
        let mut refresh_token = refresh_token;
        loop {
            let now = time::OffsetDateTime::now_utc();
            let Some(at) = rotation::next_refresh_at(&expires_at, now) else {
                return;
            };
            let wait = (at - now).whole_seconds().max(0) as u64;
            tokio::select! {
                _ = &mut cancelled => return,
                _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
            }
            let mut outcome = refresh_once(
                client(),
                &http,
                &profile,
                &public_key,
                &identity_file,
                &refresh_token,
            )
            .await;
            if matches!(&outcome, TickOutcome::NeedsSignIn) {
                tokio::select! {
                    _ = &mut cancelled => return,
                    _ = tokio::time::sleep(Duration::from_secs(60)) => {}
                }
                outcome = refresh_once(
                    client(),
                    &http,
                    &profile,
                    &public_key,
                    &identity_file,
                    &refresh_token,
                )
                .await;
            }
            match outcome {
                TickOutcome::Refreshed {
                    subject,
                    expires_at: next_expiry,
                    refresh_token: next_refresh,
                } => {
                    expires_at = next_expiry.clone();
                    if let Some(next) = next_refresh {
                        refresh_token = next;
                    }
                    on_update(RotationUpdate::Refreshed {
                        subject,
                        expires_at: next_expiry,
                    });
                }
                TickOutcome::NeedsSignIn => {
                    on_update(RotationUpdate::NeedsSignIn);
                    return;
                }
            }
        }
    });
    RotationHandle {
        cancel: Some(cancel),
        task,
    }
}
