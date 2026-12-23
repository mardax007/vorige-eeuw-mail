import { api } from "../../api/client";
import { toVemError } from "../../api/errors";
import type { Account, ServerSettings, VemError } from "../../api/types";

/** Which login the provider refused: the one for receiving or the one for sending. */
export type RefusedLogin = "imap" | "smtp";

export function refusedLogin(error: VemError): RefusedLogin | null {
  if (error.code === "VEM-IMAP-LOGIN-01") return "imap";
  return error.code === "VEM-SMTP-LOGIN-01" ? "smtp" : null;
}

export function usernameFor(settings: ServerSettings, login: RefusedLogin): string {
  return login === "smtp" ? (settings.smtpUsername ?? settings.username) : settings.username;
}

/** The settings with another user name for the login that was refused; the other one was fine. */
export function withUsername(settings: ServerSettings, login: RefusedLogin, username: string): ServerSettings {
  if (username === usernameFor(settings, login)) return settings;
  return login === "smtp" ? { ...settings, smtpUsername: username } : { ...settings, username };
}

export interface NewMailbox {
  name: string;
  email: string;
  password: string;
}

/** The mailbox, or why not, with the settings that were tried last. */
export type AddResult = { account: Account } | { error: VemError; settings: ServerSettings };

async function tryAdd(box: NewMailbox, settings: ServerSettings): Promise<AddResult> {
  try {
    return { account: await api.addAccount(box.name, box.email, box.password, settings) };
  } catch (e: unknown) {
    return { error: toVemError(e), settings };
  }
}

/**
 * Adds a mailbox with a password. A user name taken from an old program can be out of date: when it
 * is refused the address itself is tried, once per login, before the user is asked anything.
 */
export async function addMailbox(box: NewMailbox, settings: ServerSettings, mayTryAddress: boolean): Promise<AddResult> {
  let last = await tryAdd(box, settings);
  const tried = new Set<RefusedLogin>();
  while (mayTryAddress && "error" in last) {
    const login = refusedLogin(last.error);
    if (login === null || tried.has(login) || usernameFor(last.settings, login) === box.email) break;
    tried.add(login);
    const next = await tryAdd(box, withUsername(last.settings, login, box.email));
    // The address is refused as well: the first answer and name are the ones to show.
    if ("error" in next && refusedLogin(next.error) === login) break;
    last = next;
  }
  return last;
}
