// Question 9, the clock that goes back (IDP-8.2, IDP-8.5). It sets the clock of the computer, so
// it runs only on one that can be thrown away, such as a machine of CI, and is not part of `test/`.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { after, before } from "node:test";
import { pause, prove } from "../lib/evidence.mjs";
import { Installation } from "../lib/preparation.mjs";
import { WINDOWS } from "../lib/program.mjs";
import { Provider } from "../lib/provider.mjs";
import { useCode } from "../lib/signin.mjs";

const HOUR = 3600;
const BACK = 600;
// The services that put the clock of a machine of CI right again while the test has it wrong.
const TIME_SERVICES = "vmictimesync, w32time";
const right = Date.now() - performance.now();
let moved = 0;
let provider;
let installation;

function powershell(command) {
  return execFileSync("powershell", ["-NoProfile", "-Command", command], { stdio: ["ignore", "pipe", "ignore"] }).toString();
}

/** Whether something else than this test moved the clock of the computer by more than 5 seconds. */
function checkClock() {
  const other = Math.abs(Date.now() - performance.now() - right - moved * 1000);
  assert.ok(other < 5000, `something else moved the clock by ${Math.round(other / 1000)} s`);
}

/** Move the clock of the computer by `seconds` from where this test left it. */
function move(seconds) {
  moved += seconds;
  const wanted = () => right + performance.now() + moved * 1000;
  if (WINDOWS) {
    powershell(`Set-Date -Date (Get-Date).AddMilliseconds(${Math.round(wanted() - Date.now())})`);
  } else {
    execFileSync("sudo", ["-n", "date", "--utc", "--set", new Date(wanted()).toISOString()], { stdio: "ignore" });
  }
  checkClock();
}

let stopped = [];

/** Stop the services of the time that run on Windows. */
function stopTimeServices() {
  if (WINDOWS) {
    const running = `Get-Service -Name ${TIME_SERVICES} -ErrorAction SilentlyContinue | Where-Object Status -eq Running`;
    stopped = powershell(`${running} | ForEach-Object Name`).split(/\s+/).filter(Boolean);
    powershell(`${running} | Stop-Service -Force`);
  }
}

before(async () => {
  stopTimeServices();
  // The certificates are made an hour before, so that they are good also when the clock goes back.
  move(-HOUR);
  try {
    provider = await Provider.make();
  } finally {
    move(HOUR);
  }
  await provider.start({ preparation: true });
  installation = await Installation.prepare(provider);
  await installation.finish();
});
after(async () => {
  if (moved !== 0) {
    move(-moved);
  }
  stopped.forEach((name) => powershell(`Start-Service -Name ${name}`));
  await (installation ?? provider)?.remove();
});

prove("idp_8_5_a_clock_that_goes_back_lengthens_a_code", { timeout: 120000 }, async (say) => {
  const id = await installation.createPerson("clock", "ornis-reader");
  const [open, ended] = [await installation.loginCode(id, 5), await installation.loginCode(id, 5)];
  await pause(1000);
  move(-BACK);
  await pause(8000);
  const lengthened = await useCode(provider, open, { from: "127.0.0.2" });
  move(BACK);
  const gone = await installation.loginCode(id, 5);
  await pause(7000);
  move(-BACK);
  const revived = await useCode(provider, gone, { from: "127.0.0.3" });
  move(BACK);
  const late = await useCode(provider, ended, { from: "127.0.0.4" });
  checkClock();
  say(`a code of 5 s, the clock put back 10 minutes, used 9 s after it was made: ${lengthened.status}; a code that had ended, after the clock went back: ${revived.status}; one left until the clock was right again: ${late.status}`);
  assert.equal(lengthened.status, 200);
  assert.equal(late.status, 401);
});

prove("idp_4_3_ended_and_the_clock_goes_back_the_program_starts", { timeout: 300000 }, async (say) => {
  await provider.kill();
  move(-BACK);
  let answer;
  try {
    answer = `starts after ${(await provider.start({ seconds: 150 })).toFixed(0)} s, refusing ${provider.refusedStarts} starts before`;
  } catch (thrown) {
    assert.match(thrown.message, /already one instance/);
    answer = `refuses every start for 150 s (${provider.refusedStarts} times)`;
  } finally {
    checkClock();
    move(BACK);
  }
  say(`ended without a stop, and the clock put back 10 minutes, as after a cut with a clock without battery: the program ${answer}`);
  await provider.kill();
  await provider.start();
});
