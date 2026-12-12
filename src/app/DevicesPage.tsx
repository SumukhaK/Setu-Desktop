import type { Clock } from "../state/clock";
import type { WorkspaceMode } from "../features/corporate/corporatePort";
import { CorporateDirectory } from "../features/devices/CorporateDirectory";
import { DeviceList } from "../features/devices/DeviceList";
import type { DevicesPort } from "../features/devices/devicesPort";
import type { PresencePort } from "../features/devices/presencePort";

export function DevicesPage({
  mode,
  port,
  presencePort,
  clock,
  epoch,
  liveDeviceIds,
  onSignIn,
}: {
  mode: WorkspaceMode;
  port: DevicesPort;
  presencePort?: PresencePort;
  clock: Clock;
  epoch: number;
  liveDeviceIds: readonly string[];
  onSignIn?: () => void;
}) {
  const corporate = mode === "corporate" && presencePort !== undefined;
  return (
    <>
      <header className="page-heading">
        <div>
          <h1 tabIndex={-1}>Devices</h1>
          <p>
            {corporate
              ? "Devices your organization lets you use"
              : "Paired phones on this computer"}
          </p>
        </div>
      </header>
      {mode === "corporate" && presencePort !== undefined ? (
        <CorporateDirectory
          presencePort={presencePort}
          devicesPort={port}
          clock={clock}
          epoch={epoch}
          liveDeviceIds={liveDeviceIds}
          onSignIn={onSignIn}
        />
      ) : (
        <DeviceList port={port} liveDeviceIds={liveDeviceIds} />
      )}
    </>
  );
}
