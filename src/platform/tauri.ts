import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { WindowPort } from "../app/windowLifecycle";
import type { DaemonPort, DaemonStatus } from "../daemon/status";
import type { AdbConnectOutcome, AdbPort, AdbSnapshot } from "../features/adb/adbStatus";
import type {
  DevicesPort,
  ForgetOutcome,
  ListOutcome,
  NicknameOutcome,
} from "../features/devices/devicesPort";
import type { PresenceOutcome, PresencePort } from "../features/devices/presencePort";
import type { DoctorOutcome, DiagnosticsPort } from "../features/diagnostics/diagnosticsPort";
import type {
  AuditOutcome,
  AuditPort,
  ExportInput,
  ExportOutcome,
} from "../features/audit/auditPort";
import type {
  ApplyOutcome,
  SettingsInput,
  SettingsPort,
  SettingsView,
} from "../features/settings/settingsPort";
import type { ConnectOutcome, PairPort } from "../features/pair/pairPort";
import type { PairAdbOutcome, PairAdbPort } from "../features/pair-adb/pairAdbPort";
import type { SessionPort, StopOutcome } from "../features/session/sessionPort";
import type {
  CorporatePort,
  CorporateStatus,
  CorporateTokenEvent,
  SignInOutcome,
  SignOutOutcome,
  SwitchOutcome,
  WorkspaceMode,
} from "../features/corporate/corporatePort";
import type { HubMessage } from "../state/sessionStore";
import type { SessionHubPort } from "../state/useSessions";

export const tauriDaemonPort: DaemonPort = {
  current() {
    return invoke<DaemonStatus>("daemon_status");
  },
  subscribe(onStatus) {
    return listen<DaemonStatus>("daemon-status", (event) => {
      onStatus(event.payload);
    });
  },
};

export const tauriAuditPort: AuditPort = {
  status() {
    return invoke<AuditOutcome>("audit_status");
  },
  export(input: ExportInput, chooseFolder: boolean) {
    return invoke<ExportOutcome>("audit_export", { input, chooseFolder });
  },
};

export const tauriDiagnosticsPort: DiagnosticsPort = {
  run() {
    return invoke<DoctorOutcome>("diagnostics_run");
  },
};

export const tauriSettingsPort: SettingsPort = {
  get() {
    return invoke<SettingsView>("settings_get");
  },
  apply(input: SettingsInput) {
    return invoke<ApplyOutcome>("settings_apply", { input });
  },
  pickRelayCa() {
    return invoke<string | null>("settings_pick_relay_ca");
  },
  applyLabel(label) {
    return invoke<ApplyOutcome>("settings_apply_label", { label });
  },
};

export const tauriPairPort: PairPort = {
  connect(code) {
    return invoke<ConnectOutcome>("session_connect_code", { code });
  },
  cancel() {
    return invoke<boolean>("session_cancel_connect");
  },
};

export const tauriPairAdbPort: PairAdbPort = {
  pair(deviceId, code, port) {
    return invoke<PairAdbOutcome>("session_pair_adb", {
      deviceId,
      pairingCode: code,
      pairingPort: port,
    });
  },
  cancel() {
    return invoke<boolean>("session_cancel_connect");
  },
};

export const tauriSessionHubPort: SessionHubPort = {
  resync() {
    return invoke<undefined>("session_resync");
  },
  subscribe(onMessage) {
    return listen<HubMessage>("session-hub", (event) => {
      onMessage(event.payload);
    });
  },
};

export const tauriCorporatePort: CorporatePort = {
  status() {
    return invoke<CorporateStatus>("corporate_status");
  },
  signIn() {
    return invoke<SignInOutcome>("corporate_sign_in");
  },
  signOut() {
    return invoke<SignOutOutcome>("corporate_sign_out");
  },
  switchWorkspace(mode: WorkspaceMode) {
    return invoke<SwitchOutcome>("workspace_switch", { mode });
  },
  subscribeStatus(onStatus) {
    return listen<CorporateStatus>("corporate-status", (event) => {
      onStatus(event.payload);
    });
  },
  subscribeToken(onEvent) {
    return listen<HubMessage>("session-hub", (event) => {
      const message = event.payload;
      if (message.kind !== "event") {
        return;
      }
      if (message.event.type === "token_updated") {
        const update: CorporateTokenEvent = {
          kind: "updated",
          subject: message.event.subject,
          expires_at: message.event.expires_at,
        };
        onEvent(update);
      } else if (message.event.type === "identity_rejected") {
        onEvent({ kind: "rejected" });
      }
    });
  },
};

export const tauriDevicesPort: DevicesPort = {
  list() {
    return invoke<ListOutcome>("devices_list");
  },
  forget(deviceId) {
    return invoke<ForgetOutcome>("devices_forget", { deviceId });
  },
  setNickname(deviceId, nickname) {
    return invoke<NicknameOutcome>("device_set_nickname", { deviceId, nickname });
  },
  connect(deviceId) {
    return invoke<ConnectOutcome>("session_connect_device", { deviceId });
  },
  cancelConnect() {
    return invoke<boolean>("session_cancel_connect");
  },
};

export const tauriPresencePort: PresencePort = {
  presence() {
    return invoke<PresenceOutcome>("devices_presence");
  },
};

export const tauriSessionPort: SessionPort = {
  stop(sessionId) {
    return invoke<StopOutcome>("session_stop", { sessionId });
  },
};

export const tauriWindowPort: WindowPort = {
  hide() {
    return invoke<undefined>("window_hide");
  },
  quit() {
    return invoke<undefined>("app_quit");
  },
  onQuitRequested(cb) {
    return listen("quit-requested", () => {
      cb();
    });
  },
};

export const tauriAdbPort: AdbPort = {
  current() {
    return invoke<AdbSnapshot>("adb_status");
  },
  subscribe(onSnapshot) {
    return listen<AdbSnapshot>("adb-status", (event) => {
      onSnapshot(event.payload);
    });
  },
  connect(adbAddr) {
    return invoke<AdbConnectOutcome>("adb_connect", { adbAddr });
  },
};
