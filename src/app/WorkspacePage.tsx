import { StatusStrip } from "../daemon/StatusStrip";
import { useDaemonStatus } from "../daemon/status";
import type { DaemonPort } from "../daemon/status";
import type { AdbPort, AdbSnapshot } from "../features/adb/adbStatus";
import { SignIn, signInMessage } from "../features/corporate/SignIn";
import type {
  CorporateProblem,
  CorporateSignedIn,
  SignInOutcome,
  SignOutOutcome,
} from "../features/corporate/corporatePort";
import { SignOut } from "../features/corporate/SignOut";
import { CorporateDirectory } from "../features/devices/CorporateDirectory";
import { DeviceList } from "../features/devices/DeviceList";
import type { DevicesPort } from "../features/devices/devicesPort";
import type { PresencePort } from "../features/devices/presencePort";
import { PairDialog } from "../features/pair/PairDialog";
import type { PairAdbPort } from "../features/pair-adb/pairAdbPort";
import type { ConnectOutcome, PairPort } from "../features/pair/pairPort";
import { EndedNotice } from "../features/session/EndedNotice";
import { SessionCard } from "../features/session/SessionCard";
import type { SessionPort } from "../features/session/sessionPort";
import type { Clock } from "../state/clock";
import { endedKey } from "../state/sessionStore";
import type { EndedSession, LiveSession } from "../state/sessionStore";
import { Icon } from "./Icon";

// EndedNotice only calls reconnect when Reconnect is visible, which requires
// a devices port. This placeholder keeps the single required prop without
// inventing a second "no port" state inside the component.
const noReconnect = (): Promise<ConnectOutcome> => Promise.resolve({ outcome: "cancelled" });

