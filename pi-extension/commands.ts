/** A slash command as returned by `pi.getCommands()` (name without the leading slash). */
export interface CommandInfo {
  name: string;
  source: string;
}

/** Pi's interactive built-ins; `pi.getCommands()` does not return them. */
const BUILTINS = [
  "settings", "model", "tree", "thinking", "scoped-models", "export", "import", "share", "bug",
  "copy", "name", "session", "changelog", "hotkeys", "fork", "clone", "trust", "login",
  "logout", "new", "compact", "resume", "reload", "quit",
];

/** Renders the `[[commands]]` pack that `niceterminal-voice listen --commands` merges. */
export function commandPack(commands: CommandInfo[]): string {
  const aliases = new Map<string, string[]>();
  for (const name of BUILTINS) aliases.set(name, []);
  for (const { name, source } of commands) {
    // Skills are invoked as /skill:<name> but spoken as their bare name ("skill creation").
    const spoken = source === "skill" ? [name.replace(/^skill:/, "").replaceAll("-", " ")] : [];
    aliases.set(name, aliases.get(name) ?? spoken);
  }
  // JSON string escaping is valid TOML basic-string escaping.
  return [...aliases]
    .map(([name, spoken]) => `[[commands]]\ncommand = ${JSON.stringify(`/${name}`)}\naliases = ${JSON.stringify(spoken)}\n`)
    .join("\n");
}
