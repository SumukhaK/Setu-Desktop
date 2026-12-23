import { describe, expect, it } from "vitest";

import type { ApplyOutcome, Problem, SettingsField } from "./settingsPort";
import { fieldError, outcomeText } from "./settingsText";

describe("settings field errors", () => {
  it.each<[SettingsField, Problem, string]>([
    ["label", "too_long", "Use 64 characters or fewer."],
    ["label", "format", "Remove control characters from the name."],
    ["relay", "format", "Enter a wss:// or ws:// relay URL, or a TCP host:port."],
    ["relay", "has_credentials", "Remove the user name and password from the relay URL."],
    ["relay_pin", "format", "Enter 64 hexadecimal digits, with optional colons."],
    ["relay_pin", "needs_wss", "A certificate pin needs a wss:// relay."],
    ["proxy", "format", "Enter an HTTP proxy URL like http://proxy.example.test:8080."],
    ["proxy", "has_credentials", "Enter the proxy without a user name or password."],
    ["label", "format", "Remove control characters from the name."],
  ])("maps %s/%s", (field, problem, copy) => {
    expect(fieldError(field, problem)).toBe(copy);
  });

  it("falls back for a pair without copy", () => {
    expect(fieldError("proxy", "too_long")).toBe("Check this value.");
  });
});

describe("settings outcome text", () => {
  const cases: Array<[ApplyOutcome, string]> = [
    [{ outcome: "applied" }, "Settings applied. The Setu service is restarting."],
    [{ outcome: "relaunching" }, "Settings saved. Restarting Setu…"],
    [{ outcome: "saved_for_next_start" }, "Settings saved. They apply the next time Setu starts."],
    [
      { outcome: "saved_not_owned" },
      "Settings saved. Setu is using a service it didn't start, so quit Setu and open it again to apply them.",
    ],
    [{ outcome: "save_failed" }, "Couldn't save settings. Try again."],
  ];

  it.each(cases)("maps %j", (outcome, copy) => {
    expect(outcomeText(outcome)).toBe(copy);
  });
});
