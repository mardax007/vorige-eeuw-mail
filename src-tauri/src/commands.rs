//! The commands the screens call (src/api/commands.ts). Names are snake_case, arguments
//! camelCase. Errors are `VemError`s, so the screen shows the plain sentence and the exact reply.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
#[cfg(desktop)]
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use vem_core::engine::Engine;
use vem_core::error::{Code, VemError};
use vem_core::model::*;
use vem_core::store::folders::parse_folder_key;
use vem_core::store::lists::parse_list_key;
use vem_core::store::messages::parse_message_key;
use vem_core::{actions, contacts_sync, import, lists, lookup, parse};

use crate::AppState;
use crate::shell::{self, ShellTexts};

type R<T> = std::result::Result<T, VemError>;

/// The id the screens use for "Alle postvakken" (src/api/commands.ts).
const ALL_INBOXES_ID: &str = "all-inboxes";
/// Where the sign-in page of Google or Microsoft opens. An iPhone stops an app that is not in
/// front, and with it the port that waits for the sign-in; so the page shows inside the app there.
const SIGN_IN_BROWSER: Option<&str> = if cfg!(target_os = "ios") { Some("inAppBrowser") } else { None };
/// Never opened straight from a mail: these run programs.
const BLOCKED_EXTENSIONS: &[&str] = &[
    "exe", "com", "bat", "cmd", "scr", "pif", "msi", "msp", "js", "jse", "vbs", "vbe", "wsf", "wsh", "ps1", "hta",
    "cpl", "lnk", "reg", "jar", "msc", "appx", "msix", "iso", "img", "vhd", "vhdx",
];

fn notify_touched(app: &AppHandle, state: &AppState, touched: &actions::Touched) {
    for a in touched {
        let _ = app.emit("mail:changed", serde_json::json!({ "accountId": a, "folderId": null }));
        state.engine.wake(Some(a));
    }
    crate::shell::update_badge(app);
}

fn app_error(detail: impl Into<String>) -> VemError {
    VemError::new(Code::AppCmd01).with_detail(detail.into())
}

// ---- app and accounts --------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    updated_to: Option<String>,
    whats_new: Option<Vec<String>>,
    is_phone: bool,
    is_iphone: bool,
}

#[tauri::command]
fn app_info(state: State<'_, AppState>) -> R<AppInfo> {
    let u = crate::updates::recent_update(&state.engine.store);
    Ok(AppInfo {
        version: vem_core::version().to_string(),
        updated_to: u.as_ref().map(|u| u.version.clone()),
        whats_new: u.map(|u| u.notes),
        is_phone: cfg!(mobile),
        is_iphone: cfg!(target_os = "ios"),
    })
}

#[tauri::command]
fn set_shell_texts(app: AppHandle, texts: ShellTexts) -> R<()> {
    shell::apply_texts(&app, texts).map_err(|e| app_error(e.to_string()))
}

#[tauri::command]
fn list_accounts(state: State<'_, AppState>) -> R<Vec<Account>> {
    state.engine.store.accounts()
}

/// The e-mail addresses other mail programs on this PC use and this app does not have yet
/// (decision 40). Reading the registry and files takes a moment, so it runs beside the screens.
#[tauri::command]
async fn find_mail_accounts(state: State<'_, AppState>) -> R<Vec<vem_core::pcscan::FoundAccount>> {
    let known: Vec<String> = state.engine.store.accounts()?.iter().flat_map(|a| a.sender_addresses()).collect();
    tauri::async_runtime::spawn_blocking(move || vem_core::pcscan::accounts(&known))
        .await
        .map_err(|e| app_error(e.to_string()))
}

#[tauri::command]
async fn lookup_settings(email: String) -> R<ServerSettings> {
    let mut s = lookup::lookup(&email).await?;
    s.needs_confirmation = lookup::needs_confirmation(&email, &s);
    Ok(s)
}

#[tauri::command]
async fn add_account(
    app: AppHandle,
    state: State<'_, AppState>,
    display_name: String,
    email: String,
    password: String,
    settings: ServerSettings,
) -> R<Account> {
    let secret = vem_core::secrets::Secret::Password { password };
    let account = state.engine.add_account(&display_name, &email, secret, settings).await?;
    crate::shell::ask_notification_permission(&app);
    Ok(account)
}

/// "Inloggen met Google / Microsoft": the browser opens, the user signs in there.
#[tauri::command]
async fn add_account_oauth(app: AppHandle, state: State<'_, AppState>, display_name: String, email: String, settings: ServerSettings, done_page: String) -> R<Account> {
    let secret = oauth_secret(&app, &state, settings.sign_in, &email, &done_page).await?;
    let account = state.engine.add_account(&display_name, &email, secret, settings).await?;
    crate::shell::ask_notification_permission(&app);
    Ok(account)
}

/// Opens the browser for Google or Microsoft and waits for the sign-in, at most five minutes,
/// or until "Stoppen" (`cancel_sign_in`).
async fn oauth_secret(app: &AppHandle, state: &AppState, sign_in: SignIn, email: &str, done_page: &str) -> R<vem_core::secrets::Secret> {
    let pending = vem_core::oauth::begin(sign_in, email).await?;
    let stop = Arc::new(tokio::sync::Notify::new());
    *state.sign_in_cancel.lock().unwrap_or_else(|e| e.into_inner()) = Some(stop.clone());
    app.opener().open_url(&pending.url, SIGN_IN_BROWSER).map_err(|e| app_error(e.to_string()))?;
    let result = tokio::select! {
        r = pending.finish(std::time::Duration::from_secs(300), done_page) => r,
        _ = stop.notified() => Err(VemError::new(Code::AuthLogin01).with_detail("stopped")),
    };
    *state.sign_in_cancel.lock().unwrap_or_else(|e| e.into_inner()) = None;
    result
}