export function WorkspacePage({
  port,
  sessions,
  adb,
  clock,
  adbPort,
  sessionPort,
  clipboard,
  pairPort,
  pairAdbPort,
  pairing,
  onPair,
  onPairingClose,
  pairDraft,
  onPairDraftChange,
  ended,
  onDismissEnded,
  devicesPort,
  presencePort,
  epoch = 0,
  onMoveToTray,
  onOpenSettings,
  mode = "solo",
  org = null,
  relay = null,
  starting = false,
  signedIn = null,
  needsSignIn = false,
  problem = null,
  signInOutcome = null,
  signInBusy = false,
  tokenRejected = false,
  onSignIn,
  onSignOut,
  onOpenDiagnostics,
  label = null,
}: {
  port: DaemonPort;
  sessions: readonly LiveSession[];
  adb: AdbSnapshot | null;
  clock: Clock;
  adbPort: AdbPort | null;
  sessionPort: SessionPort;
  clipboard: { writeText(s: string): Promise<void> };
  pairPort?: PairPort;
  pairAdbPort?: PairAdbPort;
  pairing: boolean;
  onPair: () => void;
  onPairingClose: () => void;
  pairDraft: string;
  onPairDraftChange: (value: string) => void;
  ended: readonly EndedSession[];
  onDismissEnded: (session: EndedSession) => void;
  devicesPort?: DevicesPort;
  presencePort?: PresencePort;
  epoch?: number;
  onMoveToTray?: () => void;
  onOpenSettings?: () => void;
  mode?: "solo" | "corporate";
  org?: string | null;
  relay?: string | null;
  starting?: boolean;
  signedIn?: CorporateSignedIn | null;
  needsSignIn?: boolean;
  problem?: CorporateProblem | null;
  signInOutcome?: SignInOutcome | null;
  signInBusy?: boolean;
  tokenRejected?: boolean;
  onSignIn?: () => void;
  onSignOut?: () => Promise<SignOutOutcome>;
  onOpenDiagnostics?: () => void;
  label?: string | null;
}) {
  const daemon = useDaemonStatus(port);
  const noRelay = daemon?.state === "not_configured";
  // The saved list and the directory both come from the running service, so they
  // wait for it instead of flashing a "service isn't ready" alert at startup.
  const generation = daemon?.state === "ready" ? daemon.generation : null;
  const liveDeviceIds = sessions.map((session) => session.deviceId);
  const reconnect = devicesPort?.connect.bind(devicesPort);
  const count = sessions.length;
  const corporate = mode === "corporate";
  const line =
    count === 0 ? "No live sessions" : `${String(count)} live session${count === 1 ? "" : "s"}`;
  // A rejected new credential keeps the old signed-in subject visible; the
  // copy moves into the signed-in view instead of replacing it (P12).
  const signedInNotice =
    corporate && signedIn !== null ? signInMessage(signInOutcome, problem, needsSignIn) : null;

  return (
    <>
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Workspace</h1>
          <p>
            {corporate
              ? `This computer · ${org ?? "Corporate"} · Corporate policy`
              : "This computer · Solo · Local-first"}
          </p>
          {corporate && signedIn !== null && (
            <p className="muted">
              Signed in as {signedIn.subject} · Expires{" "}
              {new Date(signedIn.expires_at).toLocaleString()}
            </p>
          )}
          {corporate && label !== null && (
            <p className="muted">Phones see this computer as “{label}” (unverified).</p>
          )}
        </div>
        {onMoveToTray !== undefined && (
          <button type="button" className="button secondary" onClick={onMoveToTray}>
            Move to tray
          </button>
        )}
      </header>
      {corporate && onSignOut !== undefined && (
        <SignOut
          signedIn={signedIn !== null || needsSignIn}
          liveDeviceIds={liveDeviceIds}
          onSignOut={onSignOut}
        />
      )}
      {problem === "profile" && (
        <p role="alert" className="notice">
          Corporate configuration is missing or invalid. Ask your IT administrator.
        </p>
      )}
      {tokenRejected && (
        <p role="alert" className="notice">
          The new token was rejected. Sign in again.
        </p>
      )}
      {signedInNotice !== null && (
        <div role="alert" className="notice signed-in-notice">
          <p>{signedInNotice}</p>
          {needsSignIn &&
            signInOutcome?.outcome !== "different_subject" &&
            onSignIn !== undefined && (
              <button type="button" className="button secondary" onClick={onSignIn}>
                Sign in via SSO
              </button>
            )}
        </div>
      )}
      <StatusStrip status={daemon} />
      {noRelay && onOpenSettings !== undefined && (
        <section className="card standard-card relay-card">
          <h2>Add a relay to get started</h2>
          <p>
            Setu reaches your phone through a relay. Use the same relay address on this computer and
            on the phone.
          </p>
          <div className="button-row">
            <button type="button" className="button primary" onClick={onOpenSettings}>
              Open Settings
            </button>
          </div>
        </section>
      )}
      {corporate && signedIn === null && onSignIn !== undefined && (
        <SignIn
          org={org}
          relay={relay}
          starting={starting}
          busy={signInBusy}
          needsSignIn={needsSignIn}
          problem={problem}
          outcome={signInOutcome}
          onSignIn={onSignIn}
        />
      )}
      <p>{line}</p>
      {ended.map((session) => (
        <EndedNotice
          key={endedKey(session)}
          ended={session}
          canReconnect={reconnect !== undefined && session.deviceId !== null}
          reconnect={reconnect ?? noReconnect}
          onDismiss={() => {
            onDismissEnded(session);
          }}
          mode={mode}
          onSignIn={corporate ? onSignIn : undefined}
        />
      ))}
      {sessions.map((session) => (
        <SessionCard
          key={session.sessionId}
          session={session}
          adb={adb}
          clock={clock}
          adbPort={adbPort}
          pairAdbPort={pairAdbPort}
          onOpenDiagnostics={onOpenDiagnostics}
          mode={mode}
          sessionPort={sessionPort}
          clipboard={clipboard}
        />
      ))}
      {corporate && <p className="muted">Device access is managed by your organization.</p>}
      {corporate &&
        generation !== null &&
        signedIn !== null &&
        !needsSignIn &&
        devicesPort !== undefined &&
        presencePort !== undefined && (
          <CorporateDirectory
            presencePort={presencePort}
            devicesPort={devicesPort}
            clock={clock}
            epoch={epoch}
            liveDeviceIds={liveDeviceIds}
            onSignIn={onSignIn}
          />
        )}
      {pairPort !== undefined && !corporate && (
        <>
          <button type="button" className="button primary" disabled={noRelay} onClick={onPair}>
            <Icon name="plus" />
            Pair new device
          </button>
          {pairing && (
            <PairDialog
              port={pairPort}
              draft={pairDraft}
              onDraftChange={onPairDraftChange}
              onClose={onPairingClose}
            />
          )}
        </>
      )}
      {!corporate && generation !== null && devicesPort !== undefined && (
        <DeviceList key={generation} port={devicesPort} liveDeviceIds={liveDeviceIds} />
      )}
    </>
  );
}
