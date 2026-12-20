import { test } from "node:test";
import assert from "node:assert/strict";

import { commandPack } from "./commands.ts";

test("includes Pi built-ins, which pi.getCommands() omits", () => {
  const pack = commandPack([]);
  assert.match(pack, /command = "\/settings"/);
  assert.match(pack, /command = "\/reload"/);
});

/** The aliases rendered for `command` in a pack. */
function aliasesOf(pack: string, command: string): string[] {
  const block = pack.split("[[commands]]").find((b) => b.includes(`command = ${JSON.stringify(command)}\n`));
  assert.ok(block, `missing ${command}`);
  return JSON.parse(block.match(/aliases = (.*)/)![1]);
}

test("extension commands and prompt templates become slash commands", () => {
  const pack = commandPack([
    { name: "gentle:guide", source: "extension" },
    { name: "review", source: "prompt" },
  ]);
  assert.match(pack, /command = "\/gentle:guide"/);
  assert.deepEqual(aliasesOf(pack, "/review"), []);
});

test("unique short forms drop namespaces and prefixes nobody says", () => {
  const pack = commandPack([
    { name: "gentle:review-mode", source: "extension" },
    { name: "skill:gentle-ai-branch-pr", source: "skill" },
  ]);
  assert.deepEqual(aliasesOf(pack, "/gentle:review-mode"), ["review mode"]);
  assert.deepEqual(aliasesOf(pack, "/skill:gentle-ai-branch-pr"), [
    "gentle ai branch pr",
    "ai branch pr",
    "branch pr",
    "skill gentle ai branch pr",
    "skill ai branch pr",
    "skill branch pr",
  ]);
});

test("short forms shared by two commands are left out", () => {
  const pack = commandPack([
    { name: "gentle:design", source: "extension" },
    { name: "skill:gentle-design", source: "skill" },
    { name: "btw:new", source: "extension" },
    { name: "skill:gentle-ai-chained-pr", source: "skill" },
    { name: "skill:gentle-ai-branch-pr", source: "skill" },
  ]);
  assert.ok(!aliasesOf(pack, "/gentle:design").includes("design"));
  assert.ok(!aliasesOf(pack, "/skill:gentle-design").includes("design"));
  assert.ok(!aliasesOf(pack, "/btw:new").includes("new"), "/new is a built-in");
  assert.ok(!aliasesOf(pack, "/skill:gentle-ai-branch-pr").includes("pr"));
  assert.ok(aliasesOf(pack, "/skill:gentle-ai-chained-pr").includes("chained pr"));
});

test("skills also match by their spoken bare name", () => {
  const pack = commandPack([{ name: "skill:skill-creation", source: "skill" }]);
  assert.ok(aliasesOf(pack, "/skill:skill-creation").includes("skill creation"));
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
