//! Keep the local copy in step with the server (docs/sync.md).
//!
//! Order per account: send our pending actions first, then folders, then each folder's new
//! messages, flags and deletions, then bodies in the background, newest first.

use std::collections::{HashMap, HashSet};

use super::client::{Imap, RemoteMessage};
use super::{labels, ops};
use crate::error::Result;
use crate::model::FolderRole;
use crate::store::folders::{FolderInfo, FolderSync};
use crate::store::{NewMessage, Store};

/// Fetch this many messages per command, so one huge folder does not hold one giant reply.
pub const FETCH_CHUNK: usize = 200;
/// During a first fetch the screens hear of the first part and then of every fifth: each time
/// they read their lists again.
const TELL_EVERY: usize = 5;

#[derive(Debug, Default, Clone)]
pub struct SyncReport {
    /// New unread messages in a Postvak IN, for Windows notifications.
    pub new_in_inbox: Vec<i64>,
    pub changed_folders: HashSet<i64>,
    /// A folder came or went on the server: the folder list on screen must be read again.
    pub folder_list_changed: bool,
}

impl SyncReport {
    fn merge(&mut self, other: SyncReport) {
        self.new_in_inbox.extend(other.new_in_inbox);
        self.changed_folders.extend(other.changed_folders);
        self.folder_list_changed |= other.folder_list_changed;
    }
}

/// What a sync has finished so far, told while it runs so the screens need not wait for the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// The folder list is stored and a shown folder came or went.
    FolderList,
    /// One folder is up to date and its messages changed (or it was fetched for the first time),
    /// or a first fetch stored another part of it.
    Folder(i64),
}

/// Sync the folder list, then every folder. `first_run` marks existing mail as not new.
pub async fn sync_account(store: &Store, imap: &mut Imap, account_id: &str, first_run: bool) -> Result<SyncReport> {
    sync_account_with_progress(store, imap, account_id, first_run, &|_| {}).await
}

/// As `sync_account`, telling `progress` after the folder list and after each folder. On a first
/// fetch Postvak IN then shows as soon as it is in, not after every other folder too.
pub async fn sync_account_with_progress(
    store: &Store,
    imap: &mut Imap,
    account_id: &str,
    first_run: bool,
    progress: &(dyn Fn(Progress) + Send + Sync),
) -> Result<SyncReport> {
    ops::apply_pending(store, imap, account_id).await?;
    store.set_capabilities(account_id, &imap.capabilities())?;
    let (folder_list_changed, on_server) = sync_folder_list(store, imap, account_id).await?;
    if folder_list_changed {
        progress(Progress::FolderList);
    }
    let mut report = SyncReport { folder_list_changed, ..SyncReport::default() };
    let mut infos = store.folder_infos(account_id)?;
    // A folder that waits to be made on the server (an import that is running) is not there to
    // open yet; it comes along in the next round.
    infos.retain(|f| on_server.contains(&f.name));
    // Postvak IN first: that is where people look.
    infos.sort_by_key(|f| if f.role == Some(FolderRole::Inbox) { 0 } else { 1 });
    for f in infos {
        let never_fetched = !f.sync.fetched();
        let r = sync_folder_with_progress(store, imap, &f, first_run, progress).await?;
        // A folder fetched for the first time counts as changed even when it is empty: the screens
        // stop saying "being fetched" for it.
        if never_fetched || r.changed_folders.contains(&f.id) {
            progress(Progress::Folder(f.id));
        }
        report.merge(r);
    }
    update_quota(store, imap, account_id).await?;
    Ok(report)
}

/// Brings the stored folder list in line with the server. True when a folder the screens show
/// (a selectable one) came or went.
pub async fn sync_folders(store: &Store, imap: &mut Imap, account_id: &str) -> Result<bool> {
    sync_folder_list(store, imap, account_id).await.map(|(changed, _)| changed)
}

/// As `sync_folders`, also giving the names of the folders the server has.
async fn sync_folder_list(store: &Store, imap: &mut Imap, account_id: &str) -> Result<(bool, HashSet<String>)> {
    let remote = imap.list_folders().await?;
    let shown_before: HashSet<String> = store.folder_infos(account_id)?.into_iter().map(|f| f.name).collect();
    let mut keep = Vec::new();
    let mut shown_now = HashSet::new();
    // The contacts folder of decision 19 holds one encrypted message for our own use; it is not
    // mail and never shows in the folder list (docs/sync.md).
    for f in remote.iter().filter(|f| !f.skip && f.name != crate::contacts_sync::FOLDER) {
        store.upsert_folder(account_id, &f.name, f.delimiter.as_deref(), f.role, f.selectable)?;
        keep.push(f.name.clone());
        if f.selectable {
            shown_now.insert(f.name.clone());
        }
    }
    store.remove_folders_except(account_id, &keep)?;
    Ok((shown_before != shown_now, keep.into_iter().collect()))
}

