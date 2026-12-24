//! Tauri app shell: one window, one Solo supervisor, one status stream.
//!
//! The shell is excluded from the lib's unit-test build. The tests cover the
//! pure status mapping, and linking a GUI binary into the test harness pulls
//! in WebView2 and Common Controls, which need the application manifest that
//! Cargo does not give test binaries on Windows.

pub mod status;

#[cfg(not(test))]
mod tray;

#[cfg(not(test))]
mod shell {
    use std::path::PathBuf;
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use tauri::{Emitter, Manager, WindowEvent};
    use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
    use tokio::sync::watch;

    use crate::adb::{self, AdbConnectOutcome, AdbSnapshot, AdbWatcher};
    use crate::app::status::{resolve_daemon_path, resolve_relay, status_of, AppStatus};
    use crate::app::tray::{setup_tray, show_main};
    use crate::commands::audit::{
        audit_status as run_audit_status, export_report, valid_dates, AuditOutcome, ExportInput,
        ExportOutcome,
    };
    use crate::commands::corporate::{
        self, ensure_settings_allowed, CorporateStatus, IdentityState, Problem, RotationHandle,
        RotationUpdate, SignInFlight, SignInOutcome, SignInRequest, SignOutOutcome, SignOutRequest,
        SwitchOutcome, SystemBrowser,
    };
    use crate::commands::devices::{
        forget_device, list_devices, set_nickname, ForgetOutcome, ListOutcome, NicknameOutcome,
    };
    use crate::commands::quit::{end_all_sessions, QuitLatch};
    use crate::commands::session::{connect_with_device, stop_session, StopOutcome};
    use crate::commands::settings::{
        apply_label, apply_settings, build_config, settings_view, ApplyOutcome, SettingsInput,
        SettingsView,
    };
    use crate::commands::{
        cancel_pending, connect_with_code, device_presence, pair_adb, run_doctor, ConnectOutcome,
        DoctorOutcome, PairAdbOutcome, PendingConnect, PresenceOutcome,
    };
    use crate::daemon::{DaemonConfig, DaemonState, Supervisor, SupervisorOptions, Workspace};
    use crate::events::{start as start_event_hub, EventHub};
    use crate::identity::profile::CorporateProfile;
    use crate::store::nicknames::NicknameStore;
    use crate::store::settings::SettingsStore;
    use crate::store::workspace::{WorkspaceMode, WorkspaceStore};

    pub(crate) struct AppState {
        status: Mutex<AppStatus>,
        supervisor: Option<Supervisor>,
        pub(crate) hub: Option<EventHub>,
        pending: PendingConnect,
        nicknames: NicknameStore,
        settings: SettingsStore,
        daemon_path: PathBuf,
        fallback_relay: Option<String>,
        quit_latch: QuitLatch,
        _adb: AdbWatcher,
        adb_status: watch::Receiver<AdbSnapshot>,
        effective_corporate: bool,
        profile: Option<CorporateProfile>,
        workspace_store: WorkspaceStore,
        corporate: Mutex<CorporateStatus>,
        corporate_subject: Mutex<Option<String>>,
        corporate_identity: PathBuf,
        sign_in_flight: SignInFlight,
        rotation: std::sync::Mutex<Option<RotationHandle>>,
    }

    fn lock_status(state: &AppState) -> MutexGuard<'_, AppStatus> {
        state.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn current_corporate_status(state: &AppState) -> CorporateStatus {
        state
            .corporate
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn lock_corporate<'a>(state: &'a AppState) -> MutexGuard<'a, CorporateStatus> {
        state
            .corporate
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn publish_corporate(app: &tauri::AppHandle, state: &AppState) {
        let next = current_corporate_status(state);
        let _ = app.emit("corporate-status", &next);
    }

    fn cancel_rotation(state: &AppState) {
        let mut rotation = state
            .rotation
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(mut handle) = rotation.take() {
            handle.cancel();
        }
    }

