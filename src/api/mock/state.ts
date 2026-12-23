import type {
  Account,
  Contact,
  Draft,
  Folder,
  FoundAccount,
  ImportSource,
  ListPlace,
  UnsubscribeWay,
  ImportProgress,
  MessageDetail,
  OriginalCopy,
  OutboxItem,
  Settings,
  Tag,
} from "../types";
import type { MockEvents } from "./events";

/** Folder as the mock keeps it; unread and total are counted when listed, synced is true unless set. */
export type MockFolder = Omit<Folder, "unread" | "total" | "synced"> & { synced?: boolean };

export interface UndoEntry {
  /** Messages as they were before the change. */
  before: MessageDetail[];
}

export interface MockOutbox {
  item: OutboxItem;
  draft: Draft;
}

/** A newsletter as the mock keeps it; its counts are worked out when listed (decision 39). */
export interface MockList {
  id: string;
  accountId: string;
  name: string;
  sender: string;
  place: ListPlace;
  muted: boolean;
  deleteNew: boolean;
  unsubscribe: UnsubscribeWay | null;
  unsubscribedAt: string | null;
}

export interface MockState {
  accounts: Account[];
  /** What the mock finds on "this computer" (decision 40): addresses, and old mail. */
  foundAccounts: FoundAccount[];
  importSources: ImportSource[];
  lists: MockList[];
  /** Message id to list id. */
  messageLists: Record<string, string>;
  /** The "Nieuwsbrieven" folder per mailbox, once made. */
  listsFolders: Record<string, string>;
  folders: MockFolder[];
  messages: MessageDetail[];
  tags: Tag[];
  contacts: Contact[];
  drafts: Record<string, Draft>;
  outbox: MockOutbox[];
  undo: Record<string, UndoEntry>;
  settings: Settings;
  originals: OriginalCopy[];
  /** Latest progress of the running import, or the last finished one (import_status). */
  lastImport: ImportProgress | null;
  phonePaired: boolean;
}

export interface MockStore {
  get(): MockState;
  set(update: (state: MockState) => MockState): void;
  nextId(prefix: string): string;
  events: MockEvents;
  later(ms: number, run: () => void): ReturnType<typeof setTimeout>;
  cancel(timer: ReturnType<typeof setTimeout>): void;
}

export function mockError(code: string, serverReply?: string, detail?: string) {
  return { code, serverReply: serverReply ?? null, detail: detail ?? null };
}

export function folderOf(state: MockState, folderId: string): MockFolder | undefined {
  return state.folders.find((f) => f.id === folderId);
}

export function roleFolder(
  state: MockState,
  accountId: string,
  role: string,
): MockFolder | undefined {
  return state.folders.find((f) => f.accountId === accountId && f.role === role);
}

export function newestFirst<T extends { date: string }>(list: readonly T[]): T[] {
  return [...list].sort((a, b) => b.date.localeCompare(a.date));
}