/// "Stoppen" while the browser sign-in is open.
#[tauri::command]
fn cancel_sign_in(state: State<'_, AppState>) {
    if let Some(stop) = state.sign_in_cancel.lock().unwrap_or_else(|e| e.into_inner()).take() {
        stop.notify_one();
    }
}

/// A new password for an existing mailbox (after it was changed at the provider).
#[tauri::command]
async fn update_password(state: State<'_, AppState>, account_id: String, password: String) -> R<()> {
    state.engine.update_secret(&account_id, vem_core::secrets::Secret::Password { password }).await
}

/// "Opnieuw inloggen" for a Google or Microsoft mailbox.
#[tauri::command]
async fn reauth_account(app: AppHandle, state: State<'_, AppState>, account_id: String, done_page: String) -> R<()> {
    let account = state.engine.store.account(&account_id)?;
    let sign_in = account.settings.as_ref().map(|s| s.sign_in).ok_or_else(|| VemError::new(Code::StoreSecret01).with_detail("settings"))?;
    let secret = oauth_secret(&app, &state, sign_in, &account.email, &done_page).await?;
    state.engine.update_secret(&account_id, secret).await
}

#[tauri::command]
fn oauth_available(sign_in: SignIn) -> bool {
    vem_core::oauth::available(sign_in)
}

#[tauri::command]
fn remove_account(state: State<'_, AppState>, account_id: String) -> R<()> {
    state.engine.remove_account(&account_id)
}

#[tauri::command]
fn set_signature(state: State<'_, AppState>, account_id: String, signature: String) -> R<()> {
    let s = signature.trim_end();
    state.engine.store.set_signature(&account_id, (!s.is_empty()).then_some(s))
}

/// The other addresses of a mailbox (decision 32); returns them as stored.
#[tauri::command]
fn set_account_addresses(state: State<'_, AppState>, account_id: String, addresses: Vec<String>) -> R<Vec<String>> {
    state.engine.store.set_account_addresses(&account_id, &addresses)
}

// ---- folders and messages ----------------------------------------------------------

/// A Postvak IN per domain of the mailboxes' other addresses (decision 32).
#[tauri::command]
fn list_domain_inboxes(state: State<'_, AppState>) -> R<Vec<DomainInbox>> {
    state.engine.store.domain_inboxes()
}

#[tauri::command]
fn list_domain_messages(state: State<'_, AppState>, account_id: String, domain: String, offset: u32, limit: u32) -> R<Vec<MessageSummary>> {
    state.engine.store.messages_for_domain(&account_id, &domain, offset, limit.clamp(1, 500))
}

// ---- newsletters and mailing lists (decision 39) ---------------------------------------

/// "Nieuwsbrieven" per mailbox that has any, for the folder pane.
#[tauri::command]
fn list_lists_places(state: State<'_, AppState>) -> R<Vec<ListsPlace>> {
    state.engine.store.lists_places()
}

#[tauri::command]
fn list_mailing_lists(state: State<'_, AppState>, account_id: String) -> R<Vec<MailingList>> {
    state.engine.store.mailing_lists(&account_id)
}

#[tauri::command]
fn get_mailing_list(state: State<'_, AppState>, list_id: String) -> R<MailingList> {
    state.engine.store.mailing_list(parse_list_key(&list_id)?)
}

#[tauri::command]
fn list_list_messages(state: State<'_, AppState>, list_id: String, offset: u32, limit: u32) -> R<Vec<MessageSummary>> {
    state.engine.store.messages_in_list(parse_list_key(&list_id)?, offset, limit.clamp(1, 500))
}

