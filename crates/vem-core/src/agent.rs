//! Agent access over MCP (decision 38, docs/agent-access.md): an AI agent reaches the mail of a
//! few listed own addresses, and nothing else.
//!
//! Every function here takes a [`Scope`], and every query goes through [`Scope::clause`]. A
//! message outside the scope answers exactly as a message that does not exist
//! (`VEM-AGENT-FIND-01`), so the agent cannot even probe for it. The helper (`vem-mcp`) only
//! calls these functions; it has no network and never opens the secrets file.

use serde::{Deserialize, Serialize};

use crate::compose;
use crate::error::{Code, Result, VemError};
use crate::model::{Addr, AccountKind, Draft, FolderRole, MessageSummary, now};
use crate::parse;
use crate::store::Store;
use crate::store::messages::{message_key, parse_message_key};

pub const SETTINGS_KEY: &str = "agent.settings";
/// Draft ids the agent made: only those may be sent by it.
const DRAFTS_KEY: &str = "agent.drafts";
/// Sends the app has not yet seen (and so not yet released from [`HELD_UNTIL`]).
const SENDS_KEY: &str = "agent.sends";
/// The last calls, for "Laatste acties van de agent".
const ACTIONS_KEY: &str = "agent.actions";
/// Raised by the helper after every change, so the running app looks again.
const SEQ_KEY: &str = "agent.seq";

pub const MAX_PAGE: u32 = 50;
const DEFAULT_PAGE: u32 = 20;
pub const MAX_ATTACHMENT: usize = 10 * 1024 * 1024;
const MAX_TEXT_CHARS: usize = 200_000;
const MAX_THREAD: u32 = 100;
const KEEP_ACTIONS: usize = 50;
/// `send_at` of a message the agent sent that the app has not picked up yet (the year 3000):
/// the undo time starts when the app sees it, with a notification, never while it is closed.
pub const HELD_UNTIL: i64 = 32_503_680_000;

// ---- settings -------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub addresses: Vec<AgentAddress>,
}

/// One listed address. Lezen is implied by being listed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAddress {
    pub email: String,
    #[serde(default)]
    pub drafts: bool,
    #[serde(default)]
    pub send: bool,
}

/// An own address the app knows, offered for the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownAddress {
    pub email: String,
    pub account_id: String,
    pub mailbox: String,
}

/// Every own address of every mailbox: the main address and its other addresses (decision
/// 32). Local folders have no address and are never in scope.
pub fn known_addresses(store: &Store) -> Result<Vec<KnownAddress>> {
    let mut out: Vec<KnownAddress> = Vec::new();
    for a in store.accounts()? {
        if a.kind != AccountKind::Imap {
            continue;
        }
        for email in a.sender_addresses() {
            if !out.iter().any(|k| k.email == email) {
                out.push(KnownAddress { email, account_id: a.id.clone(), mailbox: a.display_name.clone() });
            }
        }
    }
    Ok(out)
}

/// How many of a mailbox's newest messages are looked at for [`found_addresses`].
const FIND_IN_NEWEST: u32 = 5000;
/// How many found addresses are offered per mailbox.
const FOUND_PER_MAILBOX: usize = 8;
/// An address only in To or Cc of Postvak IN mail must be there this often to be offered.
const FOUND_MIN_RECEIVED: u32 = 3;

/// An address mail arrives at, or is sent from, in a mailbox that does not have it as one of its
/// own yet. Offered under Geavanceerd so it can be added to the mailbox ("Andere adressen in dit
/// postvak", decision 32) instead of typed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundAddress {
    pub email: String,
    pub account_id: String,
    pub mailbox: String,
    /// The messages it is in, among the newest looked at.
    pub messages: u32,
}

/// The addresses a mailbox really uses but does not list as its own, most likely first: an
/// address in a delivery header or as sender in Verzonden items is the mailbox's for sure; one
/// only in To or Cc of Postvak IN mail may be a list or someone written to along with it, so it
/// needs a few messages and comes after.
pub fn found_addresses(store: &Store) -> Result<Vec<FoundAddress>> {
    let known: Vec<String> = known_addresses(store)?.into_iter().map(|k| k.email).collect();
    let mut out = Vec::new();
    for a in store.accounts()? {
        if a.kind != AccountKind::Imap {
            continue;
        }
        // address -> (sure signs, messages)
        let mut seen: std::collections::HashMap<String, (u32, u32)> = std::collections::HashMap::new();
        for m in store.address_fields(&a.id, FIND_IN_NEWEST)? {
            let mut sure: Vec<String> = m.delivered_to.split_whitespace().map(str::to_lowercase).collect();
            if m.role.as_deref() == Some("sent") {
                sure.push(m.from.trim().to_lowercase());
            }
            let mut maybe: Vec<String> = Vec::new();
            if m.role.as_deref() == Some("inbox") {
                maybe.extend(m.to.iter().chain(&m.cc).map(|x| x.email.trim().to_lowercase()));
            }
            let mut counted: Vec<String> = Vec::new();
            for (email, is_sure) in sure.into_iter().map(|e| (e, true)).chain(maybe.into_iter().map(|e| (e, false))) {
                if !compose::valid_email(&email) || known.contains(&email) || counted.contains(&email) {
                    continue;
                }
                let e = seen.entry(email.clone()).or_default();
                e.1 += 1;
                if is_sure {
                    e.0 += 1;
                }
                counted.push(email);
            }
        }
        let mut list: Vec<(String, u32, u32)> = seen
            .into_iter()
            .filter(|(_, (sure, n))| *sure > 0 || *n >= FOUND_MIN_RECEIVED)
            .map(|(email, (sure, n))| (email, sure, n))
            .collect();
        list.sort_by(|x, y| (y.1 > 0).cmp(&(x.1 > 0)).then(y.2.cmp(&x.2)).then(x.0.cmp(&y.0)));
        out.extend(list.into_iter().take(FOUND_PER_MAILBOX).map(|(email, _, messages)| FoundAddress {
            email,
            account_id: a.id.clone(),
            mailbox: a.display_name.clone(),
            messages,
        }));
    }
    Ok(out)
}

