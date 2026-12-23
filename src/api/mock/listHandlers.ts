import type { CommandHandlers } from "../commands";
import type { MailingList, MessageDetail } from "../types";
import { summaryOf } from "./mailHandlers";
import { mockError, newestFirst, roleFolder, type MockList, type MockState, type MockStore } from "./state";

type ListCommands =
  | "list_lists_places"
  | "list_mailing_lists"
  | "get_mailing_list"
  | "list_list_messages"
  | "set_list_place"
  | "set_list_muted"
  | "delete_list_mail"
  | "set_list_delete_new"
  | "unsubscribe_list"
  | "open_unsubscribe_page";

/** Folders whose mail does not count for a list: Verwijderde items, Ongewenste e-mail, own mail. */
const NOT_COUNTED = new Set(["trash", "junk", "sent", "drafts", "outbox"]);

export function listOf(s: MockState, messageId: string): MockList | undefined {
  const id = s.messageLists[messageId];
  return id === undefined ? undefined : s.lists.find((l) => l.id === id);
}

/** Decision 39: list mail set apart or muted does not show in Postvak IN. */
export function isSetApart(s: MockState, messageId: string): boolean {
  const l = listOf(s, messageId);
  return l !== undefined && (l.place !== "inbox" || l.muted);
}

export function isMuted(s: MockState, messageId: string): boolean {
  return listOf(s, messageId)?.muted ?? false;
}

function listMessages(s: MockState, listId: string): MessageDetail[] {
  return s.messages.filter((m) => {
    if (s.messageLists[m.id] !== listId) return false;
    const role = s.folders.find((f) => f.id === m.folderId)?.role;
    return !(role && NOT_COUNTED.has(role));
  });
}

export function mailingList(s: MockState, l: MockList): MailingList {
  const mail = listMessages(s, l.id);
  const newest = newestFirst(mail)[0]?.date ?? new Date(0).toISOString();
  return {
    ...l,
    count: mail.length,
    unread: l.muted ? 0 : mail.filter((m) => m.unread).length,
    newest,
    isLocal: s.accounts.find((a) => a.id === l.accountId)?.kind === "local",
  };
}

function find(s: MockState, listId: string): MockList {
  const l = s.lists.find((x) => x.id === listId);
  if (!l) throw mockError("VEM-STORE-READ-01", undefined, "list");
  return l;
}

export function createListHandlers(store: MockStore): Pick<CommandHandlers, ListCommands> {
  const patch = (listId: string, change: Partial<MockList>) => {
    const l = find(store.get(), listId);
    store.set((s) => ({ ...s, lists: s.lists.map((x) => (x.id === listId ? { ...x, ...change } : x)) }));
    store.events.emit("mail:changed", { accountId: l.accountId });
  };
  /** Moves the list's messages from one folder to another, as the core's delayed move does. */
  const moveMail = (listId: string, from: string | undefined, to: string) => {
    store.set((s) => ({
      ...s,
      messages: s.messages.map((m) => (s.messageLists[m.id] === listId && (from === undefined || m.folderId === from) ? { ...m, folderId: to } : m)),
    }));
  };
  return {
    list_lists_places: () => {
      const s = store.get();
      return s.accounts.flatMap((a) => {
        const lists = s.lists.filter((l) => l.accountId === a.id).map((l) => mailingList(s, l)).filter((l) => l.count > 0);
        if (lists.length === 0) return [];
        const unread = lists.filter((l) => l.place !== "inbox").reduce((n, l) => n + l.unread, 0);
        return [{ accountId: a.id, lists: lists.length, unread, folderId: s.listsFolders[a.id] ?? null }];
      });
    },
    list_mailing_lists: ({ accountId }) => {
      const s = store.get();
      return s.lists
        .filter((l) => l.accountId === accountId)
        .map((l) => mailingList(s, l))
        .filter((l) => l.count > 0 || l.place !== "inbox" || l.muted || l.deleteNew)
        .sort((a, b) => b.newest.localeCompare(a.newest));
    },
    get_mailing_list: ({ listId }) => mailingList(store.get(), find(store.get(), listId)),
    list_list_messages: ({ listId, offset, limit }) =>
      newestFirst(listMessages(store.get(), listId)).slice(offset, offset + limit).map(summaryOf),
    set_list_place: ({ listId, place }) => {
      const s = store.get();
      const l = find(s, listId);
      const inbox = roleFolder(s, l.accountId, "inbox");
      if (place === "server") {
        let folderId = s.listsFolders[l.accountId];
        if (!folderId) {
          folderId = `f-lists-${l.accountId}`;
          const made = folderId;
          store.set((x) => ({
            ...x,
            folders: [...x.folders, { id: made, accountId: l.accountId, name: "Nieuwsbrieven", role: null, path: ["Nieuwsbrieven"] }],
            listsFolders: { ...x.listsFolders, [l.accountId]: made },
          }));
        }
        moveMail(listId, inbox?.id, folderId);
      } else if (l.place === "server" && inbox) {
        moveMail(listId, s.listsFolders[l.accountId], inbox.id);
      }
      patch(listId, { place });
    },
    set_list_muted: ({ listId, muted }) => patch(listId, { muted }),
    delete_list_mail: ({ listId, alsoNew }) => {
      const s = store.get();
      const l = find(s, listId);
      const ids = new Set(listMessages(s, listId).map((m) => m.id));
      const before = s.messages.filter((m) => ids.has(m.id));
      const trash = roleFolder(s, l.accountId, "trash");
      const token = store.nextId("undo");
      store.set((x) => ({
        ...x,
        undo: { ...x.undo, [token]: { before } },
        messages: x.messages.flatMap((m) => (!ids.has(m.id) ? [m] : trash ? [{ ...m, folderId: trash.id }] : [])),
      }));
      if (alsoNew) patch(listId, { deleteNew: true });
      else store.events.emit("mail:changed", { accountId: l.accountId });
      return { token, count: before.length };
    },
    set_list_delete_new: ({ listId, on }) => patch(listId, { deleteNew: on }),
    unsubscribe_list: ({ listId }) => {
      const l = find(store.get(), listId);
      if (l.unsubscribe === "web") return { kind: "openWeb", url: "https://debrug-voorbeeld.nl/afmelden" };
      if (l.unsubscribe === null) throw mockError("VEM-APP-CMD-01", undefined, "no way to unsubscribe");
      patch(listId, { unsubscribedAt: new Date().toISOString() });
      if (l.unsubscribe === "mail") {
        const id = store.nextId("out");
        store.set((s) => ({
          ...s,
          outbox: [
            ...s.outbox,
            {
              item: { id, subject: "unsubscribe", sendAt: new Date(Date.now() + 10_000).toISOString(), state: "waiting", error: null },
              draft: { accountId: l.accountId, to: [{ email: `uit@${l.sender.split("@")[1]}` }], cc: [], bcc: [], subject: "unsubscribe", bodyText: "unsubscribe", attachments: [], references: [], shrinkPhotos: false },
            },
          ],
        }));
        store.events.emit("outbox:changed", store.get().outbox.map((o) => o.item));
        return { kind: "mailQueued", outboxId: id };
      }
      return { kind: "done" };
    },
    open_unsubscribe_page: ({ listId }) => {
      find(store.get(), listId);
    },
  };
}
