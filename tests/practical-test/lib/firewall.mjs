// The rules of Windows Defender Firewall of the test (PRT-2.10). A query from this computer does not
// cross the firewall, so the job reads the rules themselves.

import { output } from "./program.mjs";

/** The three rules of the test, for the candidate's program and for the one `start` runs from. */
export function expectedRules(candidate, candidateProgram, ownProgram) {
  const rule = (name, protocol, ports, program) => ({
    name, enabled: "True", direction: "Inbound", action: "Allow", profile: "Private", protocol, ports, program: program.toLowerCase(),
  });
  return [
    rule("ornis-practical-test", "TCP", "443,80", ownProgram),
    rule("ornis-practical-test-names", "UDP", "5353", ownProgram),
    rule(`ornis-practical-test-${candidate}`, "TCP", "8443", candidateProgram),
  ];
}

/** The problem of the rules `found` when they are not exactly those of `expected`, in any order. */
export function rulesProblem(found, expected) {
  const text = (rules) => rules.map((rule) => JSON.stringify(rule, Object.keys(rule).sort())).sort().join("\n");
  return text(found) === text(expected) ? [] : [`the firewall has the rules\n${text(found) || "(none)"}\nand not\n${text(expected) || "(none)"}`];
}

/** Every rule of the firewall whose name begins as those of the test do. */
export function systemRules() {
  const script = `
    $ErrorActionPreference = 'Stop'
    $rules = @(Get-NetFirewallRule | Where-Object { $_.DisplayName -like 'ornis-practical-test*' } | ForEach-Object {
      $port = $_ | Get-NetFirewallPortFilter
      $application = $_ | Get-NetFirewallApplicationFilter
      [pscustomobject]@{
        name = $_.DisplayName; enabled = "$($_.Enabled)"; direction = "$($_.Direction)"; action = "$($_.Action)"; profile = "$($_.Profile)"
        protocol = "$($port.Protocol)"; ports = (@($port.LocalPort) | Sort-Object) -join ','; program = "$($application.Program)".ToLowerInvariant()
      }
    })
    ConvertTo-Json -Compress -InputObject $rules`;
  const text = output("powershell", ["-NoProfile", "-Command", script]);
  if (!text.trim()) {
    throw new Error("the rules of the firewall could not be read");
  }
  return JSON.parse(text);
}