    /// Start one background rotation for this sign-in, replacing any previous
    /// task. Refresh tokens stay in memory (never persisted, never bridged).
    fn start_rotation_for(
        app: &tauri::AppHandle,
        state: &AppState,
        result: &crate::commands::corporate::SignInResult,
    ) {
        let (Some(profile), Some(refresh_token), Some(public_key), Some(expires_at)) = (
            state.profile.clone(),
            result.refresh_token.clone(),
            result.public_key.clone(),
            result.expires_at.clone(),
        ) else {
            return;
        };
        let identity_file = state.corporate_identity.clone();
        let handle = app.clone();
        let clients = app.clone();
        let rotation = corporate::start_rotation(
            profile,
            move || {
                clients
                    .try_state::<AppState>()
                    .and_then(|managed| ready_client(&managed))
            },
            identity_file,
            public_key,
            expires_at,
            refresh_token,
            move |update| {
                let Some(managed) = handle.try_state::<AppState>() else {
                    return;
                };
                {
                    let mut status = lock_corporate(&managed);
                    match update {
                        RotationUpdate::Refreshed {
                            subject,
                            expires_at,
                        } => {
                            status.signed_in = Some(corporate::SignedIn {
                                subject: subject.clone(),
                                expires_at,
                            });
                            status.needs_sign_in = false;
                            status.problem = None;
                            *managed
                                .corporate_subject
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner) = Some(subject);
                        }
                        RotationUpdate::NeedsSignIn => {
                            status.signed_in = None;
                            status.needs_sign_in = true;
                            status.problem = Some(Problem::Expired);
                        }
                    }
                }
                publish_corporate(&handle, &managed);
            },
        );
        let mut slot = state
            .rotation
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(mut previous) = slot.take() {
            previous.cancel();
        }
        *slot = Some(rotation);
    }

    fn ready_client(state: &AppState) -> Option<crate::rpc::RpcClient> {
        state
            .supervisor
            .as_ref()
            .and_then(|supervisor| match &*supervisor.subscribe().borrow() {
                DaemonState::Ready { client, .. } => Some(client.clone()),
                _ => None,
            })
    }

    /// The corporate daemon configuration with the given computer name.
    fn corporate_daemon_config(
        state: &AppState,
        profile: &CorporateProfile,
        label: Option<String>,
    ) -> DaemonConfig {
        corporate::corporate_config(
            state.daemon_path.clone(),
            profile,
            label,
            computer_name(),
            state.corporate_identity.clone(),
            adb::daemon_adb_path(adb::installed_adb()),
        )
    }

    /// Restart the app after the page has had time to show the outcome.
    fn restart_soon(app: &tauri::AppHandle) {
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            handle.restart();
        });
    }

    #[tauri::command]
    fn daemon_status(state: tauri::State<'_, AppState>) -> AppStatus {
        lock_status(&state).clone()
    }

    #[tauri::command]
    fn settings_get(state: tauri::State<'_, AppState>) -> SettingsView {
        let name = computer_name();
        settings_view(
            &state.settings.load(state.fallback_relay.as_deref()),
            state.fallback_relay.as_deref(),
            name.as_deref(),
        )
    }

    #[tauri::command]
    async fn settings_apply(
        input: SettingsInput,
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<ApplyOutcome, String> {
        ensure_settings_allowed(state.effective_corporate).map_err(str::to_owned)?;
        let outcome = apply_settings(
            &state.settings,
            state.supervisor.as_ref(),
            &input,
            state.fallback_relay.clone(),
            state.daemon_path.clone(),
            computer_name(),
            adb::daemon_adb_path(adb::installed_adb()),
        )
        .await;
        if outcome == ApplyOutcome::Relaunching {
            restart_soon(&app);
        }
        Ok(outcome)
    }

    /// Show a native picker over the main window. Only the chosen path crosses
    /// back; the page has no dialog or file permission of its own.
    async fn pick(
        app: &tauri::AppHandle,
        open: impl FnOnce(FileDialogBuilder<tauri::Wry>, Box<dyn FnOnce(Option<FilePath>) + Send>),
    ) -> Option<PathBuf> {
        let mut dialog = app.dialog().file();
        if let Some(window) = app.get_webview_window("main") {
            dialog = dialog.set_parent(&window);
        }
        let (sender, receiver) = tokio::sync::oneshot::channel();
        open(
            dialog,
            Box::new(move |path| {
                let _ = sender.send(path);
            }),
        );
        receiver.await.ok().flatten()?.into_path().ok()
    }

    #[tauri::command]
    async fn settings_pick_relay_ca(
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<Option<String>, String> {
        ensure_settings_allowed(state.effective_corporate).map_err(str::to_owned)?;
        let path = pick(&app, |dialog, done| {
            dialog
                .set_title("Choose the relay's CA certificate")
                .add_filter("Certificates (PEM)", &["pem", "crt", "cer"])
                .add_filter("All files", &["*"])
                .pick_file(done);
        })
        .await;
        Ok(path.map(|path| path.display().to_string()))
    }

    /// Corporate: the computer name is the only setting the user owns.
    #[tauri::command]
    async fn settings_apply_label(
        label: String,
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<ApplyOutcome, String> {
        let (true, Some(profile), Some(supervisor)) = (
            state.effective_corporate,
            state.profile.as_ref(),
            state.supervisor.as_ref(),
        ) else {
            return Err("Only a corporate workspace sets the name alone.".to_owned());
        };
        let mut applied = None;
        let outcome = apply_label(
            &state.settings,
            supervisor,
            &label,
            state.fallback_relay.as_deref(),
            |label| {
                let config = corporate_daemon_config(&state, profile, label);
                applied.clone_from(&config.label);
                config
            },
        )
        .await;
        if outcome == ApplyOutcome::Applied {
            lock_corporate(&state).label = applied;
            publish_corporate(&app, &state);
        }
        Ok(outcome)
    }

    #[tauri::command]
    fn corporate_status(state: tauri::State<'_, AppState>) -> CorporateStatus {
        current_corporate_status(&state)
    }

    #[tauri::command]
    async fn corporate_sign_in(
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<SignInOutcome, String> {
        if !state.effective_corporate {
            return Ok(SignInOutcome::NotCorporate);
        }
        let Some(profile) = state.profile.as_ref() else {
            return Ok(SignInOutcome::NotCorporate);
        };
        let Some(supervisor) = state.supervisor.as_ref() else {
            return Ok(SignInOutcome::DaemonUnavailable);
        };
        let client = match corporate::wait_ready(supervisor, Duration::from_secs(10)).await {
            Some(client) => client,
            None => return Ok(SignInOutcome::DaemonUnavailable),
        };
        let http = match crate::identity::http_client() {
            Ok(http) => http,
            Err(_) => return Ok(SignInOutcome::DaemonError),
        };
        let cached = state
            .corporate_subject
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let result = corporate::sign_in(SignInRequest {
            profile,
            client,
            identity_file: &state.corporate_identity,
            cached_subject: cached.as_deref(),
            http: &http,
            browser: &SystemBrowser,
            flight: &state.sign_in_flight,
            listener: None,
        })
        .await;

        let (prior_signed_in, prior_needs_sign_in, prior_problem) = {
            let status = lock_corporate(&state);
            (
                status.signed_in.clone(),
                status.needs_sign_in,
                status.problem,
            )
        };
        let update = corporate::apply_sign_in_outcome(
            prior_signed_in.as_ref(),
            prior_needs_sign_in,
            prior_problem,
            &result.outcome,
        );
        {
            let mut status = lock_corporate(&state);
            status.signed_in = update.signed_in;
            status.needs_sign_in = update.needs_sign_in;
            status.problem = update.problem;
        }
        if let SignInOutcome::SignedIn { subject, .. } | SignInOutcome::SaveFailed { subject, .. } =
            &result.outcome
        {
            *state
                .corporate_subject
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(subject.clone());
            start_rotation_for(&app, &state, &result);
        }
        publish_corporate(&app, &state);
        Ok(result.outcome)
    }

    #[tauri::command]
    async fn corporate_sign_out(
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<SignOutOutcome, String> {
        let (true, Some(profile), Some(supervisor)) = (
            state.effective_corporate,
            state.profile.as_ref(),
            state.supervisor.as_ref(),
        ) else {
            return Ok(SignOutOutcome::Failed);
        };
        let label = state.settings.load(state.fallback_relay.as_deref()).label;
        let outcome = corporate::sign_out(SignOutRequest {
            supervisor,
            config: corporate_daemon_config(&state, profile, label),
            identity_file: &state.corporate_identity,
            flight: &state.sign_in_flight,
            pending: &state.pending,
            rotation: &state.rotation,
        })
        .await;
        if matches!(
            outcome,
            SignOutOutcome::SignedOut | SignOutOutcome::SignedOutNotOwned
        ) {
            {
                let mut status = lock_corporate(&state);
                status.signed_in = None;
                status.needs_sign_in = false;
                status.problem = None;
            }
            *state
                .corporate_subject
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = None;
            publish_corporate(&app, &state);
        }
        Ok(outcome)
    }

    #[tauri::command]
    async fn workspace_switch(
        mode: WorkspaceMode,
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<SwitchOutcome, String> {
        // A daemon that isn't ours to stop outlives the switch.
        let attached = state
            .supervisor
            .as_ref()
            .is_some_and(|supervisor| !supervisor.can_stop());
        let outcome = corporate::workspace_switch(
            ready_client(&state),
            &state.pending,
            attached,
            &state.workspace_store,
            mode,
        )
        .await;
        if matches!(outcome, SwitchOutcome::Restarting { .. }) {
            cancel_rotation(&state);
            if let Some(supervisor) = state.supervisor.as_ref() {
                supervisor.stop().await;
            }
            restart_soon(&app);
        }
        Ok(outcome)
    }

    #[tauri::command]
    fn session_resync(state: tauri::State<'_, AppState>) {
        if let Some(hub) = &state.hub {
            hub.resync();
        }
    }

    #[tauri::command]
    async fn session_connect_code(
        code: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<ConnectOutcome, String> {
        let client = state.supervisor.as_ref().and_then(|supervisor| {
            match &*supervisor.subscribe().borrow() {
                DaemonState::Ready { client, .. } => Some(client.clone()),
                _ => None,
            }
        });
        Ok(connect_with_code(client, &code, &state.pending).await)
    }

    #[tauri::command]
    fn session_cancel_connect(state: tauri::State<'_, AppState>) -> bool {
        cancel_pending(&state.pending)
    }

    #[tauri::command]
    async fn session_connect_device(
        device_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<ConnectOutcome, String> {
        Ok(connect_with_device(ready_client(&state), &device_id, &state.pending).await)
    }

    #[tauri::command]
    async fn session_pair_adb(
        device_id: String,
        pairing_code: String,
        pairing_port: Option<u16>,
        state: tauri::State<'_, AppState>,
    ) -> Result<PairAdbOutcome, String> {
        Ok(pair_adb(
            ready_client(&state),
            &device_id,
            &pairing_code,
            pairing_port,
            &state.pending,
        )
        .await)
    }

    #[tauri::command]
    async fn devices_list(state: tauri::State<'_, AppState>) -> Result<ListOutcome, String> {
        Ok(list_devices(ready_client(&state), &state.nicknames).await)
    }

    #[tauri::command]
    async fn devices_forget(
        device_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<ForgetOutcome, String> {
        Ok(forget_device(ready_client(&state), &device_id, &state.nicknames).await)
    }

    #[tauri::command]
    fn device_set_nickname(
        device_id: String,
        nickname: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<NicknameOutcome, String> {
        Ok(set_nickname(&state.nicknames, &device_id, &nickname))
    }

    #[tauri::command]
    async fn devices_presence(
        state: tauri::State<'_, AppState>,
    ) -> Result<PresenceOutcome, String> {
        Ok(device_presence(ready_client(&state), &state.nicknames).await)
    }

    #[tauri::command]
    async fn session_stop(
        session_id: String,
        state: tauri::State<'_, AppState>,
    ) -> Result<StopOutcome, String> {
        let client = state.supervisor.as_ref().and_then(|supervisor| {
            match &*supervisor.subscribe().borrow() {
                DaemonState::Ready { client, .. } => Some(client.clone()),
                _ => None,
            }
        });
        Ok(stop_session(client, &session_id).await)
    }

    #[tauri::command]
    fn adb_status(state: tauri::State<'_, AppState>) -> AdbSnapshot {
        state.adb_status.borrow().clone()
    }

    #[tauri::command]
    async fn adb_connect(adb_addr: String) -> Result<AdbConnectOutcome, String> {
        let adb = adb::installed_adb();
        Ok(adb::adb_connect(&adb, &adb_addr, Duration::from_secs(10)).await)
    }

    #[tauri::command]
    async fn diagnostics_run(state: tauri::State<'_, AppState>) -> Result<DoctorOutcome, String> {
        Ok(run_doctor(ready_client(&state), Duration::from_secs(30)).await)
    }

    #[tauri::command]
    async fn audit_status(state: tauri::State<'_, AppState>) -> Result<AuditOutcome, String> {
        Ok(run_audit_status(ready_client(&state)).await)
    }

    #[tauri::command]
    async fn audit_export(
        app: tauri::AppHandle,
        input: ExportInput,
        choose_folder: bool,
        state: tauri::State<'_, AppState>,
    ) -> Result<ExportOutcome, String> {
        let downloads = app.path().download_dir().ok();
        let dir = if choose_folder {
            if !valid_dates(&input) {
                return Ok(ExportOutcome::InvalidDates);
            }
            match pick(&app, |dialog, done| {
                let dialog = dialog.set_title("Save the audit report in");
                match &downloads {
                    Some(downloads) => dialog.set_directory(downloads),
                    None => dialog,
                }
                .pick_folder(done);
            })
            .await
            {
                Some(dir) => dir,
                None => return Ok(ExportOutcome::Cancelled),
            }
        } else {
            match downloads {
                Some(dir) => dir,
                None => return Ok(ExportOutcome::SaveFailed),
            }
        };
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        Ok(export_report(ready_client(&state), &dir, &input, now_unix).await)
    }

    #[tauri::command]
    fn window_hide(app: tauri::AppHandle) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    }

    #[tauri::command]
    async fn app_quit(
        app: tauri::AppHandle,
        state: tauri::State<'_, AppState>,
    ) -> Result<(), String> {
        if !state.quit_latch.try_begin() {
            return Ok(());
        }
        cancel_rotation(&state);
        let _ = tokio::time::timeout(
            Duration::from_secs(5),
            end_all_sessions(ready_client(&state)),
        )
        .await;
        if let Some(supervisor) = &state.supervisor {
            supervisor.stop().await;
        }
        app.exit(0);
        Ok(())
    }

    /// Start the window and, when a relay is configured, the Solo supervisor.
    ///
    /// Closing the window hides it to the tray; the daemon and its sessions
    /// keep running until Quit (P17).
    pub fn run() {
        let result = tauri::Builder::default()
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                show_main(app);
            }))
            .plugin(tauri_plugin_dialog::init())
            .on_window_event(|window, event| {
                if window.label() == "main" {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            })
            .invoke_handler(tauri::generate_handler![
                daemon_status,
                settings_get,
                settings_apply,
                settings_apply_label,
                settings_pick_relay_ca,
                corporate_status,
                corporate_sign_in,
                corporate_sign_out,
                workspace_switch,
                session_resync,
                session_connect_code,
                session_cancel_connect,
                session_connect_device,
                session_pair_adb,
                session_stop,
                devices_list,
                devices_forget,
                device_set_nickname,
                devices_presence,
                adb_status,
                adb_connect,
                diagnostics_run,
                audit_status,
                audit_export,
                window_hide,
                app_quit
            ])
            .setup(|app| {
                let fallback_relay = resolve_relay(
                    std::env::var("SETU_RELAY_URL").ok(),
                    option_env!("SETU_RELAY_URL"),
                );

                let app_data = app.path().app_data_dir()?;
                let workspace_store = WorkspaceStore::new(&app_data);
                let persisted = workspace_store.load();
                let profile = CorporateProfile::load(&app_data);
                let effective_corporate =
                    persisted == WorkspaceMode::Corporate && profile.is_some();
                let workspace = if effective_corporate {
                    profile
                        .as_ref()
                        .and_then(|profile| Workspace::corporate(&profile.org_slug).ok())
                        .unwrap_or(Workspace::Solo)
                } else {
                    Workspace::Solo
                };
                let state_dir = workspace.state_dir(&app_data);
                let corporate_identity = state_dir.join("identity.jwt");
                if effective_corporate {
                    // The daemon exits when --identity-file is missing; an
                    // empty file is accepted until a valid token arrives.
                    std::fs::create_dir_all(&state_dir)?;
                    crate::identity::token_file::ensure(&corporate_identity)?;
                }
                let nicknames = NicknameStore::new(&state_dir);
                // Settings remain Solo-only.
                let settings = SettingsStore::new(&Workspace::Solo.state_dir(&app_data));
                let stored = settings.load(fallback_relay.as_deref());
                let exe_dir = std::env::current_exe()
                    .ok()
                    .and_then(|exe| exe.parent().map(PathBuf::from))
                    .unwrap_or_else(|| PathBuf::from("."));
                let daemon_path =
                    resolve_daemon_path(std::env::var_os("SETU_DAEMON_PATH"), &exe_dir);
                let adb_path = adb::daemon_adb_path(adb::installed_adb());
                let config = match (effective_corporate, profile.as_ref()) {
                    (true, Some(profile)) => Some(corporate::corporate_config(
                        daemon_path.clone(),
                        profile,
                        stored.label.clone(),
                        computer_name(),
                        corporate_identity.clone(),
                        adb_path,
                    )),
                    _ => build_config(
                        daemon_path.clone(),
                        fallback_relay.clone(),
                        &stored,
                        computer_name(),
                        adb_path,
                    ),
                };
                let initial = match &config {
                    Some(_) => AppStatus::Starting,
                    None => AppStatus::NotConfigured,
                };
                let initial_corporate = corporate::status(
                    profile.as_ref(),
                    persisted,
                    config.is_some(),
                    None,
                    false,
                    None,
                    config.as_ref().and_then(|config| config.label.clone()),
                );
                let supervisor = config.map(|config| {
                    let workspace = workspace.clone();
                    tauri::async_runtime::block_on(async move {
                        Supervisor::start(workspace, app_data, config, SupervisorOptions::default())
                    })
                });

                let states = supervisor.as_ref().map(Supervisor::subscribe);
                let hub_pair = states.as_ref().map(|receiver| {
                    let receiver = receiver.clone();
                    let hub_state_dir = state_dir.clone();
                    tauri::async_runtime::block_on(async move {
                        start_event_hub(receiver, hub_state_dir)
                    })
                });

                // The ADB watcher is independent of the relay: it always runs,
                // and it never starts an ADB server.
                let server = adb::resolve_adb_server(std::env::var("ANDROID_ADB_SERVER_PORT").ok());
                let (watcher, adb_status) =
                    tauri::async_runtime::block_on(async move { adb::start(server) });

                let corporate_watch = if effective_corporate {
                    states
                        .as_ref()
                        .map(|states| (states.clone(), corporate_identity.clone()))
                } else {
                    None
                };

                app.manage(AppState {
                    status: Mutex::new(initial),
                    supervisor,
                    hub: hub_pair.as_ref().map(|(hub, _)| hub.clone()),
                    pending: PendingConnect::default(),
                    nicknames,
                    settings,
                    daemon_path,
                    fallback_relay,
                    quit_latch: QuitLatch::default(),
                    _adb: watcher,
                    adb_status: adb_status.clone(),
                    effective_corporate,
                    profile,
                    workspace_store,
                    corporate: Mutex::new(initial_corporate),
                    corporate_subject: Mutex::new(None),
                    corporate_identity,
                    sign_in_flight: SignInFlight::default(),
                    rotation: std::sync::Mutex::new(None),
                });

                setup_tray(app.handle())?;

                if let Some((mut states, identity_file)) = corporate_watch {
                    let handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        let mut last_generation: Option<u64> = None;
                        loop {
                            let state = states.borrow_and_update().clone();
                            if let Some(managed) = handle.try_state::<AppState>() {
                                match &state {
                                    DaemonState::Ready {
                                        client, generation, ..
                                    } => {
                                        let generation = *generation;
                                        {
                                            let mut status = lock_corporate(&managed);
                                            status.starting = false;
                                        }
                                        if last_generation != Some(generation) {
                                            last_generation = Some(generation);
                                            let identity = corporate::validate_identity(
                                                Some(client.clone()),
                                                &identity_file,
                                            )
                                            .await;
                                            {
                                                let mut status = lock_corporate(&managed);
                                                match identity {
                                                    IdentityState::SignedOut => {
                                                        status.signed_in = None;
                                                        status.needs_sign_in = false;
                                                        status.problem = None;
                                                        *managed
                                                            .corporate_subject
                                                            .lock()
                                                            .unwrap_or_else(
                                                                PoisonError::into_inner,
                                                            ) = None;
                                                    }
                                                    IdentityState::SignedIn {
                                                        subject,
                                                        expires_at,
                                                    } => {
                                                        status.signed_in =
                                                            Some(corporate::SignedIn {
                                                                subject: subject.clone(),
                                                                expires_at,
                                                            });
                                                        status.needs_sign_in = false;
                                                        status.problem = None;
                                                        *managed
                                                            .corporate_subject
                                                            .lock()
                                                            .unwrap_or_else(
                                                                PoisonError::into_inner,
                                                            ) = Some(subject);
                                                    }
                                                    IdentityState::Expired => {
                                                        status.signed_in = None;
                                                        status.needs_sign_in = true;
                                                        status.problem = Some(Problem::Expired);
                                                    }
                                                    IdentityState::Invalid => {
                                                        status.signed_in = None;
                                                        status.needs_sign_in = true;
                                                        status.problem =
                                                            Some(Problem::InvalidToken);
                                                    }
                                                    IdentityState::DaemonError => {
                                                        status.signed_in = None;
                                                        status.needs_sign_in = true;
                                                        status.problem = Some(Problem::Daemon);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    DaemonState::Starting | DaemonState::Restarting { .. } => {
                                        lock_corporate(&managed).starting = true;
                                    }
                                    _ => {
                                        lock_corporate(&managed).starting = false;
                                    }
                                }
                                publish_corporate(&handle, &managed);
                            }
                            if states.changed().await.is_err() {
                                break;
                            }
                        }
                    });
                }

                {
                    let handle = app.handle().clone();
                    let mut adb_status = adb_status;
                    tauri::async_runtime::spawn(async move {
                        loop {
                            let snapshot = adb_status.borrow_and_update().clone();
                            let _ = handle.emit("adb-status", &snapshot);
                            if adb_status.changed().await.is_err() {
                                break;
                            }
                        }
                    });
                }

                if let Some((_, mut messages)) = hub_pair {
                    let handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        while let Some(message) = messages.recv().await {
                            let _ = handle.emit("session-hub", &message);
                        }
                    });
                }

                if let Some(mut states) = states {
                    let handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        let mut version: Option<String> = None;
                        let mut last_generation: Option<u64> = None;

                        loop {
                            // The supervisor may already be Ready when this
                            // task starts; emit the current value before
                            // waiting, so a late UI never sticks on Starting.
                            let state = states.borrow_and_update().clone();
                            version = match &state {
                                DaemonState::Ready {
                                    client, generation, ..
                                } => {
                                    if last_generation == Some(*generation) {
                                        version
                                    } else {
                                        last_generation = Some(*generation);
                                        client.version().await.ok().map(|info| info.version)
                                    }
                                }
                                _ => {
                                    last_generation = None;
                                    None
                                }
                            };

                            let next = status_of(&state, version.clone());
                            if let Some(managed) = handle.try_state::<AppState>() {
                                *lock_status(&managed) = next.clone();
                            }
                            let _ = handle.emit("daemon-status", &next);

                            if states.changed().await.is_err() {
                                break;
                            }
                        }
                    });
                }

                Ok(())
            })
            .run(tauri::generate_context!());

        if let Err(error) = result {
            eprintln!(
                "setu-desktop failed to start: {}",
                crate::log::redact(&error.to_string())
            );
        }
    }

    fn computer_name() -> Option<String> {
        std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .ok()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
    }
}

#[cfg(not(test))]
pub use shell::run;
