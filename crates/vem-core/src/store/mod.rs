//! The local store: one SQLite index (with FTS5 search) plus every message as an `.eml` file.
//!
//! Passwords and tokens never go in here (CLAUDE.md, Secrets); they live in `secrets`.

mod accounts;
mod backup;
pub mod contacts;
pub mod folders;
pub mod kv;
pub mod lan;
pub mod lists;
pub mod messages;
mod outbox;
mod search;
pub(crate) mod tags;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use crate::error::{Code, Result, VemError};

pub use messages::{AddressFields, NewMessage, StoredMessage};
pub use outbox::OutboxRow;
pub use search::fts_query;

/// 2 (19 November 2026): `accounts.addresses_json` and `messages.delivered_to` (decision 32).
/// 3 (30 November 2026): the `lists` table and `messages.list_id`, `list_checked` (decision 39).
const SCHEMA_VERSION: i64 = 3;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    email TEXT NOT NULL,
    kind TEXT NOT NULL,
    settings_json TEXT,
    signature TEXT,
    quota_used_kb INTEGER,
    quota_limit_kb INTEGER,
    last_error_json TEXT,
    server_saves_sent INTEGER,
    capabilities TEXT,
    position INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    addresses_json TEXT
);
CREATE TABLE IF NOT EXISTS folders (
    id INTEGER PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    delimiter TEXT,
    role TEXT,
    uidvalidity INTEGER,
    uidnext INTEGER,
    highest_modseq INTEGER,
    selectable INTEGER NOT NULL DEFAULT 1,
    keywords_ok INTEGER NOT NULL DEFAULT 0,
    server_total INTEGER,
    incomplete INTEGER NOT NULL DEFAULT 0,
    UNIQUE(account_id, name)
);
CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
    uid INTEGER,
    message_id_hdr TEXT,
    in_reply_to TEXT,
    references_json TEXT,
    subject TEXT NOT NULL DEFAULT '',
    from_name TEXT,
    from_email TEXT NOT NULL DEFAULT '',
    to_json TEXT NOT NULL DEFAULT '[]',
    cc_json TEXT NOT NULL DEFAULT '[]',
    date INTEGER NOT NULL DEFAULT 0,
    preview TEXT NOT NULL DEFAULT '',
    unread INTEGER NOT NULL DEFAULT 1,
    important INTEGER NOT NULL DEFAULT 0,
    has_attachments INTEGER NOT NULL DEFAULT 0,
    size INTEGER NOT NULL DEFAULT 0,
    eml_path TEXT,
    has_body INTEGER NOT NULL DEFAULT 0,
    is_draft INTEGER NOT NULL DEFAULT 0,
    draft_json TEXT,
    hidden INTEGER NOT NULL DEFAULT 0,
    remote_images_ok INTEGER NOT NULL DEFAULT 0,
    delivered_to TEXT,
    list_id INTEGER,
    list_checked INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX IF NOT EXISTS messages_folder_uid ON messages(folder_id, uid) WHERE uid IS NOT NULL;