pub fn settings(store: &Store) -> Result<AgentSettings> {
    Ok(store.kv_get::<AgentSettings>(SETTINGS_KEY)?.unwrap_or_default())
}

/// Save the settings. Only addresses the app knows are accepted (no free text, so a typing
/// mistake cannot open the wrong mail). Versturen needs a draft, so it brings Concepten maken.
pub fn save_settings(store: &Store, s: &AgentSettings) -> Result<AgentSettings> {
    let known = known_addresses(store)?;
    let mut addresses: Vec<AgentAddress> = Vec::new();
    for a in &s.addresses {
        let email = a.email.trim().to_lowercase();
        if !known.iter().any(|k| k.email == email) {
            return Err(VemError::new(Code::AgentSet01).with_detail(email));
        }
        if addresses.iter().any(|x| x.email == email) {
            continue;
        }
        addresses.push(AgentAddress { email, drafts: a.drafts || a.send, send: a.send });
    }
    let clean = AgentSettings { enabled: s.enabled, addresses };
    store.kv_set(SETTINGS_KEY, &clean)?;
    crate::log::event("agent.settings", &[("enabled", if clean.enabled { "yes" } else { "no" }), ("addresses", &clean.addresses.len().to_string())]);
    Ok(clean)
}

// ---- the scope ------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    email: String,
    account_id: String,
    mailbox: String,
    drafts: bool,
    send: bool,
}

/// The listed addresses, each tied to the mailbox it belongs to.
#[derive(Debug, Clone)]
pub struct Scope {
    entries: Vec<Entry>,
}

impl Scope {
    /// Read the scope as it is now. Off, or no address that still belongs to a mailbox:
    /// `VEM-AGENT-OFF-01`.
    pub fn load(store: &Store) -> Result<Scope> {
        let s = settings(store)?;
        if !s.enabled {
            return Err(VemError::new(Code::AgentOff01));
        }
        let known = known_addresses(store)?;
        let entries: Vec<Entry> = s
            .addresses
            .iter()
            .filter_map(|a| {
                let k = known.iter().find(|k| k.email == a.email.to_lowercase())?;
                Some(Entry {
                    email: k.email.clone(),
                    account_id: k.account_id.clone(),
                    mailbox: k.mailbox.clone(),
                    drafts: a.drafts || a.send,
                    send: a.send,
                })
            })
            .collect();
        if entries.is_empty() {
            return Err(VemError::new(Code::AgentOff01).with_detail("no addresses"));
        }
        Ok(Scope { entries })
    }

    fn entry(&self, email: &str) -> Option<&Entry> {
        let e = email.trim().to_lowercase();
        self.entries.iter().find(|x| x.email == e)
    }

    /// The same scope, narrowed to one listed address.
    fn only(&self, email: &str) -> Result<Scope> {
        let e = self.entry(email).ok_or_else(|| deny(format!("{} is not a listed address", email.trim())))?;
        Ok(Scope { entries: vec![e.clone()] })
    }

    /// The SQL condition on `messages m`, with anonymous `?` parameters, and its values in order.
    /// A message is in scope when a listed address received it (To, Cc or a delivery header) or
    /// sent it, in the mailbox that has that address, and it is not waiting to be deleted.
    fn clause(&self) -> (String, Vec<String>) {
        let mut parts = Vec::new();
        let mut args = Vec::new();
        for e in &self.entries {
            parts.push(
                "(m.account_id = ? AND (instr(lower(m.to_json), ?) > 0 OR instr(lower(m.cc_json), ?) > 0
                  OR instr(COALESCE(m.delivered_to, ''), ?) > 0 OR lower(m.from_email) = ?))",
            );
            let json_needle = format!("\"email\":\"{}\"", e.email);
            args.extend([e.account_id.clone(), json_needle.clone(), json_needle, format!(" {} ", e.email), e.email.clone()]);
        }
        (format!("m.hidden = 0 AND ({})", parts.join(" OR ")), args)
    }

    fn summaries(&self, store: &Store, extra: &str, extra_args: Vec<Box<dyn rusqlite::ToSql>>, tail: &str) -> Result<Vec<MessageSummary>> {
        let (clause, args) = self.clause();
        let mut all: Vec<Box<dyn rusqlite::ToSql>> = args.into_iter().map(|a| Box::new(a) as Box<dyn rusqlite::ToSql>).collect();
        all.extend(extra_args);
        let refs: Vec<&dyn rusqlite::ToSql> = all.iter().map(|b| b.as_ref()).collect();
        store.summaries_where(&format!("{clause}{extra} {tail}"), &refs)
    }

    fn contains(&self, store: &Store, id: i64) -> Result<bool> {
        Ok(!self.summaries(store, " AND m.id = ?", vec![Box::new(id)], "")?.is_empty())
    }

    /// The message id, when the key names a message in scope; otherwise "not found".
    fn find(&self, store: &Store, key: &str) -> Result<i64> {
        let id = parse_message_key(key).map_err(|_| not_found(key))?;
        if self.contains(store, id)? { Ok(id) } else { Err(not_found(key)) }
    }
}

fn not_found(key: &str) -> VemError {
    VemError::new(Code::AgentFind01).with_detail(key.to_string())
}

fn deny(detail: impl Into<String>) -> VemError {
    VemError::new(Code::AgentDeny01).with_detail(detail)
}

// ---- reading --------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddressInfo {
    pub email: String,
    pub mailbox: String,
    pub read: bool,
    pub drafts: bool,
    pub send: bool,
}