#[tauri::command]
fn set_list_place(app: AppHandle, state: State<'_, AppState>, list_id: String, place: ListPlace) -> R<()> {
    let t = lists::set_place(&state.engine.store, &list_id, place)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn set_list_muted(app: AppHandle, state: State<'_, AppState>, list_id: String, muted: bool) -> R<()> {
    let t = lists::set_muted(&state.engine.store, &list_id, muted)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn delete_list_mail(app: AppHandle, state: State<'_, AppState>, list_id: String, also_new: bool) -> R<UndoToken> {
    let (tok, t) = lists::delete_all(&state.engine.store, &list_id, also_new)?;
    notify_touched(&app, &state, &t);
    Ok(tok)
}

#[tauri::command]
fn set_list_delete_new(app: AppHandle, state: State<'_, AppState>, list_id: String, on: bool) -> R<()> {
    let t = lists::set_delete_new(&state.engine.store, &list_id, on)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
async fn unsubscribe_list(state: State<'_, AppState>, list_id: String) -> R<Unsubscribed> {
    state.engine.unsubscribe(&list_id).await
}

/// Google's page for app passwords, in the browser. A fixed address, never one from the screen.
#[tauri::command]
fn open_google_app_passwords(app: AppHandle) -> R<()> {
    app.opener().open_url("https://myaccount.google.com/apppasswords", None::<&str>).map_err(|e| app_error(e.to_string()))
}

/// The list's own unsubscribe page in the browser, after the screen said so. The address comes
/// from the list's headers, never from the screen.
#[tauri::command]
fn open_unsubscribe_page(app: AppHandle, state: State<'_, AppState>, list_id: String) -> R<()> {
    let row = state.engine.store.list_row(parse_list_key(&list_id)?)?;
    let url = row.unsub_web.filter(|u| {
        let u = u.to_ascii_lowercase();
        u.starts_with("https://") || u.starts_with("http://")
    });
    let url = url.ok_or_else(|| app_error("no unsubscribe page"))?;
    app.opener().open_url(&url, None::<&str>).map_err(|e| app_error(e.to_string()))
}

#[tauri::command]
fn list_folders(state: State<'_, AppState>, account_id: Option<String>) -> R<Vec<Folder>> {
    state.engine.store.folders(account_id.as_deref())
}

#[tauri::command]
fn list_messages(state: State<'_, AppState>, folder_id: String, offset: u32, limit: u32) -> R<Vec<MessageSummary>> {
    let limit = limit.clamp(1, 500);
    if folder_id == ALL_INBOXES_ID {
        return state.engine.store.messages_in_all_inboxes(offset, limit);
    }
    state.engine.store.messages_in_folder(parse_folder_key(&folder_id)?, offset, limit)
}

#[tauri::command]
async fn get_message(state: State<'_, AppState>, message_id: String, show_remote_images: bool) -> R<MessageDetail> {
    let id = parse_message_key(&message_id)?;
    if let Err(e) = state.engine.ensure_body(id).await {
        let reported = state.engine.report(None, &e).await;
        return Err(e.with_reported(reported));
    }
    actions::message_detail(&state.engine.store, &message_id, show_remote_images)
}

#[tauri::command]
fn set_read(app: AppHandle, state: State<'_, AppState>, message_ids: Vec<String>, read: bool) -> R<()> {
    let t = actions::set_read(&state.engine.store, &message_ids, read)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn set_important(app: AppHandle, state: State<'_, AppState>, message_ids: Vec<String>, important: bool) -> R<()> {
    let t = actions::set_important(&state.engine.store, &message_ids, important)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn delete_messages(app: AppHandle, state: State<'_, AppState>, message_ids: Vec<String>) -> R<UndoToken> {
    let (tok, t) = actions::delete_messages(&state.engine.store, &message_ids)?;
    notify_touched(&app, &state, &t);
    Ok(tok)
}

#[tauri::command]
fn move_messages(app: AppHandle, state: State<'_, AppState>, message_ids: Vec<String>, folder_id: String) -> R<UndoToken> {
    let (tok, t) = actions::move_messages(&state.engine.store, &message_ids, &folder_id)?;
    notify_touched(&app, &state, &t);
    Ok(tok)
}

#[tauri::command]
fn undo(app: AppHandle, state: State<'_, AppState>, token: String) -> R<()> {
    let t = actions::undo(&state.engine.store, &token)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn empty_trash(app: AppHandle, state: State<'_, AppState>, account_id: String) -> R<()> {
    actions::empty_trash(&state.engine.store, &account_id)?;
    notify_touched(&app, &state, &[account_id].into_iter().collect());
    Ok(())
}

#[tauri::command]
fn search(state: State<'_, AppState>, query: String, scope: SearchScope, limit: u32) -> R<Vec<SearchHit>> {
    let scope = match scope {
        SearchScope::Folder { folder_id } if folder_id == ALL_INBOXES_ID => SearchScope::All,
        other => other,
    };
    state.engine.store.search(&query, &scope, limit.clamp(1, 500))
}

// ---- tags and contacts -------------------------------------------------------------

#[tauri::command]
fn list_tags(state: State<'_, AppState>) -> R<Vec<Tag>> {
    state.engine.store.tags()
}

#[tauri::command]
fn create_tag(state: State<'_, AppState>, name: String, color: String) -> R<Tag> {
    state.engine.store.create_tag(&name, &color)
}

#[tauri::command]
fn delete_tag(app: AppHandle, state: State<'_, AppState>, tag_id: String) -> R<()> {
    let t = actions::delete_tag(&state.engine.store, &tag_id)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn set_message_tags(app: AppHandle, state: State<'_, AppState>, message_ids: Vec<String>, tag_id: String, on: bool) -> R<()> {
    let t = actions::set_message_tag(&state.engine.store, &message_ids, &tag_id, on)?;
    notify_touched(&app, &state, &t);
    Ok(())
}

#[tauri::command]
fn list_tag_messages(state: State<'_, AppState>, tag_id: String) -> R<Vec<MessageSummary>> {
    state.engine.store.messages_with_tag(&tag_id, 500)
}

#[tauri::command]
fn list_contacts(state: State<'_, AppState>, query: String) -> R<Vec<Contact>> {
    state.engine.store.contacts(&query)
}

#[tauri::command]
fn save_contact(state: State<'_, AppState>, contact: Contact) -> R<Contact> {
    let c = state.engine.store.save_contact(&contact)?;
    state.engine.wake(contacts_sync::paired_account(&state.engine.store)?.as_deref());
    Ok(c)
}

#[tauri::command]
fn delete_contact(state: State<'_, AppState>, contact_id: String) -> R<()> {
    state.engine.store.delete_contact(&contact_id)?;
    state.engine.wake(contacts_sync::paired_account(&state.engine.store)?.as_deref());
    Ok(())
}

#[tauri::command]
fn contact_messages(state: State<'_, AppState>, contact_id: String) -> R<Vec<MessageSummary>> {
    actions::contact_messages(&state.engine.store, &contact_id)
}

// ---- writing and sending -----------------------------------------------------------

/// The heading of the local folder group, so a phone says telefoon. Drafts go there when a
/// mailbox has no Concepten on the server.
#[cfg(desktop)]
pub(crate) const LOCAL_LABEL: &str = "Op deze computer";
#[cfg(mobile)]
pub(crate) const LOCAL_LABEL: &str = "Op deze telefoon";

fn drafts_folder(state: &AppState, account_id: &str) -> R<i64> {
    vem_core::agent::drafts_folder(&state.engine.store, account_id, LOCAL_LABEL)
}

#[tauri::command]
fn save_draft(app: AppHandle, state: State<'_, AppState>, draft: Draft) -> R<String> {
    let draft = vem_core::compose::clean_draft(draft);
    state.last_draft_save.store(now(), Ordering::Relaxed);
    let account = state.engine.store.account(&draft.account_id)?;
    let folder = drafts_folder(&state, &account.id)?;
    // A half-typed address must not stop the save: build with the valid ones, keep all in the draft.
    let keep = |l: &[Addr]| l.iter().filter(|a| vem_core::compose::valid_email(&a.email)).cloned().collect::<Vec<_>>();
    let buildable = Draft { to: keep(&draft.to), cc: keep(&draft.cc), bcc: keep(&draft.bcc), attachments: vec![], ..draft.clone() };
    let from = Addr::new(Some(account.display_name.as_str()), &account.email);
    let built = vem_core::compose::build(&buildable, &from, now())?;
    let id = state.engine.store.save_draft(&draft, folder, &built.raw)?;
    let _ = app.emit("mail:changed", serde_json::json!({ "accountId": account.id, "folderId": folder.to_string() }));
    Ok(id.to_string())
}

#[tauri::command]
fn delete_draft(state: State<'_, AppState>, draft_id: String) -> R<()> {
    let id = parse_message_key(&draft_id)?;
    if state.engine.store.message(id)?.is_draft {
        state.engine.store.delete_message(id)?;
    }
    Ok(())
}

#[tauri::command]
fn load_draft(state: State<'_, AppState>, message_id: String) -> R<Draft> {
    let m = state.engine.store.message(parse_message_key(&message_id)?)?;
    m.draft
        .map(vem_core::compose::clean_draft)
        .ok_or_else(|| VemError::new(Code::StoreRead01).with_detail("draft"))
}

#[tauri::command]
fn send_message(state: State<'_, AppState>, draft: Draft) -> R<OutboxItem> {
    state.engine.send(draft)
}

#[tauri::command]
fn cancel_send(state: State<'_, AppState>, outbox_id: String) -> R<Draft> {
    state.engine.cancel_send(&outbox_id).map(vem_core::compose::clean_draft)
}

#[tauri::command]
fn list_outbox(state: State<'_, AppState>) -> R<Vec<OutboxItem>> {
    state.engine.store.outbox()
}

/// "Bijlage toevoegen": the files the user picks, as paths the message can be built from. On a
/// phone the pick screen hands back `content://` addresses that only this moment may be read, so
/// each file is copied into the app's own temporary folder and that copy is attached. `photos`
/// opens the photo library, which an iPhone's file screen does not show.
#[tauri::command]
async fn pick_attachments(app: AppHandle, photos: bool) -> R<Vec<String>> {
    let dialog_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let dialog = dialog_app.dialog().file();
        let dialog = if photos { dialog.set_picker_mode(tauri_plugin_dialog::PickerMode::Image) } else { dialog };
        dialog.blocking_pick_files()
    })
        .await
        .map_err(|e| app_error(e.to_string()))?
        .unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let mut paths = Vec::with_capacity(picked.len());
        for (index, file) in picked.into_iter().enumerate() {
            let path = match file.clone().into_path() {
                #[cfg(target_os = "ios")]
                Ok(path) => crate::iphone::own_copy(&path)?,
                #[cfg(not(target_os = "ios"))]
                Ok(path) => path,
                Err(_) => copy_of_picked(&app, file, index)?,
            };
            paths.push(path.to_string_lossy().into_owned());
        }
        Ok(paths)
    })
    .await
    .map_err(|e| app_error(e.to_string()))?
}

/// A picked file that has no path (Android): copied to the temporary folder under a name made
/// from its address or, when that holds none, from its first bytes.
fn copy_of_picked(app: &AppHandle, file: tauri_plugin_dialog::FilePath, index: usize) -> R<PathBuf> {
    let dir = std::env::temp_dir().join("vorige-eeuw-mail").join(uuid::Uuid::new_v4().simple().to_string());
    std::fs::create_dir_all(&dir)?;
    let unnamed = dir.join("bijlage");
    copy_picked(app, file.clone(), &unnamed).map_err(|e| VemError::new(Code::StoreRead01).with_detail(e.detail.unwrap_or_default()))?;
    let mut head = [0u8; 16];
    let read = std::fs::File::open(&unnamed).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    let address = file.to_string();
    let last = address.rsplit('/').next().unwrap_or_default();
    let last = shell::percent_decode(last);
    let named = dir.join(vem_core::compose::picked_name(&last, &head[..read], index));
    std::fs::rename(&unnamed, &named)?;
    Ok(named)
}

/// What the Write screen shows next to each attachment: its size, what "Foto's kleiner maken"
/// would make of it, and whether the file is still there. Only reads the files.
#[tauri::command]
async fn attachment_info(paths: Vec<String>) -> R<Vec<vem_core::compose::AttachmentFile>> {
    tauri::async_runtime::spawn_blocking(move || {
        paths.iter().map(|p| vem_core::compose::attachment_file(std::path::Path::new(p))).collect()
    })
    .await
    .map_err(|e| app_error(e.to_string()))
}

/// The largest message the mailbox's provider takes, in bytes; None when it names no limit or
/// cannot be asked now. The Write screen warns before a message that would be refused.
#[tauri::command]
async fn send_size_limit(state: State<'_, AppState>, account_id: String) -> R<Option<u64>> {
    let engine = state.engine.clone();
    Ok(engine.send_limit(&account_id).await)
}

/// A photo the user picked to place in the text (decision 33).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TextPhoto {
    /// The photo, made smaller, as a `data:` URL; None when the file is not a photo the app can
    /// read (an iPhone's HEIC, say), so the screen can suggest adding it as an attachment.
    data_url: Option<String>,
}

/// "Foto in de tekst": pick one photo. None when the user closed the dialog. `filter_name` is the
/// dialog's word for photos, from the screen's catalogue.
#[tauri::command]
async fn pick_text_photo(app: AppHandle, filter_name: String) -> R<Option<TextPhoto>> {
    use std::io::Read;
    use tauri_plugin_fs::FsExt;
    let dialog_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        dialog_app.dialog().file().add_filter(filter_name, &["jpg", "jpeg", "png", "gif", "heic"]).blocking_pick_file()
    })
    .await
    .map_err(|e| app_error(e.to_string()))?;
    let Some(picked) = picked else { return Ok(None) };
    // An iPhone's own photo format becomes a JPEG on the way.
    #[cfg(target_os = "ios")]
    let picked = match picked.clone().into_path() {
        Ok(path) => tauri_plugin_dialog::FilePath::Path(crate::iphone::own_copy(&path)?),
        Err(_) => picked,
    };
    // A Windows path, or on Android a content:// address; the fs plugin reads both.
    let unreadable = |e: std::io::Error| VemError::new(Code::StoreRead01).with_detail(e.kind().to_string());
    let mut options = tauri_plugin_fs::OpenOptions::new();
    options.read(true);
    let mut bytes = Vec::new();
    let limit = vem_core::compose::TEXT_PHOTO_MAX_BYTES;
    app.fs().open(picked, options).map_err(unreadable)?.take(limit + 1).read_to_end(&mut bytes).map_err(unreadable)?;
    if bytes.len() as u64 > limit {
        return Ok(Some(TextPhoto { data_url: None }));
    }
    let data_url = tauri::async_runtime::spawn_blocking(move || vem_core::compose::photo_for_text(&bytes))
        .await
        .map_err(|e| app_error(e.to_string()))?;
    Ok(Some(TextPhoto { data_url }))
}

