import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { integrityView } from "./auditText";
import type { AuditOutcome, AuditPort, AuditSummary, ChainView, ExportOutcome } from "./auditPort";
import { AuditPage } from "./AuditPage";

const chain = (integrity: ChainView["integrity"]): ChainView => ({
  integrity,
  anchor:
    integrity === "verified" ? "verified" : integrity === "tampered" ? "invalid" : "unverified",
  records: 8,
  broken_at: integrity === "tampered" ? 4 : null,
  problem: integrity === "tampered" ? "A record hash mismatch." : null,
  warnings: integrity === "unverified" ? ["The anchor key is unavailable."] : [],
});

const summary: AuditSummary = {
  records: 10,
  sessions: 2,
  operations: 4,
  denials: 1,
  first_event: "2026-11-01T00:00:00Z",
  last_event: "2026-11-02T00:00:00Z",
  recent: [
    {
      device: "pixel-7",
      transport: "relay-wss",
      start: "2026-11-02T00:00:00Z",
      end: "2026-11-02T00:10:00Z",
      end_reason: "closed",
    },
    {
      device: "tablet-9",
      transport: "lan",
      start: "2026-11-01T00:00:00Z",
      end: "",
      end_reason: "",
    },
  ],
};

function status(
  integrity: ChainView["integrity"],
  summaryValue: AuditSummary | null = summary,
): AuditOutcome {
  return { outcome: "status", chain: chain(integrity), summary: summaryValue };
}

function fakePort(
  statusRun: AuditPort["status"],
  exportRun: AuditPort["export"] = vi.fn(() =>
    Promise.resolve<ExportOutcome>({
      outcome: "saved",
      path: "C:/Downloads/setu-audit-1.json",
      tampered: false,
    }),
  ),
): AuditPort {
  return { status: statusRun, export: exportRun };
}

function deferred<T>(): { promise: Promise<T>; resolve(value: T): void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return {
    promise,
    resolve: (value) => {
      resolve(value);
    },
  };
}