/// One folder: UIDVALIDITY check, new messages, then flags and deletions of known ones.
/// `progress` hears of each part of a first fetch.
async fn sync_folder_with_progress(
    store: &Store,
    imap: &mut Imap,
    f: &FolderInfo,
    first_run: bool,
    progress: &(dyn Fn(Progress) + Send + Sync),
) -> Result<SyncReport> {
    let state = imap.open(&f.name, false).await?;
    let mut report = SyncReport::default();
    let renumbered = f.sync.uidvalidity.is_some() && state.uidvalidity != f.sync.uidvalidity;
    if renumbered {
        // The server renumbered the folder: everything cached for it is invalid.
        store.reset_folder(f.id)?;
        report.changed_folders.insert(f.id);
    }
    // Until a folder is in completely its mail is mail that was already there, also after a
    // restart halfway: no notification for it. The numbering is stored before the first message,
    // so a fetch that breaks off goes on, and a renumbering in between is noticed.
    let first_fetch = !f.sync.fetched() || renumbered;
    if first_fetch {
        let started = FolderSync { uidvalidity: state.uidvalidity, incomplete: true, ..FolderSync::default() };
        store.set_folder_sync(f.id, &started)?;
    }
    store.set_folder_keywords_ok(f.id, state.keywords_ok)?;
    let known = store.uids_in_folder(f.id)?;
    let max_known = known.iter().map(|(_, u)| *u).max().unwrap_or(0);

    if state.exists > 0 {
        let unchanged_next = f.sync.uidnext.is_some() && f.sync.uidnext == state.uidnext && !known.is_empty();
        if first_fetch {
            fetch_missing(store, imap, f, &known, progress).await?;
            report.changed_folders.insert(f.id);
        } else if !unchanged_next {
            let new = imap.fetch(&format!("{}:*", max_known + 1), false).await?;
            // "n:*" always returns the last message, even when its UID is below n.
            let waiting = ops::pending_move_uids(store, &f.account_id, f.id)?;
            let new: Vec<RemoteMessage> =
                new.into_iter().filter(|m| m.uid > max_known && !waiting.contains(&m.uid)).collect();
            for chunk in new.chunks(FETCH_CHUNK) {
                for m in chunk {
                    let id = store_remote(store, f, m)?;
                    report.changed_folders.insert(f.id);
                    if !first_run && f.role == Some(FolderRole::Inbox) && !m.seen {
                        report.new_in_inbox.push(id);
                    }
                }
            }
        }
        if !known.is_empty() {
            let r = sync_known(store, imap, f, &known, max_known).await?;
            report.merge(r);
        }
    } else if !known.is_empty() {
        for (id, _) in &known {
            store.delete_message(*id)?;
        }
        report.changed_folders.insert(f.id);
    }
    store.set_folder_sync(
        f.id,
        &FolderSync {
            uidvalidity: state.uidvalidity,
            uidnext: state.uidnext,
            highest_modseq: state.highest_modseq,
            incomplete: false,
        },
    )?;
    Ok(report)
}

/// A first fetch: every message the index does not have yet, newest first, stored part by part.
/// The newest mail then shows within seconds however large the folder is, and a connection that
/// breaks halfway goes on where it was.
async fn fetch_missing(
    store: &Store,
    imap: &mut Imap,
    f: &FolderInfo,
    known: &[(i64, u32)],
    progress: &(dyn Fn(Progress) + Send + Sync),
) -> Result<()> {
    let have: HashSet<u32> = known.iter().map(|(_, uid)| *uid).collect();
    let waiting = ops::pending_move_uids(store, &f.account_id, f.id)?;
    let mut missing: Vec<u32> =
        imap.uids().await?.into_iter().filter(|u| !have.contains(u) && !waiting.contains(u)).collect();
    missing.sort_unstable_by(|a, b| b.cmp(a));
    let parts = missing.chunks(FETCH_CHUNK).len();
    for (i, part) in missing.chunks(FETCH_CHUNK).enumerate() {
        for m in imap.fetch(&super::client::uid_set(part), false).await?.iter().filter(|m| part.contains(&m.uid)) {
            store_remote(store, f, m)?;
        }
        // The last part is told by the caller, when the folder is complete.
        if i % TELL_EVERY == 0 && i + 1 < parts {
            progress(Progress::Folder(f.id));
        }
    }
    Ok(())
}