pub fn list_addresses(scope: &Scope) -> Vec<AddressInfo> {
    scope
        .entries
        .iter()
        .map(|e| AddressInfo { email: e.email.clone(), mailbox: e.mailbox.clone(), read: true, drafts: e.drafts, send: e.send })
        .collect()
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchRequest {
    /// Words to find in subject, addresses, text and attachment names. None: newest first.
    pub query: Option<String>,
    /// One listed address; None: all of them.
    pub address: Option<String>,
    /// A folder role (inbox, sent, drafts, trash, junk, archive) or a folder name.
    pub folder: Option<String>,
    pub unread_only: bool,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSummary {
    pub id: String,
    pub date: String,
    pub from: Addr,
    pub to: Vec<Addr>,
    pub subject: String,
    pub preview: String,
    pub folder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_role: Option<String>,
    pub unread: bool,
    pub has_attachments: bool,
}

fn folder_of(store: &Store, folder_id: &str) -> (String, Option<String>) {
    folder_id
        .parse::<i64>()
        .ok()
        .and_then(|id| store.folder(id).ok())
        .map(|f| (f.name, f.role.map(|r| r.as_str().to_string())))
        .unwrap_or_default()
}

fn agent_summary(store: &Store, m: MessageSummary) -> AgentSummary {
    let (folder, folder_role) = folder_of(store, &m.folder_id);
    AgentSummary {
        id: m.id,
        date: m.date,
        from: m.from,
        to: m.to,
        subject: m.subject,
        preview: m.preview,
        folder,
        folder_role,
        unread: m.unread,
        has_attachments: m.has_attachments,
    }
}

pub fn search(store: &Store, scope: &Scope, req: &SearchRequest) -> Result<Vec<AgentSummary>> {
    let narrowed;
    let scope = match req.address.as_deref().filter(|a| !a.trim().is_empty()) {
        Some(a) => {
            narrowed = scope.only(a)?;
            &narrowed
        }
        None => scope,
    };
    let mut extra = String::new();
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(q) = req.query.as_deref().and_then(crate::store::fts_query) {
        extra.push_str(" AND m.id IN (SELECT rowid FROM messages_fts WHERE messages_fts MATCH ?)");
        args.push(Box::new(q));
    }
    if let Some(f) = req.folder.as_deref().map(str::trim).filter(|f| !f.is_empty()) {
        extra.push_str(" AND m.folder_id IN (SELECT id FROM folders WHERE role = lower(?) OR lower(name) = lower(?))");
        args.push(Box::new(f.to_string()));
        args.push(Box::new(f.to_string()));
    }
    if req.unread_only {
        extra.push_str(" AND m.unread = 1");
    }
    let limit = if req.limit == 0 { DEFAULT_PAGE } else { req.limit.min(MAX_PAGE) };
    args.push(Box::new(limit));
    args.push(Box::new(req.offset));
    let list = scope.summaries(store, &extra, args, "ORDER BY m.date DESC, m.id DESC LIMIT ? OFFSET ?")?;
    Ok(list.into_iter().map(|m| agent_summary(store, m)).collect())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAttachmentInfo {
    pub index: usize,
    pub name: String,
    pub size: usize,
    pub mime: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMessage {
    #[serde(flatten)]
    pub summary: AgentSummary,
    pub cc: Vec<Addr>,
    pub reply_to: Vec<Addr>,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub important: bool,
    pub is_draft: bool,
    /// False while the app has fetched only the headers; the text comes once the app has run.
    pub body_downloaded: bool,
    /// The plain text; an HTML-only message is turned into text. Never the HTML itself.
    pub text: Option<String>,
    pub text_truncated: bool,
    pub attachments: Vec<AgentAttachmentInfo>,
}

pub fn read_message(store: &Store, scope: &Scope, key: &str) -> Result<AgentMessage> {
    let id = scope.find(store, key)?;
    let m = store.message(id)?;
    let raw = if m.has_body { store.read_eml(id)? } else { None };
    let p = raw.as_deref().map(parse::parse);
    let full = p.as_ref().map(|p| match (&p.text, &p.html) {
        (Some(t), _) => t.clone(),
        (None, Some(h)) => mail_parser::html_to_text(h),
        _ => String::new(),
    });
    let truncated = full.as_ref().is_some_and(|t| t.chars().count() > MAX_TEXT_CHARS);
    let text = full.map(|t| if truncated { t.chars().take(MAX_TEXT_CHARS).collect() } else { t });
    Ok(AgentMessage {
        cc: m.cc.clone(),
        reply_to: p.as_ref().map(|p| p.reply_to.clone()).unwrap_or_default(),
        message_id: m.message_id_hdr.clone(),
        in_reply_to: p.as_ref().and_then(|p| p.in_reply_to.clone()),
        references: m.references.clone(),
        important: m.summary.important,
        is_draft: m.is_draft,
        body_downloaded: raw.is_some(),
        text,
        text_truncated: truncated,
        attachments: p
            .as_ref()
            .map(|p| p.attachments.iter().map(|a| AgentAttachmentInfo { index: a.index, name: a.name.clone(), size: a.size, mime: a.mime.clone() }).collect())
            .unwrap_or_default(),
        summary: agent_summary(store, m.summary),
    })
}

/// The messages of one conversation that are in scope, oldest first.
pub fn read_thread(store: &Store, scope: &Scope, key: &str) -> Result<Vec<AgentSummary>> {
    let id = scope.find(store, key)?;
    let m = store.message(id)?;
    let in_reply_to = store.read_eml(id)?.and_then(|raw| parse::parse(&raw).in_reply_to);
    let mut ids: Vec<String> = m.references.clone();
    ids.extend(in_reply_to);
    ids.extend(m.message_id_hdr.clone());
    ids.retain(|i| !i.trim().is_empty());
    ids.dedup();
    if ids.is_empty() {
        return Ok(vec![agent_summary(store, m.summary)]);
    }
    let root = ids[0].clone();
    let marks = vec!["?"; ids.len()].join(",");
    let extra = format!(
        " AND (m.id = ? OR m.message_id_hdr IN ({marks}) OR m.in_reply_to IN ({marks}) OR instr(COALESCE(m.references_json, ''), ?) > 0)"
    );
    let mut args: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(id)];
    for _ in 0..2 {
        args.extend(ids.iter().map(|i| Box::new(i.clone()) as Box<dyn rusqlite::ToSql>));
    }
    args.push(Box::new(root));
    args.push(Box::new(MAX_THREAD));
    let list = scope.summaries(store, &extra, args, "ORDER BY m.date ASC, m.id ASC LIMIT ?")?;
    Ok(list.into_iter().map(|m| agent_summary(store, m)).collect())
}

#[derive(Debug, Clone)]
pub struct AgentAttachment {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

pub fn attachment(store: &Store, scope: &Scope, key: &str, index: usize) -> Result<AgentAttachment> {
    let id = scope.find(store, key)?;
    let raw = store.read_eml(id)?.ok_or_else(|| not_found(&format!("{key}/{index}")))?;
    let p = parse::parse(&raw);
    let info = p.attachments.iter().find(|a| a.index == index).ok_or_else(|| not_found(&format!("{key}/{index}")))?;
    if info.size > MAX_ATTACHMENT {
        return Err(deny(format!("attachment is {} bytes, the limit is {MAX_ATTACHMENT}", info.size)));
    }
    let bytes = parse::attachment_bytes(&raw, index).ok_or_else(|| not_found(&format!("{key}/{index}")))?;
    Ok(AgentAttachment { name: info.name.clone(), mime: info.mime.clone(), bytes })
}

// ---- drafts and sending ---------------------------------------------------------------------

/// The Concepten folder of a mailbox; without one on the server, the local Concepten under
/// `local_label` ("Op deze computer"), as the Write screen does.
pub fn drafts_folder(store: &Store, account_id: &str, local_label: &str) -> Result<i64> {
    if let Some(f) = store.folder_by_role(account_id, FolderRole::Drafts)? {
        return Ok(f);
    }
    let local = store.local_account(local_label)?;
    store.ensure_local_folder(&local.id, &["Concepten".to_string()], Some(FolderRole::Drafts))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DraftRequest {
    /// A listed address with Concepten maken.
    pub from: String,
    /// "Name <address>" or "address".
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    /// Plain text.
    pub body: String,
    /// The id of a message in scope this answers: sets the thread headers, and when `to` is
    /// empty, the receiver (its Reply-To, else its sender).
    pub reply_to_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftResult {
    pub id: String,
    pub from: String,
    pub to: Vec<Addr>,
    pub subject: String,
}

/// "Name <a@b.nl>" or "a@b.nl" as an address; an invalid one is `VEM-SMTP-CMD-01`.
fn parse_addr(s: &str) -> Result<Addr> {
    let s = s.trim();
    let a = match (s.rfind('<'), s.ends_with('>')) {
        (Some(i), true) => Addr::new(Some(s[..i].trim().trim_matches('"')), &s[i + 1..s.len() - 1]),
        _ => Addr::new(None, s),
    };
    if compose::valid_email(&a.email) { Ok(a) } else { Err(VemError::new(Code::SmtpCmd01).with_detail(s.to_string())) }
}

pub fn create_draft(store: &Store, scope: &Scope, req: &DraftRequest, local_label: &str) -> Result<DraftResult> {
    let entry = scope.entry(&req.from).ok_or_else(|| deny(format!("{} is not a listed address", req.from.trim())))?;
    if !entry.drafts {
        return Err(deny(format!("Concepten maken is off for {}", entry.email)));
    }
    let account = store.account(&entry.account_id)?;
    let mut to: Vec<Addr> = req.to.iter().map(|s| parse_addr(s)).collect::<Result<_>>()?;
    let cc: Vec<Addr> = req.cc.iter().map(|s| parse_addr(s)).collect::<Result<_>>()?;
    let mut subject = req.subject.trim().to_string();
    let (mut in_reply_to, mut references) = (None, Vec::new());
    if let Some(key) = req.reply_to_id.as_deref().filter(|k| !k.trim().is_empty()) {
        let id = scope.find(store, key)?;
        let original = store.message(id)?;
        if to.is_empty() {
            let reply_to = store.read_eml(id)?.map(|r| parse::parse(&r).reply_to).unwrap_or_default();
            to = if reply_to.is_empty() { vec![original.summary.from.clone()] } else { reply_to };
        }
        if subject.is_empty() {
            let s = original.summary.subject.trim();
            subject = if s.to_lowercase().starts_with("re:") { s.to_string() } else { format!("Re: {s}") };
        }
        references = original.references.clone();
        if let Some(mid) = original.message_id_hdr.clone() {
            references.push(mid.clone());
            in_reply_to = Some(mid);
        }
    }
    let from_address = (entry.email != account.email.to_lowercase()).then(|| entry.email.clone());
    // No attachments: a draft's attachments are file paths on this PC, and the agent must not
    // be able to send a file it names.
    let draft = Draft {
        id: None,
        account_id: account.id.clone(),
        to: to.clone(),
        cc,
        bcc: Vec::new(),
        subject: subject.clone(),
        body_text: req.body.clone(),
        body_html: None,
        attachments: Vec::new(),
        in_reply_to,
        references,
        shrink_photos: false,
        from_address,
    };
    let from = Addr::new(Some(account.display_name.as_str()), &account.send_from(draft.from_address.as_deref()));
    let built = compose::build(&draft, &from, now())?;
    let folder = drafts_folder(store, &account.id, local_label)?;
    let id = store.save_draft(&draft, folder, &built.raw)?;
    let key = message_key(id);
    let mut mine: Vec<String> = store.kv_get(DRAFTS_KEY)?.unwrap_or_default();
    mine.push(key.clone());
    store.kv_set(DRAFTS_KEY, &mine)?;
    bump(store)?;
    Ok(DraftResult { id: key, from: entry.email.clone(), to, subject })
}

/// A send by the agent that the app has to pick up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSend {
    pub outbox_id: String,
    pub account_id: String,
    pub subject: String,
    pub to: Vec<String>,
}

/// Put one of the agent's own drafts in Postvak UIT, held until the app picks it up
/// ([`release_sends`]).
pub fn send_draft(store: &Store, scope: &Scope, key: &str) -> Result<AgentSend> {
    let id = scope.find(store, key)?;
    let mut mine: Vec<String> = store.kv_get(DRAFTS_KEY)?.unwrap_or_default();
    let m = store.message(id)?;
    let draft = match (&m.draft, m.is_draft && mine.contains(&message_key(id))) {
        (Some(d), true) => compose::clean_draft(d.clone()),
        _ => return Err(deny("only a draft made by the agent can be sent by it")),
    };
    let account = store.account(&draft.account_id)?;
    let sender = account.send_from(draft.from_address.as_deref());
    let entry = scope.entry(&sender).ok_or_else(|| deny(format!("{sender} is not a listed address")))?;
    if !entry.send {
        return Err(deny(format!("Versturen is off for {}", entry.email)));
    }
    if draft.to.is_empty() && draft.cc.is_empty() {
        return Err(VemError::new(Code::SmtpCmd01).with_detail("no receiver"));
    }
    // Check it can be built (valid addresses) before it goes into Postvak UIT.
    compose::build(&draft, &Addr::new(Some(account.display_name.as_str()), &sender), now())?;
    let item = store.queue_send(&draft, HELD_UNTIL)?;
    store.delete_message(id)?;
    mine.retain(|k| k != &message_key(id));
    store.kv_set(DRAFTS_KEY, &mine)?;
    let send = AgentSend {
        outbox_id: item.id,
        account_id: draft.account_id.clone(),
        subject: draft.subject.clone(),
        to: draft.to.iter().chain(&draft.cc).map(|a| a.email.clone()).collect(),
    };
    let mut sends: Vec<AgentSend> = store.kv_get(SENDS_KEY)?.unwrap_or_default();
    sends.push(send.clone());
    store.kv_set(SENDS_KEY, &sends)?;
    bump(store)?;
    Ok(send)
}

// ---- the app's side -------------------------------------------------------------------------

fn bump(store: &Store) -> Result<()> {
    let n: u64 = store.kv_get(SEQ_KEY)?.unwrap_or(0);
    store.kv_set(SEQ_KEY, &(n + 1))
}

/// Raised after every change the agent made; the app compares it with the last value it saw.
pub fn change_seq(store: &Store) -> Result<u64> {
    Ok(store.kv_get(SEQ_KEY)?.unwrap_or(0))
}

/// The app takes the agent's sends: each held message gets the normal undo time from now.
/// Returns them, for the notification. A send already cancelled is dropped quietly.
pub fn release_sends(store: &Store, undo_seconds: u32) -> Result<Vec<AgentSend>> {
    let sends: Vec<AgentSend> = store.kv_get(SENDS_KEY)?.unwrap_or_default();
    if sends.is_empty() {
        return Ok(sends);
    }
    store.kv_set(SENDS_KEY, &Vec::<AgentSend>::new())?;
    let at = now() + i64::from(undo_seconds);
    let mut out = Vec::new();
    for s in sends {
        if store.release_held(&s.outbox_id, HELD_UNTIL, at)? {
            out.push(s);
        }
    }
    Ok(out)
}

/// The accounts the agent can reach, so the app can refresh their lists after a change.
pub fn scope_accounts(store: &Store) -> Result<Vec<String>> {
    let mut ids: Vec<String> = Scope::load(store).map(|s| s.entries.into_iter().map(|e| e.account_id).collect()).unwrap_or_default();
    ids.dedup();
    Ok(ids)
}

// ---- the action list ------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAction {
    pub at: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
    /// The subject, kept only in this PC's index like the mail itself; never in the log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Keep one call in the list (the newest 50) and in the log (tool, key and result only).
pub fn record(store: &Store, tool: &str, message_id: Option<&str>, subject: Option<&str>, error: Option<&VemError>) {
    crate::log::event(
        "agent.call",
        &[("tool", tool), ("message", message_id.unwrap_or("")), ("code", error.map(|e| e.code.as_str()).unwrap_or("ok"))],
    );
    let mut list: Vec<AgentAction> = store.kv_get(ACTIONS_KEY).ok().flatten().unwrap_or_default();
    list.push(AgentAction {
        at: crate::model::iso(now()),
        tool: tool.to_string(),
        message_id: message_id.map(str::to_string),
        subject: subject.map(str::to_string),
        error: error.map(|e| e.code.clone()),
    });
    let skip = list.len().saturating_sub(KEEP_ACTIONS);
    let _ = store.kv_set(ACTIONS_KEY, &list.split_off(skip));
}

/// The last calls, newest first.
pub fn actions(store: &Store) -> Result<Vec<AgentAction>> {
    let mut list: Vec<AgentAction> = store.kv_get(ACTIONS_KEY)?.unwrap_or_default();
    list.reverse();
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AccountKind;
    use crate::store::NewMessage;
    use crate::store::testutil::store;

    struct World {
        _dir: tempfile::TempDir,
        s: Store,
        acc: String,
        inbox: i64,
        sent: i64,
        archive: i64,
        other_inbox: i64,
    }

    /// One mailbox with a private address and two support addresses (decision 32), as Martijn
    /// has it, and the mailbox of someone else.
    fn world() -> World {
        let (dir, s) = store();
        let a = s.add_account("Martijn", "martijn@mardax.tech", AccountKind::Imap, None).unwrap();
        s.set_account_addresses(&a.id, &["Martijn@webwinkel.test".into(), "updates@webwinkel.test".into()]).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let sent = s.upsert_folder(&a.id, "Sent", Some("/"), Some(FolderRole::Sent), true).unwrap();
        s.upsert_folder(&a.id, "Drafts", Some("/"), Some(FolderRole::Drafts), true).unwrap();
        let archive = s.upsert_folder(&a.id, "Archief/2026", Some("/"), None, true).unwrap();
        let oma = s.add_account("Oma", "oma@solcon.nl", AccountKind::Imap, None).unwrap();
        let other_inbox = s.upsert_folder(&oma.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        World { _dir: dir, s, acc: a.id, inbox, sent, archive, other_inbox }
    }

    impl World {
        fn put(&self, account: &str, folder: i64, headers: &str, subject: &str) -> i64 {
            let raw = format!(
                "{headers}\r\nSubject: {subject}\r\nDate: Mon, 16 Nov 2026 10:00:00 +0100\r\nMessage-ID: <{subject}@t>\r\n\r\nTekst van {subject}\r\n"
            );
            self.s
                .insert_message(&NewMessage {
                    account_id: account.into(),
                    folder_id: folder,
                    raw: raw.into_bytes(),
                    has_body: true,
                    unread: true,
                    ..Default::default()
                })
                .unwrap()
        }

        fn seed(&self) {
            let (acc, inbox) = (self.acc.as_str(), self.inbox);
            self.put(acc, inbox, "From: klant@bedrijf.nl\r\nTo: Martijn <MARTIJN@webwinkel.test>", "aan-support");
            self.put(acc, inbox, "From: vriend@x.nl\r\nTo: martijn@mardax.tech", "prive");
            self.put(acc, inbox, "Delivered-To: updates@webwinkel.test\r\nFrom: bot@github.com\r\nTo: lijst@club.nl", "bcc-updates");
            self.put(acc, inbox, "From: a@b.nl\r\nTo: martijn@mardax.tech\r\nCc: martijn@webwinkel.test", "cc-support");
            self.put(acc, inbox, "From: a@b.nl\r\nTo: xmartijn@webwinkel.test, martijn@webwinkel.test.evil.com", "lijkt-erop");
            self.put(acc, self.sent, "From: martijn@webwinkel.test\r\nTo: klant@bedrijf.nl", "verstuurd-support");
            self.put(acc, self.sent, "From: martijn@mardax.tech\r\nTo: vriend@x.nl", "verstuurd-prive");
            self.put(acc, self.archive, "From: klant@bedrijf.nl\r\nTo: updates@webwinkel.test", "archief-support");
            self.put(&self.other_account(), self.other_inbox, "From: x@y.nl\r\nTo: martijn@webwinkel.test", "ander-postvak");
            let hidden = self.put(acc, inbox, "From: a@b.nl\r\nTo: martijn@webwinkel.test", "wordt-verwijderd");
            self.s.set_hidden(hidden, true).unwrap();
        }

        fn other_account(&self) -> String {
            self.s.accounts().unwrap().into_iter().find(|a| a.email == "oma@solcon.nl").unwrap().id
        }

        fn allow(&self, list: &[(&str, bool, bool)]) -> Scope {
            save_settings(
                &self.s,
                &AgentSettings {
                    enabled: true,
                    addresses: list.iter().map(|(e, d, s)| AgentAddress { email: e.to_string(), drafts: *d, send: *s }).collect(),
                },
            )
            .unwrap();
            Scope::load(&self.s).unwrap()
        }

        fn support(&self) -> Scope {
            self.allow(&[("martijn@webwinkel.test", false, false), ("updates@webwinkel.test", false, false)])
        }
    }

    fn subjects(list: &[AgentSummary]) -> Vec<String> {
        let mut s: Vec<String> = list.iter().map(|m| m.subject.clone()).collect();
        s.sort();
        s
    }

    fn code(e: VemError) -> String {
        e.code
    }

    #[test]
    fn off_until_switched_on_with_an_address() {
        let w = world();
        assert_eq!(code(Scope::load(&w.s).unwrap_err()), "VEM-AGENT-OFF-01");
        save_settings(&w.s, &AgentSettings { enabled: true, addresses: vec![] }).unwrap();
        assert_eq!(code(Scope::load(&w.s).unwrap_err()), "VEM-AGENT-OFF-01");
        w.support();
        let mut s = settings(&w.s).unwrap();
        s.enabled = false;
        save_settings(&w.s, &s).unwrap();
        assert_eq!(code(Scope::load(&w.s).unwrap_err()), "VEM-AGENT-OFF-01", "the switch alone shuts it");
    }

    #[test]
    fn only_known_addresses_can_be_listed() {
        let w = world();
        let bad = AgentSettings { enabled: true, addresses: vec![AgentAddress { email: "iemand@webwinkel.test".into(), ..Default::default() }] };
        assert_eq!(code(save_settings(&w.s, &bad).unwrap_err()), "VEM-AGENT-SET-01");
        let local = AgentSettings { enabled: true, addresses: vec![AgentAddress { email: "".into(), ..Default::default() }] };
        assert!(save_settings(&w.s, &local).is_err());
        let ok = AgentSettings {
            enabled: true,
            addresses: vec![
                AgentAddress { email: " Martijn@webwinkel.test ".into(), drafts: false, send: true },
                AgentAddress { email: "martijn@webwinkel.test".into(), drafts: false, send: false },
            ],
        };
        let saved = save_settings(&w.s, &ok).unwrap();
        assert_eq!(saved.addresses, [AgentAddress { email: "martijn@webwinkel.test".into(), drafts: true, send: true }], "lower case, once, Versturen brings Concepten");
        let known: Vec<String> = known_addresses(&w.s).unwrap().into_iter().map(|k| k.email).collect();
        assert_eq!(known, ["martijn@mardax.tech", "martijn@webwinkel.test", "updates@webwinkel.test", "oma@solcon.nl"]);
    }

    #[test]
    fn the_filter_lets_through_only_the_listed_addresses() {
        let w = world();
        w.seed();
        let scope = w.support();
        let all = search(&w.s, &scope, &SearchRequest { limit: 50, ..Default::default() }).unwrap();
        assert_eq!(
            subjects(&all),
            ["aan-support", "archief-support", "bcc-updates", "cc-support", "verstuurd-support"],
            "To, Cc, Delivered-To and sent, in any folder; not private, not look-alikes, not another mailbox, not hidden"
        );
        let one = search(&w.s, &scope, &SearchRequest { address: Some("updates@webwinkel.test".into()), ..Default::default() }).unwrap();
        assert_eq!(subjects(&one), ["archief-support", "bcc-updates"]);
        let sent = search(&w.s, &scope, &SearchRequest { folder: Some("sent".into()), ..Default::default() }).unwrap();
        assert_eq!(subjects(&sent), ["verstuurd-support"]);
        let named = search(&w.s, &scope, &SearchRequest { folder: Some("archief/2026".into()), ..Default::default() }).unwrap();
        assert_eq!(subjects(&named), ["archief-support"]);
        let words = search(&w.s, &scope, &SearchRequest { query: Some("tekst".into()), ..Default::default() }).unwrap();
        assert_eq!(words.len(), 5, "full-text search stays inside the scope");
        let private_words = search(&w.s, &scope, &SearchRequest { query: Some("prive".into()), ..Default::default() }).unwrap();
        assert!(private_words.is_empty());
        let asked = search(&w.s, &scope, &SearchRequest { address: Some("martijn@mardax.tech".into()), ..Default::default() });
        assert_eq!(code(asked.unwrap_err()), "VEM-AGENT-DENY-01", "asking for another address is refused");
        let page = search(&w.s, &scope, &SearchRequest { limit: 2, offset: 4, ..Default::default() }).unwrap();
        assert_eq!(page.len(), 1);
        let unread = search(&w.s, &scope, &SearchRequest { unread_only: true, limit: 500, ..Default::default() }).unwrap();
        assert_eq!(unread.len(), 5, "a limit over 50 is cut, not refused");
    }

    #[test]
    fn a_message_outside_answers_as_one_that_does_not_exist() {
        let w = world();
        w.seed();
        let scope = w.support();
        let private = search(&w.s, &w.allow(&[("martijn@mardax.tech", false, false)]), &SearchRequest::default()).unwrap();
        let private_id = private.iter().find(|m| m.subject == "prive").unwrap().id.clone();
        let scope_now = w.support();
        let _ = scope;
        for key in [private_id.as_str(), "999999", "niets", "-1"] {
            assert_eq!(code(read_message(&w.s, &scope_now, key).unwrap_err()), "VEM-AGENT-FIND-01", "{key}");
            assert_eq!(code(attachment(&w.s, &scope_now, key, 0).unwrap_err()), "VEM-AGENT-FIND-01");
            assert_eq!(code(read_thread(&w.s, &scope_now, key).unwrap_err()), "VEM-AGENT-FIND-01");
        }
        let id = search(&w.s, &scope_now, &SearchRequest { query: Some("aan-support".into()), ..Default::default() }).unwrap()[0].id.clone();
        let m = read_message(&w.s, &scope_now, &id).unwrap();
        assert_eq!(m.text.as_deref().map(str::trim), Some("Tekst van aan-support"));
        assert!(m.body_downloaded && !m.is_draft);
        assert_eq!(m.summary.folder_role.as_deref(), Some("inbox"));
    }

    #[test]
    fn a_thread_shows_only_its_messages_in_scope() {
        let w = world();
        let scope = w.support();
        let first = w.put(&w.acc, w.inbox, "From: klant@bedrijf.nl\r\nTo: martijn@webwinkel.test", "vraag");
        w.put(&w.acc, w.inbox, "From: klant@bedrijf.nl\r\nTo: martijn@mardax.tech\r\nIn-Reply-To: <vraag@t>\r\nReferences: <vraag@t>", "ook-prive");
        w.put(&w.acc, w.sent, "From: martijn@webwinkel.test\r\nTo: klant@bedrijf.nl\r\nIn-Reply-To: <vraag@t>\r\nReferences: <vraag@t>", "antwoord");
        w.put(&w.acc, w.inbox, "From: klant@bedrijf.nl\r\nTo: martijn@webwinkel.test", "los");
        let t = read_thread(&w.s, &scope, &message_key(first)).unwrap();
        assert_eq!(t.iter().map(|m| m.subject.as_str()).collect::<Vec<_>>(), ["vraag", "antwoord"]);
    }

    #[test]
    fn drafts_only_from_a_listed_address_with_permission() {
        let w = world();
        w.seed();
        let scope = w.allow(&[("martijn@webwinkel.test", false, false), ("updates@webwinkel.test", true, false)]);
        let req = |from: &str| DraftRequest { from: from.into(), to: vec!["Klant <klant@bedrijf.nl>".into()], subject: "Hoi".into(), body: "Tekst".into(), ..Default::default() };
        assert_eq!(code(create_draft(&w.s, &scope, &req("martijn@mardax.tech"), "Op deze computer").unwrap_err()), "VEM-AGENT-DENY-01");
        assert_eq!(code(create_draft(&w.s, &scope, &req("martijn@webwinkel.test"), "Op deze computer").unwrap_err()), "VEM-AGENT-DENY-01");
        let bad = DraftRequest { to: vec!["geen adres".into()], ..req("updates@webwinkel.test") };
        assert_eq!(code(create_draft(&w.s, &scope, &bad, "Op deze computer").unwrap_err()), "VEM-SMTP-CMD-01");
        let d = create_draft(&w.s, &scope, &req("updates@webwinkel.test"), "Op deze computer").unwrap();
        let m = read_message(&w.s, &scope, &d.id).unwrap();
        assert!(m.is_draft);
        assert_eq!(m.summary.from.email, "updates@webwinkel.test");
        assert_eq!(m.summary.folder_role.as_deref(), Some("drafts"));
        let stored = w.s.message(d.id.parse().unwrap()).unwrap().draft.unwrap();
        assert_eq!(stored.from_address.as_deref(), Some("updates@webwinkel.test"));
        assert!(stored.attachments.is_empty() && stored.bcc.is_empty());
        assert_eq!(change_seq(&w.s).unwrap(), 1);
    }

    #[test]
    fn a_reply_takes_the_thread_and_the_sender() {
        let w = world();
        let scope = w.allow(&[("martijn@webwinkel.test", true, false)]);
        let q = w.put(&w.acc, w.inbox, "From: Klant <klant@bedrijf.nl>\r\nReply-To: hulp@bedrijf.nl\r\nTo: martijn@webwinkel.test", "Storing");
        let req = DraftRequest { from: "martijn@webwinkel.test".into(), body: "Opgelost".into(), reply_to_id: Some(message_key(q)), ..Default::default() };
        let d = create_draft(&w.s, &scope, &req, "Op deze computer").unwrap();
        assert_eq!(d.subject, "Re: Storing");
        assert_eq!(d.to.iter().map(|a| a.email.as_str()).collect::<Vec<_>>(), ["hulp@bedrijf.nl"]);
        let stored = w.s.message(d.id.parse().unwrap()).unwrap().draft.unwrap();
        assert_eq!(stored.in_reply_to.as_deref(), Some("Storing@t"));
        assert_eq!(stored.from_address.as_deref(), Some("martijn@webwinkel.test"));
        let private = w.put(&w.acc, w.inbox, "From: vriend@x.nl\r\nTo: martijn@mardax.tech", "geheim");
        let sneaky = DraftRequest { reply_to_id: Some(message_key(private)), ..req };
        assert_eq!(code(create_draft(&w.s, &scope, &sneaky, "Op deze computer").unwrap_err()), "VEM-AGENT-FIND-01");
    }

    #[test]
    fn sending_only_its_own_drafts_with_permission_and_held_for_the_app() {
        let w = world();
        let only_drafts = w.allow(&[("martijn@webwinkel.test", true, false)]);
        let req = DraftRequest { from: "martijn@webwinkel.test".into(), to: vec!["klant@bedrijf.nl".into()], subject: "Antwoord".into(), body: "x".into(), ..Default::default() };
        let d = create_draft(&w.s, &only_drafts, &req, "Op deze computer").unwrap();
        assert_eq!(code(send_draft(&w.s, &only_drafts, &d.id).unwrap_err()), "VEM-AGENT-DENY-01");

        // A draft written in the app itself, from a listed address: not the agent's to send.
        let drafts = w.s.folder_by_role(&w.acc, FolderRole::Drafts).unwrap().unwrap();
        let app_draft = Draft { account_id: w.acc.clone(), to: vec![Addr::new(None, "klant@bedrijf.nl")], subject: "Van Martijn".into(), from_address: Some("martijn@webwinkel.test".into()), ..Default::default() };
        let raw = compose::build(&app_draft, &Addr::new(None, "martijn@webwinkel.test"), now()).unwrap().raw;
        let app_id = w.s.save_draft(&app_draft, drafts, &raw).unwrap();

        let scope = w.allow(&[("martijn@webwinkel.test", true, true)]);
        assert_eq!(code(send_draft(&w.s, &scope, &message_key(app_id)).unwrap_err()), "VEM-AGENT-DENY-01");
        let empty = create_draft(&w.s, &scope, &DraftRequest { to: vec![], ..req.clone() }, "Op deze computer").unwrap();
        assert_eq!(code(send_draft(&w.s, &scope, &empty.id).unwrap_err()), "VEM-SMTP-CMD-01");

        let sent = send_draft(&w.s, &scope, &d.id).unwrap();
        assert_eq!(sent.to, ["klant@bedrijf.nl"]);
        assert!(w.s.message(d.id.parse().unwrap()).is_err(), "the draft became the message in Postvak UIT");
        assert_eq!(code(send_draft(&w.s, &scope, &d.id).unwrap_err()), "VEM-AGENT-FIND-01", "and cannot go twice");
        assert!(w.s.take_due(now() + 3600).unwrap().is_none(), "held until the app sees it");

        let released = release_sends(&w.s, 10).unwrap();
        assert_eq!(released, [sent]);
        assert!(release_sends(&w.s, 10).unwrap().is_empty());
        assert!(w.s.take_due(now()).unwrap().is_none(), "the undo time runs first");
        assert!(w.s.take_due(now() + 11).unwrap().is_some());

        // A held send that Martijn cancelled before the app picked it up is dropped quietly.
        let d2 = create_draft(&w.s, &scope, &req, "Op deze computer").unwrap();
        let s2 = send_draft(&w.s, &scope, &d2.id).unwrap();
        w.s.cancel_send(&s2.outbox_id).unwrap();
        assert!(release_sends(&w.s, 10).unwrap().is_empty());
    }

    /// An own domain at iCloud that is not yet under "Andere adressen": its addresses are found
    /// in the mail, the sure ones first; co-receivers seen once or twice and known addresses are not.
    #[test]
    fn addresses_in_the_mail_are_found() {
        let (_dir, s) = store();
        let a = s.add_account("Martijn", "jan.voorbeeld@icloud.com", AccountKind::Imap, None).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let sent = s.upsert_folder(&a.id, "Sent Messages", Some("/"), Some(FolderRole::Sent), true).unwrap();
        let w = World { _dir: tempfile::tempdir().unwrap(), s, acc: a.id.clone(), inbox, sent, archive: inbox, other_inbox: inbox };
        for n in 0..4 {
            w.put(&w.acc, inbox, "From: klant@bedrijf.nl\r\nTo: Martijn <Martijn@webwinkel.test>", &format!("vraag{n}"));
        }
        w.put(&w.acc, inbox, "From: x@y.nl\r\nTo: jan.voorbeeld@icloud.com, collega@bedrijf.nl", "samen");
        w.put(&w.acc, inbox, "Delivered-To: updates@webwinkel.test\r\nFrom: bot@github.com\r\nTo: lijst@club.nl", "melding");
        w.put(&w.acc, sent, "From: martijn@mardax.tech\r\nTo: vriend@x.nl", "verstuurd");
        let found: Vec<(String, u32)> = found_addresses(&w.s).unwrap().into_iter().map(|f| (f.email, f.messages)).collect();
        assert_eq!(
            found,
            [("martijn@mardax.tech".to_string(), 1), ("updates@webwinkel.test".to_string(), 1), ("martijn@webwinkel.test".to_string(), 4)],
            "sure signs first; collega and lijst seen once, the main address known"
        );
        w.s.set_account_addresses(&w.acc, &["martijn@webwinkel.test".into()]).unwrap();
        assert!(found_addresses(&w.s).unwrap().iter().all(|f| f.email != "martijn@webwinkel.test"), "added: no longer offered");
        assert!(known_addresses(&w.s).unwrap().iter().any(|k| k.email == "martijn@webwinkel.test"), "and now in the list for the agent");
    }

    #[test]
    fn calls_are_kept_newest_first_and_capped() {
        let w = world();
        for n in 0..60 {
            record(&w.s, "read_message", Some(&n.to_string()), Some("Onderwerp"), None);
        }
        record(&w.s, "send_draft", None, None, Some(&VemError::new(Code::AgentDeny01)));
        let list = actions(&w.s).unwrap();
        assert_eq!(list.len(), 50);
        assert_eq!(list[0].tool, "send_draft");
        assert_eq!(list[0].error.as_deref(), Some("VEM-AGENT-DENY-01"));
        assert_eq!(list[1].message_id.as_deref(), Some("59"));
    }
}