describe("AuditPage", () => {
  it("shows loading, then the verified badge and coverage", async () => {
    const pending = deferred<AuditOutcome>();
    const port = fakePort(() => pending.promise);
    render(<AuditPage port={port} />);
    expect(screen.getByRole("status")).toHaveTextContent("Reading the local audit log…");

    await act(async () => {
      pending.resolve(status("verified"));
      await pending.promise;
    });

    expect(
      screen.getByRole("heading", { level: 1, name: "This computer's audit log" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Verified")).toBeInTheDocument();
    expect(screen.getByText("The hash chain and signed anchor verified.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Coverage" })).toBeInTheDocument();
    expect(screen.getByText("Operation-level")).toBeInTheDocument();
    expect(screen.getByText("pixel-7")).toBeInTheDocument();
    expect(screen.getByText("tablet-9")).toBeInTheDocument();
  });

  it.each(["verified", "unverified", "tampered"] as const)(
    "renders the %s badge and body, plus details when present",
    async (integrity) => {
      render(<AuditPage port={fakePort(() => Promise.resolve(status(integrity)))} />);
      const [label, , body] = integrityView(integrity);
      expect(await screen.findByText(label)).toBeInTheDocument();
      expect(screen.getByText(body)).toBeInTheDocument();
      if (integrity === "tampered") {
        expect(screen.getByText("First broken record: 4.")).toBeInTheDocument();
        expect(screen.getByText("A record hash mismatch.")).toBeInTheDocument();
      }
      if (integrity === "unverified") {
        expect(screen.getByText("The anchor key is unavailable.")).toBeInTheDocument();
      }
    },
  );

  it.each<[AuditOutcome, string]>([
    [{ outcome: "disabled" }, "Audit is off for this workspace. You can turn it on in Settings."],
    [{ outcome: "not_ready" }, "The Setu service isn't ready. Try again when it is."],
    [{ outcome: "timed_out" }, "Verification took too long. Try again."],
    [{ outcome: "failed", code: -32603 }, "Couldn't verify the audit log. Try again."],
  ])("shows Unverified for %j", async (outcome, copy) => {
    render(<AuditPage port={fakePort(() => Promise.resolve(outcome))} />);
    expect(await screen.findByText("Unverified")).toBeInTheDocument();
    expect(screen.getByText(copy)).toBeInTheDocument();
    expect(screen.queryByText("Verified")).toBeNull();
  });

  it("treats a rejected status as failed and never verified", async () => {
    render(<AuditPage port={fakePort(() => Promise.reject(new Error("ipc")))} />);
    expect(await screen.findByText("Unverified")).toBeInTheDocument();
    expect(screen.getByText("Couldn't verify the audit log. Try again.")).toBeInTheDocument();
    expect(screen.queryByText("Verified")).toBeNull();
  });

  it("hides Coverage when there is no summary", async () => {
    render(<AuditPage port={fakePort(() => Promise.resolve(status("verified", null)))} />);
    expect(await screen.findByText("Verified")).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Coverage" })).toBeNull();
  });

  it("renders Coverage as a detail list with each term and value in a div", async () => {
    render(<AuditPage port={fakePort(() => Promise.resolve(status("verified")))} />);
    await screen.findByText("Verified");

    const list = document.querySelector("dl.detail-list");
    expect(list).not.toBeNull();
    const term = screen.getByText("Records");
    const row = term.closest("div");
    expect(row).not.toBeNull();
    expect(row).toHaveTextContent("Records10");
  });

  it("puts a saved export result directly after the heading", async () => {
    render(
      <AuditPage
        port={fakePort(
          () => Promise.resolve(status("verified")),
          () =>
            Promise.resolve({
              outcome: "saved",
              path: "C:/Downloads/a.json",
              tampered: false,
            }),
        )}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));
    fireEvent.click(screen.getByRole("button", { name: "Save to Downloads" }));

    const savedLine = await screen.findByText("Report saved to C:/Downloads/a.json.");
    const anchorHeading = screen.getByRole("heading", { name: /Anchor status/ });
    expect(savedLine.compareDocumentPosition(anchorHeading)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  });

  it("renders duplicate warnings with no React key warning", async () => {
    const duplicate: AuditOutcome = {
      outcome: "status",
      chain: { ...chain("unverified"), warnings: ["same warning", "same warning"] },
      summary: null,
    };
    const spy = vi.spyOn(console, "error").mockImplementation(() => undefined);
    try {
      render(<AuditPage port={fakePort(() => Promise.resolve(duplicate))} />);
      expect(await screen.findAllByText("same warning")).toHaveLength(2);
      expect(spy).not.toHaveBeenCalled();
    } finally {
      spy.mockRestore();
    }
  });

  it("opens the export dialog, focuses the select and closes on Escape/Cancel", async () => {
    const exportRun = vi.fn();
    render(<AuditPage port={fakePort(() => Promise.resolve(status("verified")), exportRun)} />);
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));

    expect(screen.getByRole("dialog")).toHaveTextContent("Export local audit report");
    expect(screen.getByLabelText("Report format")).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Export report" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(exportRun).not.toHaveBeenCalled();
  });

  it("exports the typed format and dates and shows the saved path", async () => {
    const exportRun = vi.fn(() =>
      Promise.resolve<ExportOutcome>({
        outcome: "saved",
        path: "C:/Downloads/report.csv",
        tampered: false,
      }),
    );
    render(<AuditPage port={fakePort(() => Promise.resolve(status("verified")), exportRun)} />);
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));
    fireEvent.change(screen.getByLabelText("Report format"), {
      target: { value: "csv" },
    });
    fireEvent.change(screen.getByLabelText("From"), {
      target: { value: "2026-11-01" },
    });
    fireEvent.change(screen.getByLabelText("To"), {
      target: { value: "2026-11-02" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save to Downloads" }));

    expect(exportRun).toHaveBeenCalledTimes(1);
    expect(exportRun).toHaveBeenCalledWith(
      { format: "csv", since: "2026-11-01", until: "2026-11-02" },
      false,
    );
    expect(await screen.findByRole("status")).toHaveTextContent(
      "Report saved to C:/Downloads/report.csv.",
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("saves to a chosen folder, and keeps the dialog when the picker is closed", async () => {
    const exportRun = vi
      .fn<AuditPort["export"]>()
      .mockResolvedValueOnce({ outcome: "cancelled" })
      .mockResolvedValueOnce({ outcome: "saved", path: "D:/Audit/report.json", tampered: false });
    render(<AuditPage port={fakePort(() => Promise.resolve(status("verified")), exportRun)} />);
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));

    fireEvent.click(screen.getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => {
      expect(screen.getByRole("button", { name: "Choose folder…" })).toBeEnabled();
    });
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Choose folder…" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "Report saved to D:/Audit/report.json.",
    );
    expect(exportRun).toHaveBeenLastCalledWith({ format: "json", since: "", until: "" }, true);
  });

  it("shows the tampered sentence for a tampered export", async () => {
    render(
      <AuditPage
        port={fakePort(
          () => Promise.resolve(status("tampered")),
          () =>
            Promise.resolve({
              outcome: "saved",
              path: "C:/Downloads/tampered.json",
              tampered: true,
            }),
        )}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));
    fireEvent.click(screen.getByRole("button", { name: "Save to Downloads" }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "The log failed verification, so the file name is marked tampered.",
    );
  });

  it("keeps the dialog open and marks both dates for invalid_dates", async () => {
    render(
      <AuditPage
        port={fakePort(
          () => Promise.resolve(status("verified")),
          () => Promise.resolve({ outcome: "invalid_dates" }),
        )}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));
    fireEvent.click(screen.getByRole("button", { name: "Save to Downloads" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Enter dates as YYYY-MM-DD, with the start on or before the end.",
    );
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByLabelText("From")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText("To")).toHaveAttribute("aria-invalid", "true");
  });

  it("shows export errors as alerts and a rejection as the service message", async () => {
    const { rerender } = render(
      <AuditPage
        port={fakePort(
          () => Promise.resolve(status("verified")),
          () => Promise.resolve({ outcome: "save_failed" }),
        )}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Export report" }));
    fireEvent.click(screen.getByRole("button", { name: "Save to Downloads" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Couldn't save the report there. Choose another folder.",
    );

    rerender(
      <AuditPage
        port={fakePort(
          () => Promise.resolve(status("verified")),
          () => Promise.reject(new Error("ipc")),
        )}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Export report" }));
    fireEvent.click(screen.getByRole("button", { name: "Save to Downloads" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Couldn't reach the Setu service. Try again.",
    );
  });

  it("disables Export report when audit is off", async () => {
    render(<AuditPage port={fakePort(() => Promise.resolve({ outcome: "disabled" }))} />);
    expect(await screen.findByText("Unverified")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Export report" })).toBeDisabled();
  });

  it("ignores a late status after unmount", async () => {
    const pending = deferred<AuditOutcome>();
    const { unmount } = render(<AuditPage port={fakePort(() => pending.promise)} />);
    unmount();
    await act(async () => {
      pending.resolve(status("verified"));
      await pending.promise;
    });
    expect(screen.queryByText("Verified")).toBeNull();
  });
});
