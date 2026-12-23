// Every command the screens call, with its arguments and result.
// Command names are the Rust names (snake_case); argument keys are camelCase.

import type {
  Account,
  AppInfo,
  AttachmentFile,
  AgentAction,
  AgentSettings,
  AgentState,
  BackupInfo,
  UpdateOffer,
  Contact,
  ContactsImported,
  DomainInbox,
  Draft,
  TextPhoto,
  Folder,
  FoundAccount,
  ImportKind,
  ImportProgress,
  ImportSource,
  ImportTarget,
  LastCopy,
  ListPlace,
  ListsPlace,
  MailingList,
  MessageDetail,
  MessageSummary,
  OriginalCopy,
  PairOffer,
  OutboxItem,
  PairInfo,
  SearchHit,
  SearchScope,
  ServerSettings,
  Settings,
  ShellTexts,
  SignIn,
  Tag,
  UndoToken,
  Unsubscribed,
} from "./types";

/** The folder id of the unified "Alle postvakken" view (C7). */
export const ALL_INBOXES_ID = "all-inboxes";

type NoArgs = undefined;

export interface CommandMap {
  app_info: { args: NoArgs; result: AppInfo };
  /** Android: a newer version found on GitHub, or null. */
  update_offer: { args: NoArgs; result: UpdateOffer | null };
  /** Android: download and check the new version, then open Android's install screen. */
  install_update: { args: NoArgs; result: void };
  set_shell_texts: { args: { texts: ShellTexts }; result: void };
  list_accounts: { args: NoArgs; result: Account[] };
  /** Addresses other mail programs on this computer use, without the ones already added. */
  find_mail_accounts: { args: NoArgs; result: FoundAccount[] };
  lookup_settings: { args: { email: string }; result: ServerSettings };
  add_account: {
    args: { displayName: string; email: string; password: string; settings: ServerSettings };
    result: Account;
  };
  oauth_available: { args: { signIn: SignIn }; result: boolean };
  add_account_oauth: {
    args: { displayName: string; email: string; settings: ServerSettings; donePage: string };
    result: Account;
  };
  /** Tries the new password on the mailbox first; saves nothing when it does not work. */
  update_password: { args: { accountId: string; password: string }; result: void };
  /** Opens the browser for Google or Microsoft again. */
  reauth_account: { args: { accountId: string; donePage: string }; result: void };
  /** Stops a waiting browser sign-in; that call then fails with VEM-AUTH-LOGIN-01, detail "stopped". */
  cancel_sign_in: { args: NoArgs; result: void };
  remove_account: { args: { accountId: string }; result: void };
  set_signature: { args: { accountId: string; signature: string }; result: void };
  /** The other addresses of a mailbox (decision 32); returns them as stored. */
  set_account_addresses: { args: { accountId: string; addresses: string[] }; result: string[] };
  list_domain_inboxes: { args: NoArgs; result: DomainInbox[] };
  list_domain_messages: {
    args: { accountId: string; domain: string; offset: number; limit: number };
    result: MessageSummary[];
  };
  /** Decision 39: "Nieuwsbrieven" per mailbox that has any. */
  list_lists_places: { args: NoArgs; result: ListsPlace[] };
  list_mailing_lists: { args: { accountId: string }; result: MailingList[] };
  get_mailing_list: { args: { listId: string }; result: MailingList };
  list_list_messages: { args: { listId: string; offset: number; limit: number }; result: MessageSummary[] };
  /** "server" moves the list's mail into "Nieuwsbrieven" on the server; back moves it back. */
  set_list_place: { args: { listId: string; place: ListPlace }; result: void };
  set_list_muted: { args: { listId: string; muted: boolean }; result: void };
  /** Every message of the list to Verwijderde items; alsoNew: its new mail from now on too. */
  delete_list_mail: { args: { listId: string; alsoNew: boolean }; result: UndoToken };
  set_list_delete_new: { args: { listId: string; on: boolean }; result: void };
  unsubscribe_list: { args: { listId: string }; result: Unsubscribed };
  /** Opens the list's own unsubscribe page in the browser (the address comes from its headers). */
  /** Google's own page to make an app password, in the browser. */
  open_google_app_passwords: { args: NoArgs; result: void };
  open_unsubscribe_page: { args: { listId: string }; result: void };

  list_folders: { args: { accountId: string | null }; result: Folder[] };
  list_messages: {
    args: { folderId: string; offset: number; limit: number };
    result: MessageSummary[];
  };
  get_message: { args: { messageId: string; showRemoteImages: boolean }; result: MessageDetail };

  set_read: { args: { messageIds: string[]; read: boolean }; result: void };
  set_important: { args: { messageIds: string[]; important: boolean }; result: void };
  delete_messages: { args: { messageIds: string[] }; result: UndoToken };
  move_messages: { args: { messageIds: string[]; folderId: string }; result: UndoToken };
  undo: { args: { token: string }; result: void };
  empty_trash: { args: { accountId: string }; result: void };

  search: { args: { query: string; scope: SearchScope; limit: number }; result: SearchHit[] };

