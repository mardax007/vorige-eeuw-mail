import { ALL_INBOXES_ID } from "../../api/commands";
import type { Account, Folder } from "../../api/types";
import { mailAccounts } from "../folders";
import type { MailLocation } from "./AppContext";

/** Where the mail screen starts: "Alle postvakken" with two or more mailboxes, else Postvak IN. */
export function startPlace(accounts: readonly Account[], folders: readonly Folder[]): MailLocation {
  const mail = mailAccounts(accounts);
  if (mail.length >= 2) return { kind: "folder", folderId: ALL_INBOXES_ID };
  const inbox = folders.find((f) => f.role === "inbox" && f.accountId === mail[0]?.id);
  return { kind: "folder", folderId: inbox?.id ?? ALL_INBOXES_ID };
}