CREATE INDEX IF NOT EXISTS messages_folder_date ON messages(folder_id, hidden, date DESC, id DESC);
CREATE INDEX IF NOT EXISTS messages_account_date ON messages(account_id, hidden, date DESC, id DESC);
CREATE INDEX IF NOT EXISTS messages_date ON messages(hidden, date DESC, id DESC);
CREATE INDEX IF NOT EXISTS messages_from ON messages(from_email);
CREATE INDEX IF NOT EXISTS messages_nobody ON messages(has_body, date DESC) WHERE has_body = 0;
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    subject, addrs, body, attach,
    content='', contentless_delete=1,
    tokenize='unicode61 remove_diacritics 2',
    prefix='2 3'
);
CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    color TEXT NOT NULL,
    keyword TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS message_tags (
    message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, tag_id)
);
CREATE INDEX IF NOT EXISTS message_tags_tag ON message_tags(tag_id);
CREATE TABLE IF NOT EXISTS contacts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    emails_json TEXT NOT NULL,
    phone TEXT,
    note TEXT,
    changed_at INTEGER NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS contact_emails (
    email TEXT NOT NULL COLLATE NOCASE,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    PRIMARY KEY (email, contact_id)
);
CREATE TABLE IF NOT EXISTS outbox (
    id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    draft_json TEXT NOT NULL,
    subject TEXT NOT NULL,
    send_at INTEGER NOT NULL,
    state TEXT NOT NULL,
    error_json TEXT,
    attempts INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS pending_ops (
    id INTEGER PRIMARY KEY,
    account_id TEXT NOT NULL,
    op_json TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS undo (
    token TEXT PRIMARY KEY,
    json TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS originals (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    imported_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS lan_accounts (
    pc_account TEXT PRIMARY KEY,
    account_id TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS lan_messages (
    pc_account TEXT NOT NULL,
    pc_id INTEGER NOT NULL,
    message_id INTEGER,
    folder TEXT NOT NULL,
    unread INTEGER NOT NULL,
    important INTEGER NOT NULL,
    PRIMARY KEY (pc_account, pc_id)
);
CREATE TABLE IF NOT EXISTS kv (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS lists (
    id INTEGER PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    name TEXT NOT NULL DEFAULT '',
    sender TEXT NOT NULL DEFAULT '',
    sender_name TEXT,
    unsub_web TEXT,
    unsub_mailto TEXT,
    one_click_by TEXT,
    newest INTEGER NOT NULL DEFAULT 0,
    place TEXT NOT NULL DEFAULT 'inbox',
    muted INTEGER NOT NULL DEFAULT 0,
    delete_new INTEGER NOT NULL DEFAULT 0,
    delete_after_id INTEGER NOT NULL DEFAULT 0,
    unsubscribed_at INTEGER,
    UNIQUE (account_id, key)
);
"#;

/// Indexes on columns that an older index only has after `add_missing_columns`.
const LATE_INDEXES: &str = "CREATE INDEX IF NOT EXISTS messages_list ON messages(list_id) WHERE list_id IS NOT NULL;
    CREATE INDEX IF NOT EXISTS messages_list_unchecked ON messages(id) WHERE list_checked = 0;";

pub struct Store {
    conn: Mutex<Connection>,
    root: PathBuf,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("root", &self.root).finish()
    }
}

impl Store {
    /// Open (or create) the store in `root`, the app's data folder.
    pub fn open(root: &Path) -> Result<Store> {
        std::fs::create_dir_all(root.join("mail"))?;
        let conn = Connection::open(root.join("index.sqlite"))
            .map_err(|e| VemError::new(Code::StoreRead01).with_detail(e.to_string()))?;
        // A damaged index would otherwise fail later with a confusing message, or serve wrong
        // data. Catch it here: the app shows a clear error, and the user re-syncs (mailbox) or
        // re-imports (local). Mail itself is the .eml files, not this index.
        check_not_corrupt(&conn)?;
        Self::init(conn, root.to_path_buf())
    }

    /// An in-memory index with files under `root`; for tests.
    pub fn open_in_memory(root: &Path) -> Result<Store> {
        std::fs::create_dir_all(root.join("mail"))?;
        let conn = Connection::open_in_memory()?;
        Self::init(conn, root.to_path_buf())
    }

    fn init(conn: Connection, root: PathBuf) -> Result<Store> {
        // On Android the app and its background service (decision 24) are two processes on one
        // index; a write of the other waits briefly instead of failing as "database is locked".
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
             PRAGMA temp_store=MEMORY; PRAGMA cache_size=-32000;",
        )?;
        conn.execute_batch(SCHEMA)?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        add_missing_columns(&conn)?;
        conn.execute_batch(LATE_INDEXES)?;
        if version < SCHEMA_VERSION {
            conn.execute_batch(&format!("PRAGMA user_version={SCHEMA_VERSION}"))?;
        }
        Ok(Store { conn: Mutex::new(conn), root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Where message files live.
    pub fn mail_dir(&self) -> PathBuf {
        self.root.join("mail")
    }

    pub fn originals_dir(&self) -> PathBuf {
        self.root.join("originals")
    }
}

/// Columns added after the first version. `CREATE TABLE IF NOT EXISTS` leaves an older index's
/// tables as they were, so each new column is added when it is not there yet.
const ADDED_COLUMNS: [(&str, &str, &str); 5] = [
    ("folders", "incomplete", "INTEGER NOT NULL DEFAULT 0"),
    ("accounts", "addresses_json", "TEXT"),
    ("messages", "delivered_to", "TEXT"),
    ("messages", "list_id", "INTEGER"),
    ("messages", "list_checked", "INTEGER NOT NULL DEFAULT 0"),
];

fn add_missing_columns(conn: &Connection) -> Result<()> {
    for (table, column, kind) in ADDED_COLUMNS {
        let present: bool = conn
            .prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"))?
            .exists([column])?;
        if !present {
            conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))?;
        }
    }
    Ok(())
}

/// `PRAGMA quick_check` on a freshly opened index. A file that is not a database at all fails
/// the query itself; a damaged one returns rows other than "ok". Both become VEM-STORE-READ-01,
/// with SQLite's own words as detail (no mail content: quick_check names pages and tables only).
fn check_not_corrupt(conn: &Connection) -> Result<()> {
    let damaged = |detail: String| VemError::new(Code::StoreRead01).with_detail(detail);
    let mut stmt = conn.prepare("PRAGMA quick_check").map_err(|e| damaged(e.to_string()))?;
    let rows: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| damaged(e.to_string()))?
        .collect::<std::result::Result<_, _>>()
        .map_err(|e| damaged(e.to_string()))?;
    if rows.len() == 1 && rows[0] == "ok" {
        Ok(())
    } else {
        Err(damaged(rows.join("; ")))
    }
}

pub(crate) fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into())
}

pub(crate) fn from_json<T: serde::de::DeserializeOwned + Default>(s: Option<String>) -> T {
    s.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub(crate) fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;

    pub fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory(dir.path()).unwrap();
        (dir, store)
    }
}

#[cfg(test)]
mod tests {
    use super::{Connection, SCHEMA, SCHEMA_VERSION, Store};

    /// An index from before 19 November 2026 (schema 1) gets the new columns on opening and
    /// keeps its rows.
    #[test]
    fn an_older_index_gets_the_new_columns() {
        let dir = tempfile::tempdir().unwrap();
        {
            let db = Connection::open(dir.path().join("index.sqlite")).unwrap();
            let old = SCHEMA.replace(",
    addresses_json TEXT", "").replace(",
    delivered_to TEXT,
    list_id INTEGER,
    list_checked INTEGER NOT NULL DEFAULT 0", "").replace("    incomplete INTEGER NOT NULL DEFAULT 0,\n", "");
            assert!(!old.contains("incomplete"));
            assert!(!old.contains("delivered_to") && !old.contains("list_checked"));
            db.execute_batch(&old).unwrap();
            db.execute_batch("PRAGMA user_version=1;
                INSERT INTO accounts (id, display_name, email, kind, created_at) VALUES ('a', 'Ria', 'ria@icloud.com', 'imap', 0);
                INSERT INTO folders (id, account_id, name, uidvalidity) VALUES (1, 'a', 'INBOX', 7);").unwrap();
        }
        let s = Store::open(dir.path()).unwrap();
        assert_eq!(s.account("a").unwrap().addresses, Vec::<String>::new());
        assert!(s.folder(1).unwrap().sync.fetched(), "a folder that was in is not fetched again");
        s.set_account_addresses("a", &["info@familie.nl".into()]).unwrap();
        assert_eq!(s.account("a").unwrap().addresses, ["info@familie.nl"]);
        let v: i64 = s.db().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, SCHEMA_VERSION);
    }

    #[test]
    fn opens_on_disk_twice() {
        let dir = tempfile::tempdir().unwrap();
        drop(super::Store::open(dir.path()).unwrap());
        let s = super::Store::open(dir.path()).unwrap();
        let v: i64 = s.db().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, super::SCHEMA_VERSION);
    }

    /// An index overwritten with junk (a bad disk, a half-copied backup) is refused with
    /// VEM-STORE-READ-01 instead of being "repaired" into an empty store that hides the mail.
    #[test]
    fn a_garbage_index_is_refused_with_a_clear_code() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("index.sqlite"), vec![0x5Au8; 64 * 1024]).unwrap();
        let err = super::Store::open(dir.path()).unwrap_err();
        assert_eq!(err.code(), Some(crate::error::Code::StoreRead01));
        // The damaged file is left as it was, so it can still be sent to Martijn or recovered.
        assert_eq!(std::fs::read(dir.path().join("index.sqlite")).unwrap(), vec![0x5Au8; 64 * 1024]);
    }

    /// A real index whose pages were partly overwritten after it was written.
    #[test]
    fn a_damaged_index_page_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        {
            let s = super::Store::open(dir.path()).unwrap();
            let db = s.db();
            db.execute_batch("PRAGMA journal_mode=DELETE; CREATE TABLE filler(x TEXT);").unwrap();
            for i in 0..2000 {
                db.execute("INSERT INTO filler VALUES (?1)", [format!("rij {i} {}", "x".repeat(200))]).unwrap();
            }
        }
        let path = dir.path().join("index.sqlite");
        let mut bytes = std::fs::read(&path).unwrap();
        assert!(bytes.len() > 40 * 4096, "index too small to damage: {}", bytes.len());
        // Keep the 100-byte header so SQLite still opens it; trample pages further in.
        for b in &mut bytes[8 * 4096..32 * 4096] {
            *b = 0xFF;
        }
        std::fs::write(&path, &bytes).unwrap();
        let err = super::Store::open(dir.path()).unwrap_err();
        assert_eq!(err.code(), Some(crate::error::Code::StoreRead01));
    }
}
