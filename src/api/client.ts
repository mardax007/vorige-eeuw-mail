// Typed wrappers around the Rust core's commands and events.
// Without Tauri (a plain browser, tests) the in-memory mock backend answers instead.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CommandArgs, CommandName, CommandResult } from "./commands";
import { toVemError } from "./errors";
import type { AgentSettings, CoreEvents, Draft, ImportKind, ImportSource, ImportTarget } from "./types";
import type { Contact, ListPlace, SearchScope, ServerSettings, Settings, ShellTexts, SignIn, Theme } from "./types";

export type Unlisten = () => void;
export type CoreEventName = keyof CoreEvents;

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function hasTauri(): boolean {
  return typeof window !== "undefined" && window.__TAURI_INTERNALS__ !== undefined;
}

async function mock() {
  const mod = await import("./mock");
  return mod.getMockBackend();
}

async function call<K extends CommandName>(
  cmd: K,
  args: CommandArgs<K>,
): Promise<CommandResult<K>> {
  try {
    if (hasTauri()) {
      return await invoke<CommandResult<K>>(cmd, args ?? undefined);
    }
    return await (await mock()).call(cmd, args);
  } catch (e: unknown) {
    throw toVemError(e);
  }
}

/** Listens to one core event. Returns a function that stops listening. */
export async function onEvent<E extends CoreEventName>(
  name: E,
  handler: (payload: CoreEvents[E]) => void,
): Promise<Unlisten> {
  if (hasTauri()) {
    return listen<CoreEvents[E]>(name, (event) => handler(event.payload));
  }
  return (await mock()).events.on(name, handler);
}

/** Files dragged over the window: where they are, in the page's own pixels; null when they left. */
export interface FileDragHandlers {
  onOver: (at: { x: number; y: number } | null) => void;
  /** Let go, as paths. */
  onDrop: (paths: string[], at: { x: number; y: number } | null) => void;
}

interface TauriDrag {
  paths?: string[];
  /** In the screen's pixels, from the corner of the page. */
  position?: { x: number; y: number };
}

function pagePoint({ position }: TauriDrag): { x: number; y: number } | null {
  const scale = window.devicePixelRatio || 1;
  return position ? { x: position.x / scale, y: position.y / scale } : null;
}

/** Files dragged onto the window. The phone has no such thing; nothing ever comes there. */
export async function onFileDrag({ onOver, onDrop }: FileDragHandlers): Promise<Unlisten> {
  if (!hasTauri()) {
    const { events } = await mock();
    const stops = [
      events.on("files:over", ({ at }) => onOver(at)),
      events.on("files:dropped", ({ paths, at }) => onDrop(paths, at ?? null)),
    ];
    return () => stops.forEach((stop) => stop());
  }
  // Tauri's own names for the four moments.
  const stops = await Promise.all([
    listen<TauriDrag>("tauri://drag-enter", (e) => onOver(pagePoint(e.payload))),
    listen<TauriDrag>("tauri://drag-over", (e) => onOver(pagePoint(e.payload))),
    listen("tauri://drag-leave", () => onOver(null)),
    listen<TauriDrag>("tauri://drag-drop", (e) => onDrop(e.payload.paths ?? [], pagePoint(e.payload))),
  ]);
  return () => stops.forEach((stop) => stop());
}

/**
 * The window's own bar (Windows) in the same look as the screens; with "system" it follows
 * Windows again. An extra: where the window cannot do it (the phone, a browser) nothing happens.
 */
export async function setWindowTheme(theme: Theme): Promise<void> {
  if (!hasTauri()) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setTheme(theme === "system" ? null : theme);
  } catch {
    // Only the bar above the screens stays as Windows drew it; the screens themselves follow.
  }
}

