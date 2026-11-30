import type { CommandHandlers } from "../commands";
import type { AgentAction, AgentSettings, FoundAddress, KnownAddress } from "../types";
import type { MockStore } from "./state";
import { mockError } from "./state";

type AgentCommands = "agent_state" | "save_agent_settings" | "agent_actions" | "agent_client_config";

/** A made-up path, as the real app gives it next to its own program. */
export const SAMPLE_CLIENT_CONFIG = JSON.stringify(
  {
    mcpServers: {
      "vorige-eeuw-mail": {
        command: "C:\\Users\\voorbeeld\\AppData\\Local\\Vorige Eeuw Mail\\vem-mcp.exe",
        args: ["--data", "C:\\Users\\voorbeeld\\AppData\\Local\\tech.mardax.vem"],
      },
    },
  },
  null,
  2,
);

/** Two made-up calls, so the list on screen has something in it. */
const SAMPLE_ACTIONS: AgentAction[] = [
  { at: "2026-11-29T10:05:00Z", tool: "send_draft", error: "VEM-AGENT-DENY-01" },
  { at: "2026-11-29T10:04:00Z", tool: "read_message", messageId: "m1", subject: "Voorbeeld" },
];

/** Agent access (decision 38): the same rules as the core, on the mock's own mailboxes. */
export function createAgentHandlers(store: MockStore): Pick<CommandHandlers, AgentCommands> {
  let settings: AgentSettings = { enabled: false, addresses: [] };

  const known = (): KnownAddress[] =>
    store
      .get()
      .accounts.filter((a) => a.kind === "imap")
      .flatMap((a) => [a.email.toLowerCase(), ...a.addresses].map((email) => ({ email, accountId: a.id, mailbox: a.displayName })));

  /** A made-up own domain the mail of the first mailbox shows, until it is added. */
  const found = (): FoundAddress[] => {
    const first = store.get().accounts.find((a) => a.kind === "imap");
    if (!first) return [];
    const emails = known().map((k) => k.email);
    return ["ria@jansen-familie.nl", "info@jansen-familie.nl"]
      .filter((e) => !emails.includes(e))
      .map((email, i) => ({ email, accountId: first.id, mailbox: first.displayName, messages: 40 - i * 25 }));
  };

  return {
    agent_state: () => ({ settings, known: known(), found: found() }),
    save_agent_settings: ({ settings: next }) => {
      const emails = known().map((k) => k.email);
      const addresses: AgentSettings["addresses"] = [];
      for (const a of next.addresses) {
        const email = a.email.trim().toLowerCase();
        if (!emails.includes(email)) throw mockError("VEM-AGENT-SET-01", undefined, email);
        if (addresses.some((x) => x.email === email)) continue;
        addresses.push({ email, drafts: a.drafts || a.send, send: a.send });
      }
      settings = { enabled: next.enabled, addresses };
      return settings;
    },
    agent_actions: () => (settings.enabled ? SAMPLE_ACTIONS : []),
    agent_client_config: () => SAMPLE_CLIENT_CONFIG,
  };
}