/// A picture pasted into the text (a screenshot, a copied photo), handed over as base64: made
/// smaller like a picked photo. `data_url` is None when it is no photo the app can read.
#[tauri::command]
async fn paste_text_photo(data: String) -> R<TextPhoto> {
    let data_url = tauri::async_runtime::spawn_blocking(move || vem_core::compose::pasted_photo_for_text(&data))
        .await
        .map_err(|e| app_error(e.to_string()))?;
    Ok(TextPhoto { data_url })
}

fn attachment(state: &AppState, message_id: &str, attachment_id: &str) -> R<(String, Vec<u8>)> {
    let id = parse_message_key(message_id)?;
    let raw = state.engine.store.read_eml(id)?.ok_or_else(|| VemError::new(Code::StoreRead01).with_detail("body"))?;
    let index: usize = attachment_id.parse().map_err(|_| VemError::new(Code::StoreRead01).with_detail("attachment"))?;
    let name = parse::parse(&raw)
        .attachments
        .into_iter()
        .find(|a| a.index == index)
        .map(|a| parse::safe_file_name(&a.name))
        .ok_or_else(|| VemError::new(Code::StoreRead01).with_detail("attachment"))?;
    let bytes = parse::attachment_bytes(&raw, index).ok_or_else(|| VemError::new(Code::StoreRead01).with_detail("attachment"))?;
    Ok((name, bytes))
}

