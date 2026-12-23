import { useCallback, useEffect, useRef, useState } from "react";

import { DevicesPage } from "./app/DevicesPage";
import { DiagnosticsPage } from "./features/diagnostics/DiagnosticsPage";
import { AuditPage } from "./features/audit/AuditPage";
import { SettingsPage } from "./features/settings/SettingsPage";
import { WorkspaceSwitch } from "./features/corporate/WorkspaceSwitch";
import type {
  CorporatePort,
  CorporateStatus,
  SignInOutcome,
  SignOutOutcome,
  SwitchOutcome,
  WorkspaceMode,
} from "./features/corporate/corporatePort";
import { QuitConfirm } from "./app/QuitConfirm";
import { Shell } from "./app/Shell";
import type { Page } from "./app/Shell";
import { WorkspacePage } from "./app/WorkspacePage";
import type { WindowPort } from "./app/windowLifecycle";
import type { DaemonPort } from "./daemon/status";
import type { AdbPort } from "./features/adb/adbStatus";
import { useAdbStatus } from "./features/adb/useAdbStatus";
import type { DevicesPort } from "./features/devices/devicesPort";
import type { PresencePort } from "./features/devices/presencePort";
import type { AuditPort } from "./features/audit/auditPort";
import type { DiagnosticsPort } from "./features/diagnostics/diagnosticsPort";
import type { SettingsPort } from "./features/settings/settingsPort";
import type { PairPort } from "./features/pair/pairPort";
import type { PairAdbPort } from "./features/pair-adb/pairAdbPort";
import type { SessionPort } from "./features/session/sessionPort";
import { systemClock } from "./state/clock";
import type { Clock } from "./state/clock";
import { endedKey } from "./state/sessionStore";
import { useSessions } from "./state/useSessions";
import type { SessionHubPort } from "./state/useSessions";

const noSessionPort: SessionPort = {
  stop: () => Promise.resolve({ outcome: "not_ready" }),
};
const noClipboard = { writeText: () => Promise.resolve() };

