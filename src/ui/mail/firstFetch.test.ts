import { describe, expect, it } from "vitest";
import { ALL_INBOXES_ID } from "../../api/commands";
import type { Account, Folder } from "../../api/types";
import { stillFetching } from "./firstFetch";

function account(id: string, kind: Account["kind"] = "imap"): Account {
  return { id, displayName: id, email: `${id}@voorbeeld.nl`, kind, addresses: [] };
}

function folder(id: string, accountId: string, role: Folder["role"], synced: boolean): Folder {
  return { id, accountId, name: id, role, unread: 0, total: 0, path: [id], synced };
}

const names = (list: Account[]) => list.map((a) => a.id);

describe("stillFetching", () => {
  it("lists every mailbox while no folder is known yet", () => {
    const accounts = [account("ria")];
    expect(names(stillFetching({ kind: "folder", folderId: ALL_INBOXES_ID }, [], accounts))).toEqual(["ria"]);
    expect(names(stillFetching({ kind: "folder", folderId: "f-gone" }, [], accounts))).toEqual(["ria"]);
  });

  it("lists a folder's mailbox until the folder was fetched once", () => {
    const accounts = [account("ria")];
    const waiting = [folder("in", "ria", "inbox", false)];
    expect(names(stillFetching({ kind: "folder", folderId: "in" }, waiting, accounts))).toEqual(["ria"]);
    const done = [folder("in", "ria", "inbox", true)];
    expect(stillFetching({ kind: "folder", folderId: "in" }, done, accounts)).toEqual([]);
  });

  it("names only the mailboxes still coming in Alle postvakken", () => {
    const accounts = [account("ria"), account("gmail"), account("oud", "local")];
    const folders = [folder("r", "ria", "inbox", true), folder("g", "gmail", "inbox", false), folder("o", "oud", "inbox", true)];
    expect(names(stillFetching({ kind: "folder", folderId: ALL_INBOXES_ID }, folders, accounts))).toEqual(["gmail"]);
  });

  it("never waits for labels, Postvak UIT or imported mail", () => {
    const accounts = [account("ria"), account("oud", "local")];
    expect(stillFetching({ kind: "tag", tagId: "t" }, [], accounts)).toEqual([]);
    expect(stillFetching({ kind: "outbox" }, [], accounts)).toEqual([]);
    const local = [folder("o", "oud", "inbox", true)];
    expect(stillFetching({ kind: "folder", folderId: "o" }, local, accounts)).toEqual([]);
  });
});
