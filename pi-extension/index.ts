/**
 * Pi / Gentle Shell extension: `/voz on|off|status` runs the niceterminal-voice daemon with the
 * live slash-command list, and shows its state in the footer.
 */
import { spawn, type ChildProcess } from "node:child_process";
import { writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

import { commandPack } from "./commands.ts";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const BIN = join(REPO, "target", "release", process.platform === "win32" ? "niceterminal-voice.exe" : "niceterminal-voice");
const STATUS = "voz";
/** Survives /reload (same process, fresh module) so the daemon comes back on. */
const WAS_ON = "NICETERMINAL_VOICE_ON";

type Ctx = {
  hasUI: boolean;
  ui: { setStatus(key: string, text?: string): void; notify(message: string, level: "info" | "error"): void };
};

export default function (pi: ExtensionAPI) {
  let daemon: ChildProcess | undefined;
  let ctx: Ctx | undefined;

  const status = (text?: string) => ctx?.hasUI && ctx.ui.setStatus(STATUS, text);
  const notify = (message: string, level: "info" | "error" = "info") => ctx?.hasUI && ctx.ui.notify(message, level);

  function start() {
    if (daemon) return notify("voz: ya está activa");
    const pack = join(tmpdir(), `niceterminal-voice-commands-${process.pid}.toml`);
    writeFileSync(pack, commandPack(pi.getCommands()));

    const child = spawn(BIN, ["listen", "--commands", pack], { cwd: REPO, windowsHide: true });
    daemon = child;
    process.env[WAS_ON] = "1";
    status("🎙 voz: cargando…");

    let lastError = "";
    createInterface({ input: child.stderr! }).on("line", (line) => (lastError = line));
    createInterface({ input: child.stdout! }).on("line", (line) => {
      if (line === "ready" || line === "idle") status("🎙 voz: mantené Ctrl der.");
      else if (line === "recording") status("🔴 voz: grabando");
    });
    child.on("error", (e) => notify(`voz: no se pudo iniciar ${BIN} (${e.message}). ¿Corriste cargo build --release?`, "error"));
    child.on("exit", (code) => {
      if (daemon !== child) return; // stopped on purpose
      daemon = undefined;
      status(undefined);
      notify(`voz: el daemon terminó (código ${code}) ${lastError}`, "error");
    });
  }

  function stop(keepOn = false) {
    const child = daemon;
    daemon = undefined;
    child?.kill();
    if (!keepOn) delete process.env[WAS_ON];
    status(undefined);
  }

  pi.registerCommand("voz", {
    description: "Dictado por voz: on | off | status",
    getArgumentCompletions: (prefix: string) =>
      ["on", "off", "status"].filter((s) => s.startsWith(prefix)).map((s) => ({ value: s, label: s })),
    handler: async (args: string, commandCtx: Ctx) => {
      ctx = commandCtx;
      switch (args.trim()) {
        case "on":
          return start();
        case "off":
          stop();
          return notify("voz: apagada");
        default:
          return notify(daemon ? "voz: activa (mantené Ctrl derecho para hablar)" : "voz: apagada (/voz on)");
      }
    },
  });

  pi.on("session_start", (event: { reason: string }, startCtx: Ctx) => {
    ctx = startCtx;
    if (event.reason === "reload" && process.env[WAS_ON]) start();
  });

  pi.on("session_shutdown", (event: { reason: string }) => {
    stop(event.reason === "reload");
    ctx = undefined;
  });
}
