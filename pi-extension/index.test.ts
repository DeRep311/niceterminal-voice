// End-to-end: loads the extension with a fake Pi and drives the real daemon.
// Needs `cargo build --release` and the models; skipped (with a reason) otherwise.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import extension from "./index.ts";

// The spawned daemons inherit this: no keyboard hook, no typing, no single-instance lock.
process.env.NICETERMINAL_VOICE_DRY_RUN = "1";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const EXE = process.platform === "win32" ? "niceterminal-voice.exe" : "niceterminal-voice";
const ready = existsSync(join(REPO, "target", "release", EXE)) && existsSync(join(REPO, "models"));

function fakePi() {
  const commands = new Map<string, any>();
  const handlers = new Map<string, Function>();
  const statuses: (string | undefined)[] = [];
  const notes: string[] = [];
  const ctx = {
    hasUI: true,
    ui: {
      setStatus: (_key: string, text?: string) => statuses.push(text),
      notify: (message: string) => notes.push(message),
    },
  };
  extension({
    registerCommand: (name: string, spec: any) => commands.set(name, spec),
    on: (event: string, handler: Function) => handlers.set(event, handler),
    getCommands: () => [{ name: "skill:skill-creation", source: "skill" }],
  } as any);
  return {
    voz: (args: string) => commands.get("voz").handler(args, ctx),
    emit: (event: string, reason: string) => handlers.get(event)!({ reason }, ctx),
    statuses,
    notes,
  };
}

async function until(check: () => boolean, what: string) {
  for (let waited = 0; waited < 20_000; waited += 100) {
    if (check()) return;
    await new Promise((r) => setTimeout(r, 100));
  }
  assert.fail(`timed out waiting for ${what}`);
}

/** Running daemons started by these tests (exact image name; renamed copies excluded). */
function daemons(): number {
  if (process.platform !== "win32") {
    return execFileSync("pgrep", ["-cx", EXE], { encoding: "utf8" }).trim() === "0" ? 0 : 1;
  }
  const out = execFileSync("tasklist", ["/FI", `IMAGENAME eq ${EXE}`, "/NH"], { encoding: "utf8" });
  return out.split("\n").filter((l) => l.startsWith(EXE)).length;
}

const listening = (pi: ReturnType<typeof fakePi>) => pi.statuses.at(-1) === "🎙 voz: mantené Ctrl der.";

test("/voz on starts the daemon, status reports it, /voz off stops it", { skip: !ready && "needs cargo build --release and models/" }, async () => {
  const before = daemons();
  const pi = fakePi();
  pi.emit("session_start", "startup");

  await pi.voz("on");
  await until(() => listening(pi), "ready status");
  assert.equal(daemons(), before + 1);

  await pi.voz("status");
  assert.match(pi.notes.at(-1)!, /activa/);

  await pi.voz("off");
  assert.equal(pi.statuses.at(-1), undefined);
  await until(() => daemons() === before, "daemon to exit");
  await pi.voz("status");
  assert.match(pi.notes.at(-1)!, /apagada/);
});

test("the daemon survives /reload and stops on quit", { skip: !ready && "needs cargo build --release and models/" }, async () => {
  const before = daemons();
  const pi = fakePi();
  pi.emit("session_start", "startup");
  await pi.voz("on");
  await until(() => listening(pi), "ready status");

  pi.emit("session_shutdown", "reload");
  await until(() => daemons() === before, "daemon to stop on reload");
  pi.emit("session_start", "reload");
  await until(() => listening(pi) && daemons() === before + 1, "daemon back after reload");

  pi.emit("session_shutdown", "quit");
  await until(() => daemons() === before, "daemon to stop on quit");
  pi.emit("session_start", "reload");
  await new Promise((r) => setTimeout(r, 500));
  assert.equal(daemons(), before, "quit must not leave the daemon armed for the next reload");
});