#[tauri::command]
fn open_attachment(app: AppHandle, state: State<'_, AppState>, message_id: String, attachment_id: String) -> R<()> {
    let (name, bytes) = attachment(&state, &message_id, &attachment_id)?;
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if BLOCKED_EXTENSIONS.contains(&ext.as_str()) {
        return Err(app_error(format!("blocked .{ext}")));
    }
    let dir = std::env::temp_dir().join("vorige-eeuw-mail").join(uuid::Uuid::new_v4().simple().to_string());
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(&name);
    std::fs::write(&path, bytes)?;
    // An iPhone has no "open this file with its own app": it shows the file inside the app.
    #[cfg(target_os = "ios")]
    {
        let _ = app;
        crate::iphone::show_file(&path).map_err(app_error)
    }
    #[cfg(not(target_os = "ios"))]
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| app_error(e.to_string()))
}

/// "Doorsturen": the message's attachments as files, for the Write screen to send along.
#[tauri::command]
async fn forward_attachments(state: State<'_, AppState>, message_id: String) -> R<Vec<String>> {
    let engine = state.engine.clone();
    engine.ensure_body(parse_message_key(&message_id)?).await?;
    let dir = std::env::temp_dir().join("vorige-eeuw-mail").join(uuid::Uuid::new_v4().simple().to_string());
    let paths = vem_core::actions::forward_attachments(&engine.store, &message_id, &dir)?;
    Ok(paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect())
}

/// True when the file was written; false when the user closed the save dialog.
#[tauri::command]
async fn save_attachment(app: AppHandle, state: State<'_, AppState>, message_id: String, attachment_id: String) -> R<bool> {
    use std::io::Write;
    use tauri_plugin_fs::FsExt;
    let (name, bytes) = attachment(&state, &message_id, &attachment_id)?;
    let dialog_app = app.clone();
    let target =
        tauri::async_runtime::spawn_blocking(move || dialog_app.dialog().file().set_file_name(name).blocking_save_file())
            .await
            .map_err(|e| app_error(e.to_string()))?;
    let Some(target) = target else { return Ok(false) };
    // A Windows path, or on Android the content:// address the system's save screen hands back.
    let mut options = tauri_plugin_fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let mut file = app.fs().open(target, options)?;
    file.write_all(&bytes)?;
    file.flush()?;
    Ok(true)
}

// ---- sync and settings -------------------------------------------------------------

