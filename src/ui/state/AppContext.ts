import { createContext, useContext } from "react";
import type {
  Account,
  AppInfo,
  Draft,
  Folder,
  OutboxItem,
  Settings,
  Tag,
  VemError,
} from "../../api/types";
import type { Look } from "../theme";

export type MailLocation =
  | { kind: "folder"; folderId: string }
  | { kind: "tag"; tagId: string }
  /** A mailbox's Postvak IN, only the mail to one domain of its other addresses (decision 32). */
  | { kind: "domain"; accountId: string; domain: string }
  /** A mailbox's newsletters and mailing lists (decision 39). */
  | { kind: "lists"; accountId: string }
  /** One newsletter: its mail and its choices. */
  | { kind: "list"; accountId: string; listId: string; name: string }
  | { kind: "outbox" };

export type View =
  | { kind: "mail" }
  | { kind: "compose"; draft: Draft; key: number }
  | { kind: "contacts" }
  | { kind: "settings" }
  /** The settings of one mailbox: the gear next to its name. */
  | { kind: "account"; accountId: string }
  | { kind: "help" }
  | { kind: "import" }
  | { kind: "phone" }
  /**
   * `from` is where Annuleren goes back to; Instellingen when it is not said. `pairText` is the
   * code a phone read on the PC, when its mailbox is not on the phone yet.
   */
  | { kind: "setup"; from?: "import" | "phone"; pairText?: string };

export interface UndoNotice {
  id: number;
  text: string;
  onUndo: () => Promise<void>;
}

export interface AppContextValue {
  ready: boolean;
  appInfo: AppInfo | null;
  settings: Settings;
  /** The look on screen now: the setting, or the device's own when the setting follows it. */
  look: Look;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  accounts: Account[];
  folders: Folder[];
  tags: Tag[];
  outbox: OutboxItem[];
  syncErrors: Readonly<Record<string, VemError>>;
  /** True while the core is fetching mail for any mailbox. */
  isSyncing: boolean;
  /** Goes up whenever mail changed, so lists know to load again. */
  mailVersion: number;
  reload: () => Promise<void>;

  view: View;
  go: (view: View) => void;
  location: MailLocation;
  setLocation: (location: MailLocation) => void;
  /** Goes up each time a place is picked, also when it is the same place again. */
  locationPick: number;
  openMessageId: string | null;
  setOpenMessageId: (id: string | null) => void;

  compose: (draft: Draft) => void;
  newDraft: (patch?: Partial<Draft>) => Draft;
  pendingSend: OutboxItem | null;
  startSend: (item: OutboxItem) => void;
  clearSend: () => void;

  error: VemError | null;
  showError: (e: unknown) => void;
  dismissError: () => void;
  undoNotice: UndoNotice | null;
  showUndo: (text: string, onUndo: () => Promise<void>) => void;
  dismissUndo: () => void;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const value = useContext(AppContext);
  if (value === null) throw new Error("useApp outside AppProvider");
  return value;
}

export const DEFAULT_SETTINGS: Settings = {
  textSize: 18,
  notifications: true,
  startWithWindows: true,
  undoSendSeconds: 10,
  shrinkPhotos: true,
  reportNoticeShown: false,
  trayNoticeShown: false,
  backgroundMail: false,
  theme: "light",
  advanced: false,
};

export const MIN_TEXT_SIZE = 18;
export const MAX_TEXT_SIZE = 32;
