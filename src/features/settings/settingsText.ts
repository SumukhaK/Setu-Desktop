import type { ApplyOutcome, Problem, SettingsField } from "./settingsPort";

export function fieldError(field: SettingsField, problem: Problem): string {
  if (field === "label" && problem === "too_long") {
    return "Use 64 characters or fewer.";
  }
  if (field === "label" && problem === "format") {
    return "Remove control characters from the name.";
  }
  if (field === "relay" && problem === "format") {
    return "Enter a wss:// or ws:// relay URL, or a TCP host:port.";
  }
  if (field === "relay" && problem === "has_credentials") {
    return "Remove the user name and password from the relay URL.";
  }
  if (field === "relay_pin" && problem === "format") {
    return "Enter 64 hexadecimal digits, with optional colons.";
  }
  if (field === "relay_pin" && problem === "needs_wss") {
    return "A certificate pin needs a wss:// relay.";
  }
  if (field === "relay_ca" && problem === "unreadable") {
    return "Couldn't read that file. Enter the full path of a certificate file on this computer.";
  }
  if (field === "relay_ca" && problem === "format") {
    return "That file has no PEM certificate. Ask your administrator for the CA in PEM format.";
  }
  if (field === "relay_ca" && problem === "needs_wss") {
    return "A CA certificate needs a wss:// relay.";
  }
  if (field === "proxy" && problem === "format") {
    return "Enter an HTTP proxy URL like http://proxy.example.test:8080.";
  }
  if (field === "proxy" && problem === "has_credentials") {
    return "Enter the proxy without a user name or password.";
  }
  return "Check this value.";
}

export function outcomeText(outcome: ApplyOutcome): string {
  switch (outcome.outcome) {
    case "applied":
      return "Settings applied. The Setu service is restarting.";
    case "relaunching":
      return "Settings saved. Restarting Setu…";
    case "saved_for_next_start":
      return "Settings saved. They apply the next time Setu starts.";
    case "saved_not_owned":
      return "Settings saved. Setu is using a service it can't restart, so restart this computer to apply them.";
    case "save_failed":
      return "Couldn't save settings. Try again.";
    case "invalid":
      return "Check this value.";
  }
}
