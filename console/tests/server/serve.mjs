// Shows the console by hand: `npm run serve`, or `npm run serve -- services-down` for one of the
// states of `story.mjs`. A backup that is begun goes on by itself.
import { STORIES, taskAt, finishedBackup, tell } from "./story.mjs";

const name = process.argv[2] ?? "console-a";
if (!Object.hasOwn(STORIES, name)) throw new Error(`the states are ${Object.keys(STORIES).join(", ")}`);
const { server, address } = await tell(name);

server.answer("startBackup", () => {
  let done = 0;
  server.answer("getTask", taskAt("backup", 0));
  const timer = setInterval(() => {
    done += 1;
    server.tell(done < 5 ? taskAt("backup", done, { seconds_left: 25 * (5 - done) }) : finishedBackup());
    if (done === 5) clearInterval(timer);
  }, 2000);
  return taskAt("backup", 0);
});
console.log(address);
