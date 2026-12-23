import { useEffect, useRef } from "react";
import type { ReactNode } from "react";

import { Icon } from "./Icon";
import type { IconName } from "./Icon";

export type Page = "workspace" | "devices" | "audit" | "diagnostics" | "settings";

const navItems: Record<Page, { label: string; icon: IconName }> = {
  workspace: { label: "Workspace", icon: "grid" },
  devices: { label: "Devices", icon: "phone" },
  audit: { label: "Audit log", icon: "report" },
  diagnostics: { label: "Diagnostics", icon: "terminal" },
  settings: { label: "Settings", icon: "settings" },
};

export function Shell({
  page,
  onNavigate,
  items = ["workspace"],
  mode = "solo",
  org = null,
  onOpenSwitch,
  children,
}: {
  page: Page;
  onNavigate: (page: Page) => void;
  items?: readonly Page[];
  mode?: "solo" | "corporate";
  org?: string | null;
  onOpenSwitch?: () => void;
  children: ReactNode;
}) {
  const main = useRef<HTMLElement>(null);
  const previous = useRef(page);

  useEffect(() => {
    if (previous.current === page) {
      return;
    }
    previous.current = page;
    main.current?.querySelector("h1")?.focus();
  }, [page]);

  return (
    <>
      <header className="chrome">
        <span className="wordmark">
          <span className="brand-mark" aria-hidden="true">
            <i />
            <i />
            <i />
          </span>
          setu
          <span className="brand-period">.</span>
        </span>
      </header>
      <div className="shell">
        <aside className="rail">
          <button
            type="button"
            className="workspace-picker"
            aria-label="Switch workspace"
            onClick={onOpenSwitch}
          >
            <span className="workspace-glyph">
              <Icon name={mode === "corporate" ? "shield" : "laptop"} size={20} />
            </span>
            <span>
              <strong>{mode === "corporate" ? (org ?? "Corporate") : "Solo"}</strong>
              <small>{mode === "corporate" ? "Corporate mode" : "Solo mode"}</small>
            </span>
            <Icon name="down" size={15} />
          </button>
          <nav aria-label="Workspace navigation" className="rail-nav">
            {items.map((item) => {
              const { label, icon } = navItems[item];
              const current = item === page;
              return (
                <button
                  key={item}
                  type="button"
                  className={current ? "nav-link active" : "nav-link"}
                  aria-current={current ? "page" : undefined}
                  onClick={() => {
                    onNavigate(item);
                  }}
                >
                  <Icon name={icon} />
                  <span>{label}</span>
                </button>
              );
            })}
          </nav>
        </aside>
        <main id="main" className="main-pane" tabIndex={-1} ref={main}>
          <div className="main-inner">{children}</div>
          <footer className="app-status">Setu-SDK v1.1.0</footer>
        </main>
      </div>
    </>
  );
}
