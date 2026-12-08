import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import tauriConfig from "../../src-tauri/tauri.conf.json";
import { Shell } from "./Shell";
import type { Page } from "./Shell";

function heading(page: Page) {
  const title =
    page === "workspace"
      ? "Workspace"
      : page === "devices"
        ? "Devices"
        : page === "audit"
          ? "This computer's audit log"
          : page === "diagnostics"
            ? "Diagnostics"
            : "Settings";
  return <h1 tabIndex={-1}>{title}</h1>;
}

describe("Shell", () => {
  it("renders the chrome wordmark, navigation landmark, Solo label and footer", () => {
    render(
      <Shell page="workspace" onNavigate={() => undefined}>
        {heading("workspace")}
      </Shell>,
    );

    expect(screen.getByText("setu")).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Workspace navigation" })).toBeInTheDocument();
    expect(screen.getByText("Solo")).toBeInTheDocument();
    expect(screen.getByText("Solo mode")).toBeInTheDocument();
    expect(screen.getByText("Setu-SDK v1.1.0")).toBeInTheDocument();
  });

  it("renders only the items it is given", () => {
    render(
      <Shell page="workspace" onNavigate={() => undefined}>
        {heading("workspace")}
      </Shell>,
    );

    expect(screen.queryByRole("button", { name: "Devices" })).toBeNull();
  });

  it("marks the current item and reports navigation for another one", () => {
    const onNavigate = vi.fn();
    render(
      <Shell page="workspace" onNavigate={onNavigate} items={["workspace", "devices"]}>
        {heading("workspace")}
      </Shell>,
    );

    const workspace = screen.getByRole("button", { name: "Workspace" });
    const devices = screen.getByRole("button", { name: "Devices" });
    expect(workspace).toHaveAttribute("aria-current", "page");
    expect(workspace).toHaveClass("active");
    expect(devices).not.toHaveAttribute("aria-current");

    fireEvent.click(devices);
    expect(onNavigate).toHaveBeenCalledTimes(1);
    expect(onNavigate).toHaveBeenCalledWith("devices");
  });

  it("moves focus to the new page heading on navigation, not on first render", () => {
    const view = render(
      <Shell page="workspace" onNavigate={() => undefined} items={["workspace", "devices"]}>
        {heading("workspace")}
      </Shell>,
    );
    const workspaceHeading = screen.getByRole("heading", { level: 1, name: "Workspace" });
    expect(workspaceHeading).not.toHaveFocus();

    view.rerender(
      <Shell page="devices" onNavigate={() => undefined} items={["workspace", "devices"]}>
        {heading("devices")}
      </Shell>,
    );
    expect(screen.getByRole("heading", { level: 1, name: "Devices" })).toHaveFocus();
  });

  it("renders the Diagnostics item and focuses its heading", () => {
    const onNavigate = vi.fn();
    const view = render(
      <Shell
        page="workspace"
        onNavigate={onNavigate}
        items={["workspace", "devices", "diagnostics"]}
      >
        {heading("workspace")}
      </Shell>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Diagnostics" }));
    expect(onNavigate).toHaveBeenCalledWith("diagnostics");

    view.rerender(
      <Shell
        page="diagnostics"
        onNavigate={onNavigate}
        items={["workspace", "devices", "diagnostics"]}
      >
        {heading("diagnostics")}
      </Shell>,
    );
    expect(screen.getByRole("heading", { level: 1, name: "Diagnostics" })).toHaveFocus();
  });

  it("renders the Settings item and focuses its heading", () => {
    const onNavigate = vi.fn();
    const view = render(
      <Shell
        page="workspace"
        onNavigate={onNavigate}
        items={["workspace", "devices", "diagnostics", "settings"]}
      >
        {heading("workspace")}
      </Shell>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(onNavigate).toHaveBeenCalledWith("settings");

    view.rerender(
      <Shell
        page="settings"
        onNavigate={onNavigate}
        items={["workspace", "devices", "diagnostics", "settings"]}
      >
        {heading("settings")}
      </Shell>,
    );
    expect(screen.getByRole("heading", { level: 1, name: "Settings" })).toHaveFocus();
  });

  it("renders the Audit log item and focuses its heading", () => {
    const onNavigate = vi.fn();
    const view = render(
      <Shell page="workspace" onNavigate={onNavigate} items={["workspace", "devices", "audit"]}>
        {heading("workspace")}
      </Shell>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Audit log" }));
    expect(onNavigate).toHaveBeenCalledWith("audit");

    view.rerender(
      <Shell page="audit" onNavigate={onNavigate} items={["workspace", "devices", "audit"]}>
        {heading("audit")}
      </Shell>,
    );
    expect(
      screen.getByRole("heading", { level: 1, name: "This computer's audit log" }),
    ).toHaveFocus();
  });

  it("renders the workspace picker as a button with the mode text", () => {
    const onOpenSwitch = vi.fn();
    render(
      <Shell
        page="workspace"
        onNavigate={() => undefined}
        mode="corporate"
        org="Northstar QA"
        onOpenSwitch={onOpenSwitch}
      >
        {heading("workspace")}
      </Shell>,
    );
    const picker = screen.getByRole("button", { name: "Switch workspace" });
    expect(picker).toHaveTextContent("Northstar QA");
    expect(picker).toHaveTextContent("Corporate mode");
    fireEvent.click(picker);
    expect(onOpenSwitch).toHaveBeenCalledTimes(1);
  });
});

describe("production CSP", () => {
  it("allows linked stylesheets but never inline styles", () => {
    expect(tauriConfig.app.security.csp).toContain("style-src 'self'");
    expect(tauriConfig.app.security.csp).not.toContain("unsafe-inline");
  });
});