/** Every command, one function each. Components call these through this object. */
export const api = {
  appInfo: () => call("app_info", undefined),
  updateOffer: () => call("update_offer", undefined),
  installUpdate: () => call("install_update", undefined),
  setShellTexts: (texts: ShellTexts) => call("set_shell_texts", { texts }),
  listAccounts: () => call("list_accounts", undefined),
  findMailAccounts: () => call("find_mail_accounts", undefined),
  lookupSettings: (email: string) => call("lookup_settings", { email }),
  addAccount: (displayName: string, email: string, password: string, settings: ServerSettings) =>
    call("add_account", { displayName, email, password, settings }),
  oauthAvailable: (signIn: SignIn) => call("oauth_available", { signIn }),
  addAccountOAuth: (displayName: string, email: string, settings: ServerSettings, donePage: string) =>
    call("add_account_oauth", { displayName, email, settings, donePage }),
  updatePassword: (accountId: string, password: string) =>
    call("update_password", { accountId, password }),
  reauthAccount: (accountId: string, donePage: string) =>
    call("reauth_account", { accountId, donePage }),
  cancelSignIn: () => call("cancel_sign_in", undefined),
  removeAccount: (accountId: string) => call("remove_account", { accountId }),
  setSignature: (accountId: string, signature: string) =>
    call("set_signature", { accountId, signature }),
  setAccountAddresses: (accountId: string, addresses: string[]) =>
    call("set_account_addresses", { accountId, addresses }),
  listDomainInboxes: () => call("list_domain_inboxes", undefined),
  listDomainMessages: (accountId: string, domain: string, offset: number, limit: number) =>
    call("list_domain_messages", { accountId, domain, offset, limit }),
  listListsPlaces: () => call("list_lists_places", undefined),
  listMailingLists: (accountId: string) => call("list_mailing_lists", { accountId }),
  getMailingList: (listId: string) => call("get_mailing_list", { listId }),
  listListMessages: (listId: string, offset: number, limit: number) =>
    call("list_list_messages", { listId, offset, limit }),
  setListPlace: (listId: string, place: ListPlace) => call("set_list_place", { listId, place }),
  setListMuted: (listId: string, muted: boolean) => call("set_list_muted", { listId, muted }),
  deleteListMail: (listId: string, alsoNew: boolean) => call("delete_list_mail", { listId, alsoNew }),
  setListDeleteNew: (listId: string, on: boolean) => call("set_list_delete_new", { listId, on }),
  unsubscribeList: (listId: string) => call("unsubscribe_list", { listId }),
  openGoogleAppPasswords: () => call("open_google_app_passwords", undefined),
  openUnsubscribePage: (listId: string) => call("open_unsubscribe_page", { listId }),

  listFolders: (accountId: string | null) => call("list_folders", { accountId }),
  listMessages: (folderId: string, offset: number, limit: number) =>
    call("list_messages", { folderId, offset, limit }),
  getMessage: (messageId: string, showRemoteImages: boolean) =>
    call("get_message", { messageId, showRemoteImages }),

  setRead: (messageIds: string[], read: boolean) => call("set_read", { messageIds, read }),
  setImportant: (messageIds: string[], important: boolean) =>
    call("set_important", { messageIds, important }),
  deleteMessages: (messageIds: string[]) => call("delete_messages", { messageIds }),
  moveMessages: (messageIds: string[], folderId: string) =>
    call("move_messages", { messageIds, folderId }),
  undo: (token: string) => call("undo", { token }),
  emptyTrash: (accountId: string) => call("empty_trash", { accountId }),

  search: (query: string, scope: SearchScope, limit: number) =>
    call("search", { query, scope, limit }),

  listTags: () => call("list_tags", undefined),
  createTag: (name: string, color: string) => call("create_tag", { name, color }),
  deleteTag: (tagId: string) => call("delete_tag", { tagId }),
  setMessageTags: (messageIds: string[], tagId: string, on: boolean) =>
    call("set_message_tags", { messageIds, tagId, on }),
  listTagMessages: (tagId: string) => call("list_tag_messages", { tagId }),

  listContacts: (query: string) => call("list_contacts", { query }),
  saveContact: (contact: Contact) => call("save_contact", { contact }),
  deleteContact: (contactId: string) => call("delete_contact", { contactId }),
  contactMessages: (contactId: string) => call("contact_messages", { contactId }),

  saveDraft: (draft: Draft) => call("save_draft", { draft }),
  deleteDraft: (draftId: string) => call("delete_draft", { draftId }),
  loadDraft: (messageId: string) => call("load_draft", { messageId }),
  sendMessage: (draft: Draft) => call("send_message", { draft }),
  cancelSend: (outboxId: string) => call("cancel_send", { outboxId }),
  listOutbox: () => call("list_outbox", undefined),
  pickAttachments: (photos: boolean) => call("pick_attachments", { photos }),
  attachmentInfo: (paths: string[]) => call("attachment_info", { paths }),
  sendSizeLimit: (accountId: string) => call("send_size_limit", { accountId }),
  droppedTextPhoto: (path: string) => call("dropped_text_photo", { path }),
  pasteTextPhoto: (data: string) => call("paste_text_photo", { data }),
  openAttachment: (messageId: string, attachmentId: string) =>
    call("open_attachment", { messageId, attachmentId }),
  saveAttachment: (messageId: string, attachmentId: string) =>
    call("save_attachment", { messageId, attachmentId }),
  forwardAttachments: (messageId: string) => call("forward_attachments", { messageId }),

  syncNow: (accountId: string | null) => call("sync_now", { accountId }),
  getSettings: () => call("get_settings", undefined),
  saveSettings: (settings: Settings) => call("save_settings", { settings }),

  findImportSources: () => call("find_import_sources", undefined),
  pickImportFile: (kind: ImportKind) => call("pick_import_file", { kind }),
  importContactsFile: (folder: boolean) => call("import_contacts_file", { folder }),
  exportContacts: (fileName: string) => call("export_contacts", { fileName }),
  startImport: (source: ImportSource, target: ImportTarget, password: string | null = null, rescue = false) =>
    call("start_import", { source, target, password, rescue }),
  rescueAvailable: () => call("rescue_available", undefined),
  importFromAccount: (sourceAccountId: string, target: ImportTarget) =>
    call("import_from_account", { sourceAccountId, target }),
  importStatus: () => call("import_status", undefined),
  listOriginals: () => call("list_originals", undefined),
  deleteOriginal: (id: string) => call("delete_original", { id }),
  exportFolder: (folderId: string) => call("export_folder", { folderId }),

  sendWish: (text: string) => call("send_wish", { text }),
  helpReport: () => call("help_report", undefined),
  pairPhone: () => call("pair_phone", undefined),
  phoneAppCode: () => call("phone_app_code", undefined),
  phonePaired: () => call("phone_paired", undefined),
  phoneLastCopy: () => call("phone_last_copy", undefined),
  readPairCode: (text: string) => call("read_pair_code", { text }),
  pairWithCode: (text: string) => call("pair_with_code", { text }),
  unpairPhone: () => call("unpair_phone", undefined),
  quitApp: () => call("quit_app", undefined),
  startBackup: () => call("start_backup", undefined),
  stopBackup: () => call("stop_backup", undefined),
  pickBackup: () => call("pick_backup", undefined),
  startRestore: (path: string) => call("start_restore", { path }),
  agentState: () => call("agent_state", undefined),
  saveAgentSettings: (settings: AgentSettings) => call("save_agent_settings", { settings }),
  agentActions: () => call("agent_actions", undefined),
  agentClientConfig: () => call("agent_client_config", undefined),
};

export type Api = typeof api;
