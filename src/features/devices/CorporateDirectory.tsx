import { useState } from "react";

import type { Clock } from "../../state/clock";
import { availabilityOf } from "../../state/presenceStore";
import type { Availability } from "../../state/presenceStore";
import { usePresence } from "../../state/usePresence";
import { DeviceDetail } from "./DeviceDetail";
import type { DevicesPort } from "./devicesPort";
import type { PresencePort } from "./presencePort";

const STATUS: Record<Availability, string> = {
  online: "Online",
  offline: "Offline",
  unknown: "Last seen unknown",
};

function rowLabel(
  nickname: string | null,
  deviceId: string,
  availability: Availability,
  sessions: number,
): string {
  const name = nickname === null ? deviceId : `${nickname} · ${deviceId}`;
  const suffix =
    availability === "online" && sessions > 0
      ? sessions === 1
        ? " · 1 session open"
        : ` · ${String(sessions)} sessions open`
      : "";
  return `${name} · ${STATUS[availability]}${suffix}`;
}

export function CorporateDirectory({
  presencePort,
  devicesPort,
  clock,
  epoch,
  liveDeviceIds,
  onSignIn,
}: {
  presencePort: PresencePort;
  devicesPort: DevicesPort;
  clock: Clock;
  epoch: number;
  liveDeviceIds: readonly string[];
  onSignIn?: () => void;
}) {
  const presence = usePresence(presencePort, clock, epoch, true);
  const [selected, setSelected] = useState<string | null>(null);

  return (
    <section aria-labelledby="organization-devices-heading" className="card device-card">
      <h2 id="organization-devices-heading">Organization devices</h2>
      {presence.message !== null && (
        <>
          <p role="alert" className="notice">
            {presence.message}
          </p>
          <button type="button" className="button secondary" onClick={presence.refresh}>
            Refresh
          </button>
        </>
      )}
      {presence.receivedAt !== null && presence.rows.length === 0 && presence.message === null && (
        <p className="device-empty">Your organization hasn't granted you any devices.</p>
      )}
      <div className="list">
        {presence.rows.map((row) => {
          const availability = availabilityOf(presence, row, clock.now());
          return (
            <div key={row.device_id}>
              <button
                type="button"
                className="list-row"
                onClick={() => {
                  setSelected(row.device_id);
                }}
              >
                {rowLabel(row.nickname, row.device_id, availability, row.sessions)}
              </button>
              {selected === row.device_id && (
                <DeviceDetail
                  device={row}
                  connected={liveDeviceIds.includes(row.device_id)}
                  port={devicesPort}
                  onChanged={presence.refresh}
                  canForget={false}
                  mode="corporate"
                  onSignIn={onSignIn}
                />
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}
