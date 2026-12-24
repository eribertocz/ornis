// Question 9, the clock that goes back (IDP-8.2, IDP-8.5). It sets the clock of the computer, so
// it runs only on one that can be thrown away, such as a machine of CI, and is not part of `test/`.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { after, before } from "node:test";
import { pause, prove } from "../lib/evidence.mjs";
import { Installation } from "../lib/preparation.mjs";
import { WINDOWS } from "../lib/program.mjs";
import { Provider } from "../lib/provider.mjs";
import { useCode } from "../lib/signin.mjs";

const HOUR = 3600;
const BACK = 600;
const YEAR = 365 * 24 * HOUR;
// The services that put the clock of a machine of CI right again while the test has it wrong.
const TIME_SERVICES = "vmictimesync, w32time";
const right = Date.now() - performance.now();
let moved = 0;
let provider;
let installation;

function powershell(command) {
  return execFileSync("powershell", ["-NoProfile", "-Command", `$ErrorActionPreference = 'Stop'; ${command}`], { stdio: ["ignore", "pipe", "pipe"] }).toString();
}

/**
 * The clock of the computer in milliseconds. On Windows the system is asked, because Node goes on
 * with a time of its own for up to a minute after the clock was changed.
 */
function clock() {
  return WINDOWS ? Number(powershell("[DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()")) : Date.now();
}

/** Whether something else than this test moved the clock of the computer by more than 5 seconds. */
function checkClock() {
  const other = Math.abs(clock() - performance.now() - right - moved * 1000);
  assert.ok(other < 5000, `something else moved the clock by ${Math.round(other / 1000)} s`);
}

/** Move the clock of the computer by `seconds` from where this test left it. */
function move(seconds) {
  moved += seconds;
  const wanted = right + performance.now() + moved * 1000;
  if (WINDOWS) {
    powershell(`Set-Date -Date ([DateTimeOffset]::FromUnixTimeMilliseconds(${Math.round(wanted)}).LocalDateTime) | Out-Null`);
  } else {
    execFileSync("sudo", ["-n", "date", "--utc", "--set", new Date(wanted).toISOString()], { stdio: "ignore" });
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
  assert.equal(revived.status, 200);
  assert.equal(late.status, 401);
});

/** The program refuses every start for `seconds`. */
async function refuses(seconds) {
  await assert.rejects(provider.start({ seconds }), /already one instance/);
  return `${provider.refusedStarts} starts in ${seconds} s`;
}

prove("idp_4_7_ended_and_the_clock_goes_back_the_program_does_not_start", { timeout: 300000 }, async (say) => {
  await provider.kill();
  move(-BACK);
  const refused = await refuses(30);
  checkClock();
  const answers = provider.restoreToNewFolder();
  assert.deepEqual(answers.map((answer) => answer.status), [0, 0]);
  await provider.start();
  assert.equal(provider.refusedStarts, 0);
  say(`ended without a stop, and the clock put back 10 minutes: it refuses ${refused}; its data exported and imported into a new folder, it starts at once`);
  await provider.stop();
  move(BACK);
});

prove("idp_4_7_a_clock_one_year_ahead_when_it_was_cut_and_then_corrected", { timeout: 600000 }, async (say) => {
  const id = await (async () => {
    await provider.start();
    installation.token = undefined;
    return installation.createPerson("year", "ornis-reader");
  })();
  await provider.stop();
  move(YEAR);
  await provider.start();
  await provider.kill();
  move(-YEAR);
  const cut = provider.state;
  say(`cut with the clock one year ahead, which is then corrected: it refuses ${await refuses(20)}`);

  provider.settings = { HA_ENABLED: "true" };
  provider.launch();
  await provider.ended;
  provider.settings = {};
  assert.match(provider.log.slice(-300), /high-availability mode requires a PostgreSQL database/);
  const file = join(provider.folder, "year.zip");
  assert.equal(provider.command("export", "--path", file).status, 0);
  const plain = provider.command("import", "--path", file, "--yes");
  assert.match(plain.said, /must be stopped first/);
  const forced = provider.command("import", "--path", file, "--yes", "--forcefully-acquire-lock");
  assert.equal(forced.status, null);
  say("HA_ENABLED: refused, it needs another database; import over the same data: refused; import --forcefully-acquire-lock: it waits, and was ended after 60 s");

  const answers = provider.restoreToNewFolder();
  assert.deepEqual(answers.map((answer) => answer.status), [0, 0]);
  await provider.start();
  assert.equal(provider.refusedStarts, 0);
  installation.token = undefined;
  assert.equal((await installation.ornis("GET", `/api/admin/users/${id}`)).body.id, id);
  say("export, and import into a new, empty folder: it starts at once, and the person keeps its subject");
  await provider.stop();
  if (!WINDOWS) {
    move(YEAR);
    await provider.start();
    await provider.stop();
    move(-YEAR);
    await provider.start();
    assert.equal(provider.refusedStarts, 0);
    await provider.stop();
    say("stopped with its own signal while the clock is one year ahead, and then corrected: it starts at once, so a stop clears the mark");
  }

  provider.state = cut;
  move(YEAR - BACK);
  const near = await refuses(10);
  move(2 * BACK);
  await provider.start();
  say(`the folder of the cut again: 10 minutes before that instant it refuses ${near}; 10 minutes after it, it starts: only the time of that clock clears the mark`);
  await provider.stop();
  move(-YEAR - BACK);
});
