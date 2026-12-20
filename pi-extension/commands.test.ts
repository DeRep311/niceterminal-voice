import { test } from "node:test";
import assert from "node:assert/strict";

import { commandPack } from "./commands.ts";

test("includes Pi built-ins, which pi.getCommands() omits", () => {
  const pack = commandPack([]);
  assert.match(pack, /command = "\/settings"/);
  assert.match(pack, /command = "\/reload"/);
});

test("extension commands and prompt templates become slash commands", () => {
  const pack = commandPack([
    { name: "gentle:guide", source: "extension" },
    { name: "review", source: "prompt" },
  ]);
  assert.match(pack, /command = "\/gentle:guide"\naliases = \[\]/);
  assert.match(pack, /command = "\/review"\naliases = \[\]/);
});

test("skills also match by their spoken bare name", () => {
  const pack = commandPack([{ name: "skill:skill-creation", source: "skill" }]);
  assert.match(pack, /command = "\/skill:skill-creation"\naliases = \["skill creation"\]/);
});

test("each command appears once, even if repeated or a built-in", () => {
  const pack = commandPack([
    { name: "reload", source: "extension" },
    { name: "voz", source: "extension" },
    { name: "voz", source: "extension" },
  ]);
  assert.equal(pack.match(/command = "\/reload"/g)?.length, 1);
  assert.equal(pack.match(/command = "\/voz"/g)?.length, 1);
});

test("names are TOML-escaped", () => {
  const pack = commandPack([{ name: 'odd"name\\x', source: "prompt" }]);
  assert.match(pack, /command = "\/odd\\"name\\\\x"/);
});
