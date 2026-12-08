import type { ReactNode } from "react";

export type IconName =
  | "grid"
  | "phone"
  | "laptop"
  | "plus"
  | "link"
  | "unlink"
  | "terminal"
  | "settings"
  | "report"
  | "inbox"
  | "shield"
  | "monitor"
  | "down";

const paths: Record<IconName, ReactNode> = {
  grid: (
    <>
      <rect x="3" y="3" width="7" height="7" rx="1" />
      <rect x="14" y="3" width="7" height="7" rx="1" />
      <rect x="3" y="14" width="7" height="7" rx="1" />
      <rect x="14" y="14" width="7" height="7" rx="1" />
    </>
  ),
  phone: (
    <>
      <rect x="7" y="2" width="10" height="20" rx="2" />
      <path d="M10 5h4M11 19h2" />
    </>
  ),
  laptop: <path d="M6 16V5h12v11M3 16h18l-1 3H4z" />,
  plus: <path d="M12 5v14M5 12h14" />,
  link: (
    <path d="M10 13.5a4 4 0 0 0 5.7 0l4-4a4 4 0 0 0-5.7-5.7L12 6m2 4.5a4 4 0 0 0-5.7 0l-4 4a4 4 0 0 0 5.7 5.7L12 18" />
  ),
  unlink: (
    <path d="m9 14-1 1a3 3 0 0 0 4 4l3-3a3 3 0 0 0 0-4m0-2 1-1a3 3 0 0 0-4-4L9 8a3 3 0 0 0 0 4M4 3l16 18" />
  ),
  terminal: <path d="m5 6 5 6-5 6m8 0h6" />,
  settings: (
    <>
      <path d="m10 3-.5 2.5-2 .9-2.3-1.1-2 3.4 1.9 1.8v2.9l-1.9 1.8 2 3.4 2.3-1.1 2 .9.5 2.6h4l.5-2.6 2-.9 2.3 1.1 2-3.4-1.9-1.8v-2.9l1.9-1.8-2-3.4-2.3 1.1-2-.9L14 3z" />
      <circle cx="12" cy="12" r="2.5" />
    </>
  ),
  report: <path d="M6 3h8l4 4v14H6zM14 3v5h4M9 12h6m-6 4h6" />,
  inbox: <path d="M12 3v12m-5-5 5 5 5-5M4 16v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4" />,
  shield: (
    <>
      <path d="M12 22s7-4 7-10V5l-7-3-7 3v7c0 6 7 10 7 10Z" />
      <path d="m9 12 2 2 4-4" />
    </>
  ),
  monitor: (
    <>
      <rect x="3" y="4" width="18" height="13" rx="2" />
      <path d="M12 17v4M8 21h8" />
    </>
  ),
  down: <path d="m6 9 6 6 6-6" />,
};

export function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.65}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {paths[name]}
    </svg>
  );
}
