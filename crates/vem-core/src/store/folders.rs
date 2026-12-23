use rusqlite::{OptionalExtension, params};

use super::Store;
use super::lists::{NOT_MUTED, NOT_SET_APART};
use crate::error::{Code, Result, VemError};
use crate::model::{Folder, FolderRole};

/// SQL, true for a row of `folders` that holds mail without a place on the server yet, or that a
/// queued step still has to make there. The step is `imap::ops::Op::Create`, kept as
/// `{"op":"create","folder":<id>}`; `ops.rs` has a test that holds the two together.
const WAITS_FOR_SERVER: &str = "(EXISTS (SELECT 1 FROM messages m WHERE m.folder_id = folders.id AND m.uid IS NULL)
      OR EXISTS (SELECT 1 FROM pending_ops p WHERE p.account_id = folders.account_id
                 AND json_extract(p.op_json, '$.op') = 'create'
                 AND json_extract(p.op_json, '$.folder') = folders.id))";

/// What sync remembers about a folder on the server (docs/sync.md, Identity).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderSync {
    pub uidvalidity: Option<u32>,
    pub uidnext: Option<u32>,
    pub highest_modseq: Option<u64>,
    /// A first fetch started and is not complete: its messages go with `uidvalidity`, but more
    /// are to come.
    pub incomplete: bool,
}

impl FolderSync {
    /// Whether everything on the server has been here once.
    pub fn fetched(&self) -> bool {
        self.uidvalidity.is_some() && !self.incomplete
    }
}

#[derive(Debug, Clone)]
pub struct FolderInfo {
    pub id: i64,
    pub account_id: String,
    pub name: String,
    pub delimiter: Option<String>,
    pub role: Option<FolderRole>,
    pub sync: FolderSync,
    pub keywords_ok: bool,
}

pub fn folder_key(id: i64) -> String {
    id.to_string()
}

pub fn parse_folder_key(key: &str) -> Result<i64> {
    key.parse().map_err(|_| VemError::new(Code::StoreRead01).with_detail("folder"))
}