#[tauri::command]
fn sync_now(state: State<'_, AppState>, account_id: Option<String>) -> R<()> {
    state.engine.wake(account_id.as_deref());
    Ok(())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> R<Settings> {
    state.engine.store.settings()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> R<()> {
    let before = state.engine.store.settings()?;
    let s = state.engine.store.save_settings(&settings)?;
    set_autostart(&app, s.start_with_windows);
    #[cfg(target_os = "android")]
    if s.background_mail != before.background_mail {
        let dir = tauri::Manager::path(&app).app_local_data_dir().map_err(|e| app_error(e.to_string()))?;
        crate::android_mail::set_background(&dir, s.background_mail);
    }
    #[cfg(not(target_os = "android"))]
    let _ = before;
    Ok(())
}

/// Starting with Windows follows the setting. A phone has no such thing.
#[cfg(desktop)]
fn set_autostart(app: &AppHandle, wanted: bool) {
    let auto = app.autolaunch();
    let on = auto.is_enabled().unwrap_or(false);
    if wanted != on {
        let r = if wanted { auto.enable() } else { auto.disable() };
        if let Err(e) = r {
            vem_core::log::event("autostart.failed", &[("detail", &e.to_string())]);
        }
    }
}

#[cfg(mobile)]
fn set_autostart(_app: &AppHandle, _wanted: bool) {}

/// A folder chosen in the system dialog. Android's file picker chooses files only; importing
/// old mail folders is a PC task, so the phone offers none.
#[cfg(desktop)]
fn pick_folder(d: tauri_plugin_dialog::FileDialogBuilder<tauri::Wry>) -> Option<tauri_plugin_dialog::FilePath> {
    d.blocking_pick_folder()
}

#[cfg(mobile)]
fn pick_folder(_d: tauri_plugin_dialog::FileDialogBuilder<tauri::Wry>) -> Option<tauri_plugin_dialog::FilePath> {
    None
}

// ---- import and export -------------------------------------------------------------

/// Walks through folders that can hold years of mail, so it runs beside the screens.
#[tauri::command]
async fn find_import_sources() -> R<Vec<ImportSource>> {
    tauri::async_runtime::spawn_blocking(import::find_sources).await.map_err(|e| app_error(e.to_string()))
}

#[tauri::command]
async fn pick_import_file(app: AppHandle, kind: ImportKind) -> R<Option<ImportSource>> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let d = app.dialog().file();
        match kind {
            ImportKind::Eml | ImportKind::Wlm => pick_folder(d),
            ImportKind::Pst => d.add_filter("Outlook", &["pst"]).blocking_pick_file(),
            ImportKind::Dbx => d.add_filter("Outlook Express", &["dbx"]).blocking_pick_file(),
            ImportKind::Mbox => d.blocking_pick_file(),
        }
    })
    .await
    .map_err(|e| app_error(e.to_string()))?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let mut source = import::source_for(&path)?;
    if path.is_dir() {
        source.kind = kind;
    }
    Ok(Some(source))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactsImported {
    /// Cards with an e-mail address in the chosen files.
    pub found: u64,
    /// Of those, the ones that were not in the address book yet.
    pub added: u64,
}

/// Contacts from vCard files: a folder of them (Windows Live Mail's export) or one file.
/// None when the user closed the dialog.
#[tauri::command]
async fn import_contacts_file(app: AppHandle, state: State<'_, AppState>, folder: bool) -> R<Option<ContactsImported>> {
    let app_for_read = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        let d = app.dialog().file();
        if folder { pick_folder(d) } else { d.add_filter("vCard", &["vcf"]).blocking_pick_file() }
    })
    .await
    .map_err(|e| app_error(e.to_string()))?;
    let Some(picked) = picked else { return Ok(None) };
    let (found, added) = match picked.clone().into_path() {
        Ok(path) => import::import_vcards(&state.engine.store, &path)?,
        // Android's pick screen hands back a content:// address: read it through the fs plugin
        // into a temporary copy, which the import then reads as an ordinary file.
        Err(_) => {
            let copy = std::env::temp_dir().join(format!("vem-contacts-{}.vcf", uuid::Uuid::new_v4().simple()));
            copy_picked(&app_for_read, picked, &copy)?;
            let result = import::import_vcards(&state.engine.store, &copy);
            let _ = std::fs::remove_file(&copy);
            result?
        }
    };
    Ok(Some(ContactsImported { found, added }))
}

/// A file the user picked, copied to `to`. Works for a Windows path and for a content:// address.
fn copy_picked(app: &AppHandle, picked: tauri_plugin_dialog::FilePath, to: &std::path::Path) -> R<()> {
    use tauri_plugin_fs::FsExt;
    let unreadable = |e: std::io::Error| VemError::new(Code::ImportRead01).with_detail(e.kind().to_string());
    let mut options = tauri_plugin_fs::OpenOptions::new();
    options.read(true);
    let mut from = app.fs().open(picked, options).map_err(unreadable)?;
    let mut out = std::fs::File::create(to).map_err(|e| VemError::new(Code::StoreWrite01).with_detail(e.to_string()))?;
    std::io::copy(&mut from, &mut out).map_err(unreadable)?;
    Ok(())
}

/// The whole address book as one .vcf file where the user chooses. The path, or None when the
/// dialog was closed.
#[tauri::command]
async fn export_contacts(app: AppHandle, state: State<'_, AppState>, file_name: String) -> R<Option<String>> {
    use std::io::Write;
    use tauri_plugin_fs::FsExt;
    let name = format!("{}.vcf", parse::safe_file_name(&file_name));
    let dialog_app = app.clone();
    let dialog_name = name.clone();
    let target = tauri::async_runtime::spawn_blocking(move || {
        dialog_app.dialog().file().set_file_name(dialog_name).add_filter("vCard", &["vcf"]).blocking_save_file()
    })
    .await
    .map_err(|e| app_error(e.to_string()))?;
    let Some(target) = target else { return Ok(None) };
    // On the PC the full path; on Android the save screen gives a content:// address, which
    // means nothing to the user, so the screen names the file instead.
    let shown = target.clone().into_path().map(|p| p.to_string_lossy().into_owned()).unwrap_or(name);
    let text = import::vcard::write(&state.engine.store.contacts("")?);
    let failed = |e: std::io::Error| VemError::new(Code::StoreWrite01).with_detail(e.to_string());
    let mut options = tauri_plugin_fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    let mut file = app.fs().open(target, options).map_err(failed)?;
    file.write_all(text.as_bytes()).map_err(failed)?;
    file.flush().map_err(failed)?;
    Ok(Some(shown))
}