export function App({
  port,
  hubPort,
  pairPort,
  pairAdbPort,
  adbPort,
  sessionPort,
  clipboard,
  clock = systemClock,
  devicesPort,
  presencePort,
  windowPort,
  diagnosticsPort,
  settingsPort,
  auditPort,
  corporate,
  initialCorporate,
}: {
  port: DaemonPort;
  hubPort: SessionHubPort;
  pairPort?: PairPort;
  pairAdbPort?: PairAdbPort;
  adbPort?: AdbPort;
  sessionPort?: SessionPort;
  clipboard?: { writeText(s: string): Promise<void> };
  clock?: Clock;
  devicesPort?: DevicesPort;
  presencePort?: PresencePort;
  windowPort?: WindowPort;
  diagnosticsPort?: DiagnosticsPort;
  settingsPort?: SettingsPort;
  auditPort?: AuditPort;
  corporate?: CorporatePort;
  initialCorporate?: CorporateStatus | null;
}) {
  const stopPort = sessionPort ?? noSessionPort;
  const targetClipboard = clipboard ?? noClipboard;
  const sessions = useSessions(hubPort, clock);
  const adb = useAdbStatus(adbPort ?? null);
  const [pairing, setPairing] = useState(false);
  const [page, setPage] = useState<Page>("workspace");
  const [dismissedEnded, setDismissedEnded] = useState<ReadonlySet<string>>(
    () => new Set<string>(),
  );
  const [quitRequested, setQuitRequested] = useState(false);
  const [quitError, setQuitError] = useState(false);
  const [pairDraft, setPairDraft] = useState("");
  const quitStarted = useRef(false);
  const live = Object.values(sessions.live);
  const [corporateStatus, setCorporateStatus] = useState<CorporateStatus | null>(
    initialCorporate ?? null,
  );
  const [bootstrapFailed, setBootstrapFailed] = useState(initialCorporate === null);
  const [signInOutcome, setSignInOutcome] = useState<SignInOutcome | null>(null);
  const [signingIn, setSigningIn] = useState(false);
  const [tokenRejected, setTokenRejected] = useState(false);
  const [switchOpen, setSwitchOpen] = useState(false);
  const [switchOutcome, setSwitchOutcome] = useState<SwitchOutcome | null>(null);
  const [switching, setSwitching] = useState(false);
  const mode = corporateStatus?.mode ?? "solo";
  const corporateMode = mode === "corporate";
  const org = corporateStatus?.org ?? null;
  const items: Page[] = ["workspace"];
  if (devicesPort !== undefined && (!corporateMode || presencePort !== undefined)) {
    items.push("devices");
  }
  if (auditPort !== undefined) {
    items.push("audit");
  }
  if (diagnosticsPort !== undefined) {
    items.push("diagnostics");
  }
  if (settingsPort !== undefined) {
    items.push("settings");
  }
  const endedNotices = sessions.ended.filter(
    (session) => session.reason !== "closed" && !dismissedEnded.has(endedKey(session)),
  );

  useEffect(() => {
    if (windowPort === undefined) {
      return;
    }
    const lifecycle: { active: boolean; unsubscribe: (() => void) | null } = {
      active: true,
      unsubscribe: null,
    };
    void windowPort
      .onQuitRequested(() => {
        if (lifecycle.active) {
          // A fresh quit request dismisses a stale failure alert.
          setQuitError(false);
          setQuitRequested(true);
        }
      })
      .then((stop) => {
        if (lifecycle.active) {
          lifecycle.unsubscribe = stop;
        } else {
          stop();
        }
      })
      .catch(() => undefined);
    return () => {
      lifecycle.active = false;
      if (lifecycle.unsubscribe !== null) {
        lifecycle.unsubscribe();
      }
    };
  }, [windowPort]);

  // The initial status is fetched by main.tsx before the first render; a
  // failed fetch or a rejected subscribe is a blocking alert, never a silent
  // Solo fallback (the Rust start is authoritative).
  useEffect(() => {
    if (corporate === undefined) {
      return;
    }
    const lifecycle: {
      active: boolean;
      stops: Array<() => void>;
    } = { active: true, stops: [] };
    const remember = (stop: () => void) => {
      if (lifecycle.active) {
        lifecycle.stops.push(stop);
      } else {
        stop();
      }
    };
    void (async () => {
      try {
        if (initialCorporate === undefined) {
          const status = await corporate.status();
          if (lifecycle.active) {
            setCorporateStatus(status);
          }
        }
        remember(
          await corporate.subscribeStatus((status) => {
            if (!lifecycle.active) {
              return;
            }
            setCorporateStatus(status);
            if (status.signed_in !== null) {
              setTokenRejected(false);
            }
          }),
        );
        remember(
          await corporate.subscribeToken((event) => {
            if (!lifecycle.active) {
              return;
            }
            if (event.kind === "rejected") {
              setTokenRejected(true);
              return;
            }
            setCorporateStatus((current) =>
              current === null
                ? current
                : {
                    ...current,
                    signed_in: { subject: event.subject, expires_at: event.expires_at },
                    needs_sign_in: false,
                    problem: null,
                  },
            );
            setSignInOutcome(null);
            setTokenRejected(false);
          }),
        );
      } catch {
        if (lifecycle.active) {
          setBootstrapFailed(true);
        }
      }
    })();
    return () => {
      lifecycle.active = false;
      for (const stop of lifecycle.stops) {
        stop();
      }
    };
  }, [corporate, initialCorporate]);

  const signIn = useCallback(() => {
    if (corporate === undefined || signingIn) {
      return;
    }
    setSigningIn(true);
    setSignInOutcome(null);
    void corporate
      .signIn()
      .then((outcome) => {
        setSignInOutcome(outcome);
        if (outcome.outcome === "signed_in" || outcome.outcome === "save_failed") {
          setTokenRejected(false);
        }
      })
      .catch(() => {
        setSignInOutcome({ outcome: "daemon_unavailable" });
      })
      .finally(() => {
        setSigningIn(false);
      });
  }, [corporate, signingIn]);

  const signOut = useCallback(async (): Promise<SignOutOutcome> => {
    if (corporate === undefined) {
      return { outcome: "failed" };
    }
    const outcome = await corporate.signOut();
    if (outcome.outcome === "signed_out" || outcome.outcome === "signed_out_not_owned") {
      setSignInOutcome(null);
      setTokenRejected(false);
    }
    return outcome;
  }, [corporate]);

  const chooseWorkspace = useCallback(
    (target: WorkspaceMode) => {
      if (corporate === undefined || switching) {
        return;
      }
      if (target === mode) {
        setSwitchOpen(false);
        return;
      }
      setSwitching(true);
      setSwitchOutcome(null);
      void corporate
        .switchWorkspace(target)
        .then((outcome) => {
          setSwitchOutcome(outcome);
        })
        .catch(() => {
          setSwitchOutcome({ outcome: "unavailable" });
        })
        .finally(() => {
          setSwitching(false);
        });
    },
    [corporate, mode, switching],
  );

  // A rejected `app_quit` resets the guard so Quit can be retried, hides the
  // confirm and shows the failure alert (UK-04).
  const attemptQuit = useCallback(() => {
    if (windowPort === undefined || quitStarted.current) {
      return;
    }
    quitStarted.current = true;
    void windowPort.quit().catch(() => {
      quitStarted.current = false;
      setQuitRequested(false);
      setQuitError(true);
    });
  }, [windowPort]);

  useEffect(() => {
    if (!quitRequested || live.length !== 0) {
      return;
    }
    attemptQuit();
  }, [windowPort, quitRequested, live.length, attemptQuit]);

  if (bootstrapFailed) {
    return (
      <Shell page={page} onNavigate={setPage} items={[]} mode="solo" org={null}>
        <p role="alert" className="notice">
          Couldn't load the workspace. Restart Setu.
        </p>
      </Shell>
    );
  }

  return (
    <Shell
      page={page}
      onNavigate={setPage}
      items={items}
      mode={mode}
      org={org}
      onOpenSwitch={
        corporate === undefined
          ? undefined
          : () => {
              setSwitchOutcome(null);
              setSwitchOpen(true);
            }
      }
    >
      {switchOpen && corporate !== undefined && corporateStatus !== null && (
        <WorkspaceSwitch
          current={mode}
          configured={corporateStatus.configured}
          org={org}
          busy={switching}
          outcome={switchOutcome}
          onSelect={chooseWorkspace}
          onClose={() => {
            setSwitchOpen(false);
            setSwitchOutcome(null);
          }}
        />
      )}
      {quitError && (
        <p role="alert" className="notice">
          Couldn't quit Setu. Try again.
        </p>
      )}
      {quitRequested && live.length > 0 && (
        <QuitConfirm
          count={live.length}
          onQuit={attemptQuit}
          onCancel={() => {
            setQuitRequested(false);
          }}
        />
      )}
      {page === "workspace" ? (
        <WorkspacePage
          port={port}
          sessions={live}
          adb={adb}
          clock={clock}
          adbPort={adbPort ?? null}
          sessionPort={stopPort}
          clipboard={targetClipboard}
          pairPort={pairPort}
          pairAdbPort={pairAdbPort}
          pairing={pairing}
          onPair={() => {
            setPairing(true);
          }}
          onPairingClose={() => {
            setPairing(false);
            setPairDraft("");
          }}
          pairDraft={pairDraft}
          onPairDraftChange={setPairDraft}
          ended={endedNotices}
          onDismissEnded={(session) => {
            setDismissedEnded((current) => new Set(current).add(endedKey(session)));
          }}
          devicesPort={devicesPort}
          presencePort={presencePort}
          epoch={sessions.epoch}
          mode={mode}
          label={corporateStatus?.label ?? null}
          org={org}
          relay={corporateStatus?.relay ?? null}
          starting={corporateStatus?.starting ?? false}
          signedIn={corporateStatus?.signed_in ?? null}
          needsSignIn={corporateStatus?.needs_sign_in ?? false}
          problem={corporateStatus?.problem ?? null}
          signInOutcome={signInOutcome}
          signInBusy={signingIn}
          tokenRejected={tokenRejected}
          onSignIn={corporate === undefined ? undefined : signIn}
          onSignOut={corporate === undefined ? undefined : signOut}
          onOpenDiagnostics={
            items.includes("diagnostics")
              ? () => {
                  setPage("diagnostics");
                }
              : undefined
          }
          onOpenSettings={
            items.includes("settings")
              ? () => {
                  setPage("settings");
                }
              : undefined
          }
          onMoveToTray={
            windowPort === undefined
              ? undefined
              : () => {
                  void windowPort.hide();
                }
          }
        />
      ) : page === "devices" ? (
        devicesPort !== undefined ? (
          <DevicesPage
            mode={mode}
            port={devicesPort}
            presencePort={presencePort}
            clock={clock}
            epoch={sessions.epoch}
            liveDeviceIds={live.map((session) => session.deviceId)}
            onSignIn={corporateMode ? signIn : undefined}
          />
        ) : null
      ) : page === "audit" && auditPort !== undefined ? (
        <AuditPage port={auditPort} />
      ) : page === "diagnostics" && diagnosticsPort !== undefined ? (
        <DiagnosticsPage port={diagnosticsPort} clipboard={targetClipboard} />
      ) : page === "settings" && settingsPort !== undefined ? (
        <SettingsPage
          port={settingsPort}
          liveDeviceIds={live.map((session) => session.deviceId)}
          managed={corporateMode ? { org, relay: corporateStatus?.relay ?? null } : null}
        />
      ) : null}
    </Shell>
  );
}
