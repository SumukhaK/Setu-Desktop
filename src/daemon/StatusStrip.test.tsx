import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { StatusStrip } from "./StatusStrip";

describe("StatusStrip", () => {
  it("shows Checking… first, then the daemon label", () => {
    const { rerender } = render(<StatusStrip status={null} />);
    expect(screen.getByRole("status")).toHaveTextContent("Checking…");

    rerender(<StatusStrip status={{ state: "starting" }} />);
    expect(screen.getByRole("status")).toHaveTextContent("Starting the Setu service…");
  });

  it("renders no input element", () => {
    const { container } = render(<StatusStrip status={{ state: "not_configured" }} />);
    expect(screen.getByRole("status")).toHaveTextContent("No relay configured");
    expect(container.querySelector("input")).toBeNull();
  });
});