#[tauri::command]
fn start_import(
    app: AppHandle,
    state: State<'_, AppState>,
    source: ImportSource,
    target: ImportTarget,
    password: Option<String>,
    rescue: Option<bool>,
) -> R<String> {
    // Checked before the job starts, so a wrong password is answered at once on the same screen.
    import::check_password(&source, password.as_deref())?;
    let tool = match rescue {
        Some(true) => Some(import::rescue::tool().ok_or_else(|| app_error("the rescue tool is not installed"))?),
        _ => None,
    };
    let label = source.label.clone();
    spawn_import(app, &state, label, target.clone(), move |engine, job, emit, cancel| match &tool {
        Some(tool) => import::run_rescue(&engine.store, job, &source, &target, emit, cancel, tool),
        None => import::run(&engine.store, job, &source, &target, emit, cancel),
    })
}

/// Whether the rescue tool for damaged PST files was installed with the app.
#[tauri::command]
fn rescue_available() -> bool {
    import::rescue::tool().is_some()
}

/// "Uit een ander postvak": download the old mailbox's mail (read-only), then copy it.
#[tauri::command]
fn import_from_account(app: AppHandle, state: State<'_, AppState>, source_account_id: String, target: ImportTarget) -> R<String> {
    let label = state.engine.store.account(&source_account_id)?.display_name;
    spawn_import(app, &state, label, target.clone(), move |engine, job, emit, cancel| {
        emit(ImportProgress { job_id: job.to_string(), ..Default::default() });
        tauri::async_runtime::block_on(engine.download_bodies(&source_account_id, cancel))?;
        import::account::run(&engine.store, job, &source_account_id, &target, emit, cancel)
    })
}

/// Run an import in the background with progress events, a stop switch and a final event.
fn spawn_import(
    app: AppHandle,
    state: &AppState,
    source: String,
    target: ImportTarget,
    work: impl FnOnce(&Engine, &str, &dyn Fn(ImportProgress), &AtomicBool) -> vem_core::Result<import::ImportReport> + Send + 'static,
) -> R<String> {
    let job = uuid::Uuid::new_v4().simple().to_string();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = state.imports.lock().unwrap_or_else(|e| e.into_inner());
        // One import at a time: a second press of "Ophalen" must not start a second copy.
        if !running.is_empty() {
            return Err(app_error("an import is running"));
        }
        running.insert(job.clone(), cancel.clone());
    }
    let engine = state.engine.clone();
    let job2 = job.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Every event names its source, so the screen shows a result only next to its own file.
        let emit = |p: ImportProgress| {
            let p = ImportProgress { source: Some(source.clone()), ..p };
            if let Some(state) = tauri::Manager::try_state::<AppState>(&app) {
                *state.last_import.lock().unwrap_or_else(|e| e.into_inner()) = Some(p.clone());
            }
            let _ = app.emit("import:progress", p);
        };
        let result = work(&engine, &job2, &emit, &cancel);
        let (report, error) = match result {
            Ok(r) => (r, None),
            Err(e) => {
                vem_core::log::error("import.failed", &e);
                // Reported before the last event, so the screen can say whether Martijn hears of it.
                let reported = tauri::async_runtime::block_on(engine.report(None, &e));
                (import::ImportReport::default(), Some(e.with_reported(reported)))
            }
        };
        let skipped = report.skipped.iter().map(|(folder, reason)| ImportSkip { folder: folder.clone(), reason: reason.clone() }).collect();
        emit(ImportProgress {
            job_id: job2.clone(),
            done: report.added,
            total: Some(report.added),
            finished: true,
            error,
            already_there: report.already_there,
            contacts_added: report.contacts,
            all_marked_read: report.all_marked_read,
            rescued: report.rescued,
            skipped,
            folder_id: report.folder.map(vem_core::store::folders::folder_key),
            ..Default::default()
        });
        if let ImportTarget::Mailbox { account_id } = &target {
            engine.wake(Some(account_id));
        }
        let accounts = engine.store.accounts().unwrap_or_default();
        for a in accounts {
            let _ = app.emit("mail:changed", serde_json::json!({ "accountId": a.id, "folderId": null }));
        }
        if let Some(state) = tauri::Manager::try_state::<AppState>(&app) {
            state.imports.lock().unwrap_or_else(|e| e.into_inner()).remove(&job2);
        }
    });
    Ok(job)
}

/// The running import's latest progress, or the last finished one, for when the Import screen
/// opens again.
#[tauri::command]
fn import_status(state: State<'_, AppState>) -> Option<ImportProgress> {
    state.last_import.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[tauri::command]
fn list_originals(state: State<'_, AppState>) -> R<Vec<OriginalCopy>> {
    state.engine.store.originals()
}

#[tauri::command]
fn delete_original(state: State<'_, AppState>, id: String) -> R<()> {
    state.engine.store.delete_original(&id)
}

#[tauri::command]
async fn export_folder(app: AppHandle, state: State<'_, AppState>, folder_id: String) -> R<Option<String>> {
    let fid = parse_folder_key(&folder_id)?;
    let info = state.engine.store.folder(fid)?;
    let shown = vem_core::imap::utf7::decode(&info.name).replace(['/', '\\', '.'], " ");
    let name = format!("{}.mbox", parse::safe_file_name(shown.trim()));
    #[cfg(target_os = "ios")]
    let fs_app = app.clone();
    let target = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_file_name(name).add_filter("mbox", &["mbox"]).blocking_save_file()
    })
    .await
    .map_err(|e| app_error(e.to_string()))?;
    let Some(path) = target.and_then(|p| p.into_path().ok()) else { return Ok(None) };
    let store = state.engine.store.clone();
    let p2: PathBuf = path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // An iPhone lets the app write to the chosen file only, not beside it as the export does.
        #[cfg(target_os = "ios")]
        return crate::iphone::write_through(&fs_app, &p2, |own| import::export::export_folder(&store, fid, own));
        #[cfg(not(target_os = "ios"))]
        import::export::export_folder(&store, fid, &p2)
    })
        .await
        .map_err(|e| app_error(e.to_string()))??;
    Ok(Some(path.to_string_lossy().into_owned()))
}

