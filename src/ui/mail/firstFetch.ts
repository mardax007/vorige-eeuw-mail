import { ALL_INBOXES_ID } from "../../api/commands";
import type { Account, Folder } from "../../api/types";
import { mailAccounts } from "../folders";
import type { MailLocation } from "../state/AppContext";

/** True while the mailbox's Postvak IN has not come from the server once (or is not even known yet). */
function inboxNotFetched(account: Account, folders: readonly Folder[]): boolean {
  const inbox = folders.find((f) => f.accountId === account.id && f.role === "inbox");
  return inbox === undefined || !inbox.synced;
}

/**
 * The mailboxes whose mail for this place has not come in from the server even once. While one
 * is listed, an empty list means "still being fetched", never "there is no mail".
 */
export function stillFetching(
  location: MailLocation,
  folders: readonly Folder[],
  accounts: readonly Account[],
): Account[] {
  const mail = mailAccounts(accounts);
  if (location.kind === "domain") {
    return mail.filter((a) => a.id === location.accountId && inboxNotFetched(a, folders));
  }
  if (location.kind !== "folder") return [];
  if (location.folderId === ALL_INBOXES_ID) return mail.filter((a) => inboxNotFetched(a, folders));
  const folder = folders.find((f) => f.id === location.folderId);
  if (folder === undefined) {
    // The folder list itself has not come yet (a first fetch, just after adding the mailbox).
    return folders.length === 0 ? mail : [];
  }
  if (folder.synced) return [];
  return mail.filter((a) => a.id === folder.accountId);
}
