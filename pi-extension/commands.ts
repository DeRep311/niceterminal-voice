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

/** Same normalization as the daemon's matcher: lowercase ASCII letters and digits only. */
const key = (text: string) => text.toLowerCase().normalize("NFD").replace(/[^a-z0-9]/g, "");

/**
 * Ways people say a command: its tail without namespaces or vendor prefixes, keeping at least
 * two words unless only the namespace was dropped ("gentle:guide" -> "guide",
 * "skill:gentle-ai-branch-pr" -> "ai branch pr", "branch pr"). Skills are also said by their
 * full bare name and with a leading "skill".
 */
function spokenForms(name: string, source: string): string[] {
  const words = name.replace(/^skill:/, "").split(/[:\-_]/).filter(Boolean);
  const tails = words
    .map((_, i) => words.slice(i))
    .filter((tail, i) => (source === "skill" ? true : i > 0) && (tail.length >= 2 || i === 1))
    .map((tail) => tail.join(" "))
    .filter((form) => key(form).length >= 3);
  return source === "skill" ? [...tails, ...tails.map((tail) => `skill ${tail}`)] : tails;
}

/** Renders the `[[commands]]` pack that `niceterminal-voice listen --commands` merges. */
export function commandPack(commands: CommandInfo[]): string {
  const sources = new Map<string, string>(BUILTINS.map((name) => [name, "builtin"]));
  for (const { name, source } of commands) if (!sources.has(name)) sources.set(name, source);

  // Which commands each spoken key could mean; a form is only kept when it is unambiguous.
  const owners = new Map<string, Set<string>>();
  const claim = (spoken: string, name: string) =>
    owners.set(key(spoken), (owners.get(key(spoken)) ?? new Set()).add(name));
  const forms = new Map<string, string[]>();
  for (const [name, source] of sources) {
    claim(name, name);
    forms.set(name, spokenForms(name, source));
    forms.get(name)!.forEach((form) => claim(form, name));
  }

  // JSON string escaping is valid TOML basic-string escaping.
  return [...forms]
    .map(([name, spoken]) => {
      const aliases = [...new Set(spoken)].filter((form) => owners.get(key(form))!.size === 1);
      return `[[commands]]\ncommand = ${JSON.stringify(`/${name}`)}\naliases = ${JSON.stringify(aliases)}\n`;
    })
    .join("\n");
}