// ---- Martijn, the phone, quitting --------------------------------------------------

#[tauri::command]
fn send_wish(state: State<'_, AppState>, text: String) -> R<()> {
    if text.trim().is_empty() {
        return Ok(());
    }
    state.engine.send_wish(&text)
}

#[tauri::command]
fn help_report(state: State<'_, AppState>) -> R<String> {
    vem_core::report::help_report(&state.engine.store, &state.engine.facts)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairInfo {
    qr_svg: String,
}

/// The code that downloads the Android app. None in a build without releases of its own.
#[tauri::command]
fn phone_app_code() -> R<Option<PairInfo>> {
    let Some(url) = option_env!("VEM_UPDATE_URL").and_then(vem_core::apk_update::apk_url) else { return Ok(None) };
    Ok(Some(PairInfo { qr_svg: vem_core::qr::svg(&url)? }))
}

#[tauri::command]
fn pair_phone(state: State<'_, AppState>) -> R<PairInfo> {
    let store = &state.engine.store;
    let account = match contacts_sync::paired_account(store)? {
        Some(a) => a,
        None => store
            .accounts()?
            .into_iter()
            .find(|a| a.kind == AccountKind::Imap)
            .map(|a| a.id)
            .ok_or_else(|| app_error("no mailbox"))?,
    };
    let qr_svg = contacts_sync::pair(store, &state.engine.secrets, &account)?;
    state.engine.wake(Some(&account));
    Ok(PairInfo { qr_svg })
}

/// Whether a phone is linked, so "Koppeling verbreken" only shows when there is one.
#[tauri::command]
fn phone_paired(state: State<'_, AppState>) -> R<bool> {
    Ok(contacts_sync::paired_account(&state.engine.store)?.is_some())
}

/// When the phone last had all mail kept on this PC (docs/pc-to-phone.md); None before the first copy.
#[tauri::command]
fn phone_last_copy(state: State<'_, AppState>) -> R<Option<vem_core::lan::LastCopy>> {
    state.engine.store.kv_get(vem_core::lan::LAST_KEY)
}

/// The phone before its first mailbox: which mailboxes the PC's code names. Keeps nothing.
#[tauri::command]
fn read_pair_code(state: State<'_, AppState>, text: String) -> R<contacts_sync::PairOffer> {
    contacts_sync::pair_offer(&state.engine.store, &text)
}

/// The phone side of "Telefoon koppelen": the text of the code the camera read on the PC.
#[tauri::command]
fn pair_with_code(state: State<'_, AppState>, text: String) -> R<()> {
    let account = contacts_sync::pair_from_code(&state.engine.store, &state.engine.secrets, &text)?;
    state.engine.wake(Some(&account));
    Ok(())
}

#[tauri::command]
fn unpair_phone(state: State<'_, AppState>) -> R<()> {
    contacts_sync::unpair(&state.engine.store, &state.engine.secrets)
}

#[tauri::command]
fn quit_app(app: AppHandle) -> R<()> {
    shell::quit(&app);
    Ok(())
}

pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        app_info,
        crate::updates::update_offer,
        crate::updates::install_update,
        set_shell_texts,
        list_accounts,
        find_mail_accounts,
        lookup_settings,
        add_account,
        add_account_oauth,
        oauth_available,
        remove_account,
        set_signature,
        set_account_addresses,
        list_domain_inboxes,
        list_domain_messages,
        list_lists_places,
        list_mailing_lists,
        get_mailing_list,
        list_list_messages,
        set_list_place,
        set_list_muted,
        delete_list_mail,
        set_list_delete_new,
        unsubscribe_list,
        open_unsubscribe_page,
        open_google_app_passwords,
        list_folders,
        list_messages,
        get_message,
        set_read,
        set_important,
        delete_messages,
        move_messages,
        undo,
        empty_trash,
        search,
        list_tags,
        create_tag,
        delete_tag,
        set_message_tags,
        list_tag_messages,
        list_contacts,
        save_contact,
        delete_contact,
        contact_messages,
        save_draft,
        delete_draft,
        load_draft,
        send_message,
        cancel_send,
        list_outbox,
        pick_attachments,
        attachment_info,
        send_size_limit,
        pick_text_photo,
        paste_text_photo,
        open_attachment,
        save_attachment,
        forward_attachments,
        sync_now,
        get_settings,
        save_settings,
        find_import_sources,
        pick_import_file,
        import_contacts_file,
        export_contacts,
        start_import,
        rescue_available,
        phone_paired,
        phone_last_copy,
        import_status,
        cancel_sign_in,
        update_password,
        reauth_account,
        import_from_account,
        list_originals,
        delete_original,
        export_folder,
        send_wish,
        help_report,
        pair_phone,
        phone_app_code,
        read_pair_code,
        pair_with_code,
        unpair_phone,
        quit_app,
        crate::backup_cmd::start_backup,
        crate::backup_cmd::stop_backup,
        crate::backup_cmd::pick_backup,
        crate::backup_cmd::start_restore,
        crate::agent_cmd::agent_state,
        crate::agent_cmd::save_agent_settings,
        crate::agent_cmd::agent_actions,
        crate::agent_cmd::agent_client_config,
    ]
}
