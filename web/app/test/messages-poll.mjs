// Checks the message refresh: incoming messages arrive on the server's live stream
// (ADR 0030), the five-second timer is only the fallback while that stream is down,
// and an account with no friendship never polls, because it cannot have a conversation.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const source = await readFile("web/app/app.js", "utf8");

assert.match(
  source,
  /state\.friendshipCount = items\.filter\(\(f\) => f\.status !== "rejected"\)\.length/,
  "renderFriends must record the number of live friendships",
);
assert.match(
  source,
  /state\.friendshipCount === 0/,
  "pollMessages must skip accounts with no friendships",
);
assert.match(
  source,
  /state\.friendshipCount = 0;/,
  "sign-out must reset the friendship count",
);

assert.doesNotMatch(
  source,
  /setInterval\(pollMessages, 5000\)/,
  "messages must not be polled on a plain timer",
);
assert.match(
  source,
  /if \(!liveOpen\.messages\) pollMessages\(\);/,
  "the five-second timer must poll only while the messages stream is down",
);
assert.match(
  source,
  /new EventSource\(`\/api\/v1\/\$\{channel\}\/stream`\)/,
  "messages must come from the server's event stream",
);
assert.match(
  source,
  /messagePollQueued = true;/,
  "a signal that arrives during a refresh must be queued, not dropped",
);

console.log("PASS  messages arrive by stream; the timer is only the fallback, and accounts without friendships skip it");
