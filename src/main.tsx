import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import type { CorporateStatus } from "./features/corporate/corporatePort";
import {
  tauriAdbPort,
  tauriAuditPort,
  tauriCorporatePort,
  tauriDaemonPort,
  tauriDevicesPort,
  tauriDiagnosticsPort,
  tauriPairAdbPort,
  tauriPairPort,
  tauriPresencePort,
  tauriSessionHubPort,
  tauriSessionPort,
  tauriSettingsPort,
  tauriWindowPort,
} from "./platform/tauri";
import "./styles/app.css";

const root = document.getElementById("root");
if (root === null) {
  throw new Error("Missing #root element");
}

async function start() {
  // The Rust start is authoritative: read the workspace status once before
  // the first render. A failed read renders a blocking alert, not Solo.
  let initialCorporate: CorporateStatus | null;
  try {
    initialCorporate = await tauriCorporatePort.status();
  } catch {
    initialCorporate = null;
  }

  createRoot(root as HTMLElement).render(
    <StrictMode>
      <App
        port={tauriDaemonPort}
        hubPort={tauriSessionHubPort}
        pairPort={tauriPairPort}
        pairAdbPort={import.meta.env.VITE_SETU_ADB_PAIR === "1" ? tauriPairAdbPort : undefined}
        adbPort={tauriAdbPort}
        sessionPort={tauriSessionPort}
        clipboard={navigator.clipboard}
        devicesPort={tauriDevicesPort}
        presencePort={tauriPresencePort}
        diagnosticsPort={tauriDiagnosticsPort}
        settingsPort={tauriSettingsPort}
        auditPort={tauriAuditPort}
        windowPort={tauriWindowPort}
        corporate={tauriCorporatePort}
        initialCorporate={initialCorporate}
      />
    </StrictMode>,
  );
}

void start();