/// Flags changed elsewhere, and messages deleted elsewhere.
async fn sync_known(
    store: &Store,
    imap: &mut Imap,
    f: &FolderInfo,
    known: &[(i64, u32)],
    max_known: u32,
) -> Result<SyncReport> {
    let mut report = SyncReport::default();
    let server: HashSet<u32> = imap.uids().await?;
    for (id, uid) in known {
        if !server.contains(uid) {
            store.delete_message(*id)?;
            report.changed_folders.insert(f.id);
        }
    }
    let flags = imap.fetch_flags(&format!("1:{max_known}")).await?;
    let by_uid: HashMap<u32, i64> = known.iter().map(|(id, uid)| (*uid, *id)).collect();
    for m in flags {
        let Some(id) = by_uid.get(&m.uid) else { continue };
        let cur = store.message(*id)?;
        if cur.summary.unread == m.seen || cur.summary.important != m.flagged {
            store.set_flags(*id, Some(!m.seen), Some(m.flagged))?;
            report.changed_folders.insert(f.id);
        }
        apply_keywords(store, f, *id, &m)?;
    }
    Ok(report)
}

/// Add one server message to the index. A message we moved or appended ourselves is already
/// there without a UID; it is adopted by its Message-ID instead of shown twice.
fn store_remote(store: &Store, f: &FolderInfo, m: &RemoteMessage) -> Result<i64> {
    let parsed_id = crate::parse::parse(&m.raw).message_id;
    if let Some(mid) = parsed_id.as_deref()
        && let Some(id) = store.adopt_by_message_id(f.id, mid, m.uid)? {
            store.set_flags(id, Some(!m.seen), Some(m.flagged))?;
            apply_keywords(store, f, id, m)?;
            return Ok(id);
        }
    let id = store.insert_message(&NewMessage {
        account_id: f.account_id.clone(),
        folder_id: f.id,
        uid: Some(m.uid),
        raw: m.raw.clone(),
        has_body: false,
        unread: !m.seen,
        important: m.flagged,
        size: m.size,
        fallback_date: m.internal_date,
    })?;
    apply_keywords(store, f, id, m)?;
    Ok(id)
}

/// Server keywords and Gmail labels become tags (docs/sync.md, Tags and the star).
fn apply_keywords(store: &Store, f: &FolderInfo, id: i64, m: &RemoteMessage) -> Result<()> {
    let mut tag_ids = Vec::new();
    let mut add = |on_server: &str, shown: &str| -> Result<()> {
        let is_known = store.tag_for_keyword(on_server)?.is_some();
        if is_known || !labels::is_being_deleted(store, &f.account_id, f.id, on_server)? {
            tag_ids.push(store.tag_from_server(on_server, shown)?.id);
        }
        Ok(())
    };
    for k in &m.keywords {
        if let Some(name) = k.strip_prefix("$vem_") {
            add(k, &name.replace('_', " "))?;
        }
    }
    for l in &m.gmail_labels {
        if l.starts_with('\\') {
            continue;
        }
        add(&format!("gmail:{l}"), &super::utf7::decode(l))?;
    }
    if !tag_ids.is_empty() || !m.keywords.is_empty() || !m.gmail_labels.is_empty() {
        store.set_message_tags(id, &tag_ids)?;
    }
    Ok(())
}

/// Download up to `max` bodies, newest first. Returns how many arrived.
pub async fn fetch_bodies(store: &Store, imap: &mut Imap, account_id: &str, max: u32) -> Result<usize> {
    let todo = store.without_body(account_id, max)?;
    let mut by_folder: HashMap<i64, Vec<(i64, u32)>> = HashMap::new();
    for (id, folder, uid) in todo {
        by_folder.entry(folder).or_default().push((id, uid));
    }
    let mut done = 0;
    for (folder, items) in by_folder {
        let info = store.folder(folder)?;
        imap.open(&info.name, false).await?;
        for chunk in items.chunks(25) {
            let uids: Vec<u32> = chunk.iter().map(|(_, u)| *u).collect();
            let got = imap.fetch(&super::client::uid_set(&uids), true).await?;
            for m in got {
                if let Some((id, _)) = chunk.iter().find(|(_, u)| *u == m.uid) {
                    store.set_body(*id, &m.raw)?;
                    done += 1;
                }
            }
        }
    }
    Ok(done)
}

/// Mailbox space: QUOTA where offered, else the sum of message sizes (PLAN.md §2).
pub async fn update_quota(store: &Store, imap: &mut Imap, account_id: &str) -> Result<()> {
    let quota = match imap.quota().await? {
        Some(q) => Some(q),
        None => {
            let used = store.account_size_kb(account_id)?;
            let email = store.account(account_id)?.email;
            Some(crate::model::Quota { used_kb: used, limit_kb: crate::lookup::known_limit_kb(&email) })
        }
    };
    store.set_quota(account_id, quota.as_ref())
}