impl Store {
    /// Add a folder or update its name details; returns its id. The role is set only when given,
    /// so a role found once is not lost when a later LIST lacks the flag.
    pub fn upsert_folder(
        &self,
        account_id: &str,
        name: &str,
        delimiter: Option<&str>,
        role: Option<FolderRole>,
        selectable: bool,
    ) -> Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO folders (account_id, name, delimiter, role, selectable)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(account_id, name) DO UPDATE SET
                delimiter = excluded.delimiter,
                role = COALESCE(excluded.role, folders.role),
                selectable = excluded.selectable",
            params![account_id, name, delimiter, role.map(FolderRole::as_str), selectable as i64],
        )?;
        let id = db.query_row(
            "SELECT id FROM folders WHERE account_id = ?1 AND name = ?2",
            params![account_id, name],
            |r| r.get(0),
        )?;
        Ok(id)
    }

    /// A folder made here that the server does not have yet (an import into the mailbox),
    /// together with the queued step that will make it there. Both in one go, so a sync running
    /// at the same moment either does not see the folder yet or sees that it is still to be made
    /// and leaves it alone (`remove_folders_except`). `op` gets the folder's id.
    pub fn upsert_folder_to_create<T: serde::Serialize>(
        &self,
        account_id: &str,
        name: &str,
        delimiter: Option<&str>,
        op: impl FnOnce(i64) -> T,
    ) -> Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO folders (account_id, name, delimiter, role, selectable)
             VALUES (?1, ?2, ?3, NULL, 1)
             ON CONFLICT(account_id, name) DO UPDATE SET delimiter = excluded.delimiter, selectable = 1",
            params![account_id, name, delimiter],
        )?;
        let id: i64 = db.query_row(
            "SELECT id FROM folders WHERE account_id = ?1 AND name = ?2",
            params![account_id, name],
            |r| r.get(0),
        )?;
        db.execute(
            "INSERT INTO pending_ops (account_id, op_json, created_at) VALUES (?1, ?2, ?3)",
            params![account_id, super::json(&op(id)), crate::model::now()],
        )?;
        Ok(id)
    }

    /// Whether a folder holds something the server does not have yet: mail that only exists here
    /// (a sent copy, a draft, imported mail waiting to go up), or the folder itself, still to be
    /// made there. Such a folder is not on the server's list and must not be taken for one that
    /// was removed there.
    pub fn folder_waits_for_server(&self, id: i64) -> Result<bool> {
        let waits: i64 =
            self.db().query_row(&format!("SELECT {WAITS_FOR_SERVER} FROM folders WHERE id = ?1"), [id], |r| r.get(0))?;
        Ok(waits != 0)
    }

    /// Every folder with its counts. Postvak IN does not count the newsletters set apart, and
    /// no folder counts the unread mail of a muted one (decision 39).
    pub fn folders(&self, account_id: Option<&str>) -> Result<Vec<Folder>> {
        let db = self.db();
        let mut st = db.prepare(&format!(
            "SELECT f.id, f.account_id, f.name, f.delimiter, f.role,
                    COALESCE(SUM(CASE WHEN m.unread = 1 AND m.hidden = 0 AND {NOT_MUTED} AND {SHOWN} THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN m.hidden = 0 AND {SHOWN} THEN 1 ELSE 0 END), 0),
                    (f.uidvalidity IS NOT NULL AND f.incomplete = 0) OR a.kind = 'local'
             FROM folders f
             JOIN accounts a ON a.id = f.account_id
             LEFT JOIN messages m ON m.folder_id = f.id
             WHERE f.selectable = 1 AND (?1 IS NULL OR f.account_id = ?1)
             GROUP BY f.id
             ORDER BY a.position,
                CASE f.role WHEN 'inbox' THEN 0 WHEN 'drafts' THEN 1 WHEN 'sent' THEN 2
                    WHEN 'outbox' THEN 3 WHEN 'archive' THEN 4 WHEN 'junk' THEN 5 WHEN 'trash' THEN 6
                    ELSE 7 END,
                f.name COLLATE NOCASE",
            SHOWN = format_args!("(f.role IS NOT 'inbox' OR {NOT_SET_APART})"),
        ))?;
        let rows = st
            .query_map(params![account_id], |r| {
                let name: String = r.get(2)?;
                let delim: Option<String> = r.get(3)?;
                let role: Option<String> = r.get(4)?;
                let shown = crate::imap::utf7::decode(&name);
                let path = match delim.as_deref().filter(|d| !d.is_empty()) {
                    Some(d) => shown.split(d).map(str::to_string).collect(),
                    None => vec![shown],
                };
                Ok(Folder {
                    id: folder_key(r.get(0)?),
                    account_id: r.get(1)?,
                    name,
                    role: role.as_deref().and_then(FolderRole::parse),
                    unread: r.get::<_, i64>(5)? as u32,
                    total: r.get::<_, i64>(6)? as u32,
                    path,
                    synced: r.get::<_, bool>(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn folder(&self, id: i64) -> Result<FolderInfo> {
        self.db()
            .query_row(
                "SELECT id, account_id, name, delimiter, role, uidvalidity, uidnext, highest_modseq, keywords_ok, incomplete
                 FROM folders WHERE id = ?1",
                [id],
                |r| {
                    let role: Option<String> = r.get(4)?;
                    Ok(FolderInfo {
                        id: r.get(0)?,
                        account_id: r.get(1)?,
                        name: r.get(2)?,
                        delimiter: r.get(3)?,
                        role: role.as_deref().and_then(FolderRole::parse),
                        sync: FolderSync {
                            uidvalidity: r.get::<_, Option<i64>>(5)?.map(|v| v as u32),
                            uidnext: r.get::<_, Option<i64>>(6)?.map(|v| v as u32),
                            highest_modseq: r.get::<_, Option<i64>>(7)?.map(|v| v as u64),
                            incomplete: r.get::<_, i64>(9)? != 0,
                        },
                        keywords_ok: r.get::<_, i64>(8)? != 0,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| VemError::new(Code::StoreRead01).with_detail("folder"))
    }

    pub fn folder_infos(&self, account_id: &str) -> Result<Vec<FolderInfo>> {
        let ids: Vec<i64> = {
            let db = self.db();
            let mut st = db.prepare("SELECT id FROM folders WHERE account_id = ?1 AND selectable = 1")?;
            st.query_map([account_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
        };
        ids.into_iter().map(|id| self.folder(id)).collect()
    }

    /// Unread messages in the Postvak IN of every real mailbox: the number on the taskbar icon.
    pub fn inbox_unread(&self) -> Result<u32> {
        let n: i64 = self.db().query_row(
            &format!("SELECT COUNT(*) FROM messages m
             JOIN folders f ON f.id = m.folder_id
             JOIN accounts a ON a.id = f.account_id
             WHERE f.role = 'inbox' AND a.kind != 'local' AND m.unread = 1 AND m.hidden = 0 AND {NOT_SET_APART}"),
            [],
            |r| r.get(0),
        )?;
        Ok(n as u32)
    }

    pub fn folder_by_role(&self, account_id: &str, role: FolderRole) -> Result<Option<i64>> {
        Ok(self
            .db()
            .query_row(
                "SELECT id FROM folders WHERE account_id = ?1 AND role = ?2 ORDER BY id LIMIT 1",
                params![account_id, role.as_str()],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_folder_sync(&self, id: i64, sync: &FolderSync) -> Result<()> {
        self.db().execute(
            "UPDATE folders SET uidvalidity = ?2, uidnext = ?3, highest_modseq = ?4, incomplete = ?5 WHERE id = ?1",
            params![
                id,
                sync.uidvalidity.map(i64::from),
                sync.uidnext.map(i64::from),
                sync.highest_modseq.map(|v| v as i64),
                sync.incomplete as i64
            ],
        )?;
        Ok(())
    }

    pub fn set_folder_keywords_ok(&self, id: i64, ok: bool) -> Result<()> {
        self.db().execute("UPDATE folders SET keywords_ok = ?2 WHERE id = ?1", params![id, ok as i64])?;
        Ok(())
    }

    /// Drop every cached message of a folder (UIDVALIDITY changed: docs/sync.md).
    pub fn reset_folder(&self, id: i64) -> Result<()> {
        let paths = self.eml_paths_in_folder(id)?;
        {
            let db = self.db();
            db.execute("DELETE FROM messages_fts WHERE rowid IN (SELECT id FROM messages WHERE folder_id = ?1)", [id])?;
            db.execute("DELETE FROM messages WHERE folder_id = ?1 AND uid IS NOT NULL", [id])?;
        }
        for p in paths {
            let _ = std::fs::remove_file(self.mail_dir().join(p));
        }
        Ok(())
    }

    /// Remove folders that no longer exist on the server. A folder that still waits for the
    /// server (`folder_waits_for_server`) stays: an import that was filling it at that moment
    /// lost its folder and stopped with "FOREIGN KEY constraint failed" (seen on 26 November 2026
    /// in `mailbox_import_copies_mail_with_state_into_another_mailbox`).
    pub fn remove_folders_except(&self, account_id: &str, keep: &[String]) -> Result<()> {
        let infos = self.folder_infos(account_id)?;
        for f in infos.into_iter().filter(|f| !keep.contains(&f.name)) {
            if self.folder_waits_for_server(f.id)? {
                continue;
            }
            self.reset_folder(f.id)?;
            // Asked once more in the same statement: something may have come in meanwhile.
            self.db().execute(&format!("DELETE FROM folders WHERE id = ?1 AND NOT {WAITS_FOR_SERVER}"), [f.id])?;
        }
        Ok(())
    }

    /// A folder in a local account, made on first use. `path` parts are joined with "/".
    pub fn ensure_local_folder(&self, account_id: &str, path: &[String], role: Option<FolderRole>) -> Result<i64> {
        let name = if path.is_empty() { "Postvak IN".to_string() } else { path.join("/") };
        self.upsert_folder(account_id, &name, Some("/"), role, true)
    }
}

#[cfg(test)]
mod tests {
    use crate::model::{AccountKind, FolderRole};
    use crate::store::NewMessage;
    use crate::store::folders::FolderSync;
    use crate::store::testutil::store;

    #[test]
    fn upsert_keeps_role_and_orders_inbox_first() {
        let (_d, s) = store();
        let a = s.add_account("J", "j@x.nl", AccountKind::Imap, None).unwrap();
        let zz = s.upsert_folder(&a.id, "Zaken", Some("/"), None, true).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        assert_eq!(s.upsert_folder(&a.id, "INBOX", Some("/"), None, true).unwrap(), inbox);
        s.upsert_folder(&a.id, "Werk/Facturen", Some("/"), None, true).unwrap();
        let f = s.folders(Some(&a.id)).unwrap();
        assert_eq!(f[0].role, Some(FolderRole::Inbox));
        assert_eq!(f[2].path, vec!["Zaken"]);
        assert_eq!(f[1].path, vec!["Werk", "Facturen"]);
        assert_eq!(s.folder_by_role(&a.id, FolderRole::Inbox).unwrap(), Some(inbox));
        s.remove_folders_except(&a.id, &["INBOX".into()]).unwrap();
        assert!(s.folder(zz).is_err());
    }

    #[test]
    fn a_folder_that_waits_for_the_server_is_not_taken_for_a_removed_one() {
        let (_d, s) = store();
        let a = s.add_account("J", "j@x.nl", AccountKind::Imap, None).unwrap();
        s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let on_server = ["INBOX".to_string()];

        // An import makes a folder here; the step that makes it on the server is queued with it.
        let made = s
            .upsert_folder_to_create(&a.id, "Oude mail/Familie", Some("/"), |id| serde_json::json!({ "op": "create", "folder": id }))
            .unwrap();
        assert!(s.folder_waits_for_server(made).unwrap());
        s.remove_folders_except(&a.id, &on_server).unwrap();
        assert!(s.folder(made).is_ok(), "the folder the import is filling stays");

        // The step is done and mail went in that is not on the server yet: it still stays.
        let step = s.ops::<serde_json::Value>(&a.id).unwrap().remove(0);
        s.op_done(step.id).unwrap();
        let raw = b"Subject: oud\r\n\r\nx\r\n".to_vec();
        let local = s
            .insert_message(&NewMessage { account_id: a.id.clone(), folder_id: made, raw, has_body: true, ..Default::default() })
            .unwrap();
        s.remove_folders_except(&a.id, &on_server).unwrap();
        assert!(s.message(local).is_ok(), "mail that only exists here is never dropped with its folder");

        // A folder with nothing waiting, gone from the server, goes as before.
        let gone = s.upsert_folder(&a.id, "Weg", Some("/"), None, true).unwrap();
        assert!(!s.folder_waits_for_server(gone).unwrap());
        s.remove_folders_except(&a.id, &on_server).unwrap();
        assert!(s.folder(gone).is_err());
        // Another mailbox's queued step for a folder with the same number does not count.
        let b = s.add_account("P", "p@x.nl", AccountKind::Imap, None).unwrap();
        let other = s.upsert_folder(&b.id, "Weg", Some("/"), None, true).unwrap();
        s.push_op(&a.id, &serde_json::json!({ "op": "create", "folder": other })).unwrap();
        s.remove_folders_except(&b.id, &[]).unwrap();
        assert!(s.folder(other).is_err());
    }

    #[test]
    fn a_folder_counts_as_synced_once_fetched_and_local_mail_always() {
        let (_d, s) = store();
        let a = s.add_account("J", "j@x.nl", AccountKind::Imap, None).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        assert!(!s.folders(Some(&a.id)).unwrap()[0].synced, "not fetched yet");
        s.set_folder_sync(inbox, &FolderSync { uidvalidity: Some(7), uidnext: Some(1), ..FolderSync::default() }).unwrap();
        assert!(s.folders(Some(&a.id)).unwrap()[0].synced, "fetched once, even when empty");
        let old = s.local_account("oud.pst").unwrap();
        s.ensure_local_folder(&old.id, &["Postvak IN".into()], Some(FolderRole::Inbox)).unwrap();
        assert!(s.folders(Some(&old.id)).unwrap()[0].synced, "imported mail is never fetched");
    }

    #[test]
    fn inbox_unread_counts_only_real_inboxes() {
        let (_d, s) = store();
        let a = s.add_account("J", "j@x.nl", AccountKind::Imap, None).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let other = s.upsert_folder(&a.id, "Werk", Some("/"), None, true).unwrap();
        let old = s.local_account("oud.pst").unwrap();
        let old_inbox = s.ensure_local_folder(&old.id, &["Postvak IN".into()], Some(FolderRole::Inbox)).unwrap();
        let add = |folder: i64, n: u32, unread: bool, account: &str| {
            s.insert_message(&NewMessage {
                account_id: account.to_string(),
                folder_id: folder,
                uid: Some(n),
                raw: format!("Subject: m{n}\r\n\r\nx\r\n").into_bytes(),
                has_body: true,
                unread,
                size: 10,
                ..Default::default()
            })
            .unwrap();
        };
        add(inbox, 1, true, &a.id);
        add(inbox, 2, true, &a.id);
        add(inbox, 3, false, &a.id);
        add(other, 4, true, &a.id);
        add(old_inbox, 5, true, &old.id);
        assert_eq!(s.inbox_unread().unwrap(), 2);
    }
}