  list_tags: { args: NoArgs; result: Tag[] };
  create_tag: { args: { name: string; color: string }; result: Tag };
  delete_tag: { args: { tagId: string }; result: void };
  set_message_tags: { args: { messageIds: string[]; tagId: string; on: boolean }; result: void };
  list_tag_messages: { args: { tagId: string }; result: MessageSummary[] };

  list_contacts: { args: { query: string }; result: Contact[] };
  save_contact: { args: { contact: Contact }; result: Contact };
  delete_contact: { args: { contactId: string }; result: void };
  contact_messages: { args: { contactId: string }; result: MessageSummary[] };

  save_draft: { args: { draft: Draft }; result: string };
  delete_draft: { args: { draftId: string }; result: void };
  load_draft: { args: { messageId: string }; result: Draft };
  send_message: { args: { draft: Draft }; result: OutboxItem };
  cancel_send: { args: { outboxId: string }; result: Draft };
  list_outbox: { args: NoArgs; result: OutboxItem[] };
  /** `photos` opens the photo library instead of the files (iPhone). */
  pick_attachments: { args: { photos: boolean }; result: string[] };
  /** Size, what "Foto's kleiner maken" saves, and whether each file is still there. Only reads. */
  attachment_info: { args: { paths: string[] }; result: AttachmentFile[] };
  /** The largest message the mailbox's provider takes, in bytes; null when it names none. */
  send_size_limit: { args: { accountId: string }; result: number | null };
  pick_text_photo: { args: { filterName: string }; result: TextPhoto | null };
  /** A picture pasted into the text, as base64: made smaller like a picked photo. */
  paste_text_photo: { args: { data: string }; result: TextPhoto };
  open_attachment: { args: { messageId: string; attachmentId: string }; result: void };
  /** False when the user closed the save dialog without choosing a place. */
  save_attachment: { args: { messageId: string; attachmentId: string }; result: boolean };
  /** "Doorsturen": the attachments of a message as files the Write screen can send along. */
  forward_attachments: { args: { messageId: string }; result: string[] };

  sync_now: { args: { accountId: string | null }; result: void };
  get_settings: { args: NoArgs; result: Settings };
  save_settings: { args: { settings: Settings }; result: void };

  find_import_sources: { args: NoArgs; result: ImportSource[] };
  pick_import_file: { args: { kind: ImportKind }; result: ImportSource | null };
  /** Reads vCard files (a folder of them, or one file) into the address book; null when cancelled. */
  import_contacts_file: { args: { folder: boolean }; result: ContactsImported | null };
  export_contacts: { args: { fileName: string }; result: string | null };
  start_import: {
    args: { source: ImportSource; target: ImportTarget; password: string | null; rescue: boolean };
    result: string;
  };
  /** Whether the rescue tool for damaged Outlook files was installed with the app. */
  rescue_available: { args: NoArgs; result: boolean };
  /** Copies the mail of an added mailbox into the target; the source mailbox is only read. */
  import_from_account: { args: { sourceAccountId: string; target: ImportTarget }; result: string };
  /** The running import's latest progress, or the last finished one. */
  import_status: { args: NoArgs; result: ImportProgress | null };
  list_originals: { args: NoArgs; result: OriginalCopy[] };
  delete_original: { args: { id: string }; result: void };
  export_folder: { args: { folderId: string }; result: string | null };

  send_wish: { args: { text: string }; result: void };
  help_report: { args: NoArgs; result: string };
  pair_phone: { args: NoArgs; result: PairInfo };
  /** The code with the download address of the Android app; null in a build without releases. */
  phone_app_code: { args: NoArgs; result: PairInfo | null };
  phone_paired: { args: NoArgs; result: boolean };
  /** When the paired phone last had all mail kept on this PC; null before the first copy. */
  phone_last_copy: { args: NoArgs; result: LastCopy | null };
  /** Which mailboxes the PC's code names; keeps nothing. */
  read_pair_code: { args: { text: string }; result: PairOffer };
  pair_with_code: { args: { text: string }; result: void };
  unpair_phone: { args: NoArgs; result: void };
  quit_app: { args: NoArgs; result: void };
  /** Asks for a folder and starts the backup there; false when none was chosen. */
  start_backup: { args: NoArgs; result: boolean };
  stop_backup: { args: NoArgs; result: void };
  /** Asks for a backup folder and checks it; null when none was chosen. */
  pick_backup: { args: NoArgs; result: BackupInfo | null };
  /** Copies the checked backup in; the app then restarts with it. */
  start_restore: { args: { path: string }; result: void };
  /** Decision 38: the agent's addresses and every own address the app knows. */
  agent_state: { args: NoArgs; result: AgentState };
  save_agent_settings: { args: { settings: AgentSettings }; result: AgentSettings };
  agent_actions: { args: NoArgs; result: AgentAction[] };
  /** The mcpServers block for Claude, with the helper's path and the data folder. */
  agent_client_config: { args: NoArgs; result: string };
}

export type CommandName = keyof CommandMap;
export type CommandArgs<K extends CommandName> = CommandMap[K]["args"];
export type CommandResult<K extends CommandName> = CommandMap[K]["result"];

/** A full implementation of every command (the mock backend implements this). */
export type CommandHandlers = {
  [K in CommandName]: (
    args: CommandArgs<K>,
  ) => CommandResult<K> | Promise<CommandResult<K>>;
};
