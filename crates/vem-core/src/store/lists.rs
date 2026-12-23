//! Newsletters and mailing lists in the index (decision 39, `docs/mailing-lists.md`).
//!
//! A list is one row per mailbox and list key; each message points to its list. The user's
//! choices for a list (where it shows, muted, delete new mail, unsubscribed) live in the same row,
//! on this device only.

use rusqlite::{OptionalExtension, Row, params};

use super::Store;
use crate::error::{Code, Result, VemError};
use crate::model::{ListPlace, ListsPlace, MailingList, MessageSummary, UnsubscribeWay, iso};
use crate::parse::{self, Addr, ListHeaders};

/// A message shows in Postvak IN: it belongs to no list, or to one that stays there and is not
/// muted. For queries over `messages m`.
pub(crate) const NOT_SET_APART: &str =
    "(m.list_id IS NULL OR m.list_id NOT IN (SELECT id FROM lists WHERE place != 'inbox' OR muted = 1))";

/// A message counts as unread mail: it belongs to no muted list.
pub(crate) const NOT_MUTED: &str = "(m.list_id IS NULL OR m.list_id NOT IN (SELECT id FROM lists WHERE muted = 1))";

/// The folders whose messages count as a list's mail: not Verwijderde items, Ongewenste e-mail or
/// the user's own outgoing folders.
const LIST_FOLDERS: &str =
    "m.folder_id NOT IN (SELECT id FROM folders WHERE role IN ('trash', 'junk', 'sent', 'drafts', 'outbox'))";

fn lists_folder_key(account_id: &str) -> String {
    format!("lists_folder:{account_id}")
}

/// One list as stored, with the user's choices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    pub id: i64,
    pub account_id: String,
    pub key: String,
    pub name: String,
    pub sender: String,
    pub sender_name: Option<String>,
    pub unsub_web: Option<String>,
    pub unsub_mailto: Option<String>,
    /// The server whose verdict allows the one-click request (`ListHeaders::one_click_by`).
    pub one_click_by: Option<String>,
    pub place: ListPlace,
    pub muted: bool,
    pub delete_new: bool,
    /// New mail is mail with an id above this one (set when "delete new mail" was turned on).
    pub delete_after_id: i64,
    pub unsubscribed_at: Option<i64>,
}

impl ListRow {
    /// The list's own name, else the sender's name, else its address.
    pub fn shown_name(&self) -> String {
        [Some(self.name.as_str()), self.sender_name.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .find(|n| !n.is_empty())
            .unwrap_or(self.sender.as_str())
            .to_string()
    }

    /// The best way to unsubscribe that this list offers. The one-click request only when the
    /// verdict about the sender's signature came from the mailbox's own provider (`imap_host`).
    pub fn unsubscribe_way(&self, imap_host: Option<&str>) -> Option<UnsubscribeWay> {
        let https = self.unsub_web.as_deref().is_some_and(|u| u.to_ascii_lowercase().starts_with("https://"));
        let checked = match (self.one_click_by.as_deref(), imap_host) {
            (Some(by), Some(host)) => parse::checked_by_own_provider(by, host),
            _ => false,
        };
        if checked && https {
            Some(UnsubscribeWay::OneClick)
        } else if self.unsub_mailto.is_some() {
            Some(UnsubscribeWay::Mail)
        } else if self.unsub_web.is_some() {
            Some(UnsubscribeWay::Web)
        } else {
            None
        }
    }
}

const ROW_COLS: &str = "l.id, l.account_id, l.key, l.name, l.sender, l.sender_name, l.unsub_web, l.unsub_mailto,
    l.one_click_by, l.place, l.muted, l.delete_new, l.delete_after_id, l.unsubscribed_at";

fn to_row(r: &Row<'_>) -> rusqlite::Result<ListRow> {
    Ok(ListRow {
        id: r.get(0)?,
        account_id: r.get(1)?,
        key: r.get(2)?,
        name: r.get(3)?,
        sender: r.get(4)?,
        sender_name: r.get(5)?,
        unsub_web: r.get(6)?,
        unsub_mailto: r.get(7)?,
        one_click_by: r.get(8)?,
        place: ListPlace::parse(&r.get::<_, String>(9)?),
        muted: r.get::<_, i64>(10)? != 0,
        delete_new: r.get::<_, i64>(11)? != 0,
        delete_after_id: r.get(12)?,
        unsubscribed_at: r.get(13)?,
    })
}

pub fn list_key(id: i64) -> String {
    id.to_string()
}

pub fn parse_list_key(key: &str) -> Result<i64> {
    key.parse().map_err(|_| VemError::new(Code::StoreRead01).with_detail("list"))
}

/// The bytes of a message up to and including the blank line after its header.
fn header_part(raw: &[u8]) -> &[u8] {
    let crlf = raw.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4);
    let lf = raw.windows(2).position(|w| w == b"\n\n").map(|p| p + 2);
    match (crlf, lf) {
        (Some(a), Some(b)) => &raw[..a.min(b)],
        (Some(a), None) | (None, Some(a)) => &raw[..a],
        (None, None) => raw,
    }
}

impl Store {
    /// The list a message being stored belongs to, made or brought up to date. Its name and the
    /// ways to unsubscribe come from the newest message that has them.
    pub(crate) fn upsert_list(&self, account_id: &str, h: &ListHeaders, from: &Addr, date: i64) -> Result<i64> {
        let db = self.db();
        db.execute(
            "INSERT INTO lists (account_id, key, name, sender, sender_name, unsub_web, unsub_mailto, one_click_by, newest)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(account_id, key) DO UPDATE SET
                name = CASE WHEN excluded.newest >= lists.newest AND excluded.name != '' THEN excluded.name ELSE lists.name END,
                sender = CASE WHEN excluded.newest >= lists.newest AND excluded.sender != '' THEN excluded.sender ELSE lists.sender END,
                sender_name = CASE WHEN excluded.newest >= lists.newest AND excluded.sender_name IS NOT NULL
                    THEN excluded.sender_name ELSE lists.sender_name END,
                unsub_web = CASE WHEN excluded.newest >= lists.newest
                    AND (excluded.unsub_web IS NOT NULL OR excluded.unsub_mailto IS NOT NULL)
                    THEN excluded.unsub_web ELSE lists.unsub_web END,
                unsub_mailto = CASE WHEN excluded.newest >= lists.newest
                    AND (excluded.unsub_web IS NOT NULL OR excluded.unsub_mailto IS NOT NULL)
                    THEN excluded.unsub_mailto ELSE lists.unsub_mailto END,
                one_click_by = CASE WHEN excluded.newest >= lists.newest
                    AND (excluded.unsub_web IS NOT NULL OR excluded.unsub_mailto IS NOT NULL)
                    THEN excluded.one_click_by ELSE lists.one_click_by END,
                newest = MAX(lists.newest, excluded.newest)",
            params![
                account_id,
                h.key,
                h.name,
                from.email.to_lowercase(),
                from.name,
                h.unsub_web,
                h.unsub_mailto,
                h.one_click_by,
                date
            ],
        )?;
        Ok(db.query_row("SELECT id FROM lists WHERE account_id = ?1 AND key = ?2", params![account_id, h.key], |r| r.get(0))?)
    }

    pub fn list_row(&self, id: i64) -> Result<ListRow> {
        self.db()
            .query_row(&format!("SELECT {ROW_COLS} FROM lists l WHERE l.id = ?1"), [id], to_row)
            .optional()?
            .ok_or_else(|| VemError::new(Code::StoreRead01).with_detail("list"))
    }

    /// The lists with a choice that acts on mail by itself (a server folder, delete new mail).
    pub fn lists_with_rules(&self, account_id: &str) -> Result<Vec<ListRow>> {
        let db = self.db();
        let mut st = db.prepare(&format!(
            "SELECT {ROW_COLS} FROM lists l WHERE l.account_id = ?1 AND (l.place = 'server' OR l.delete_new = 1)"
        ))?;
        let rows = st.query_map([account_id], to_row)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// The list of a message, when it has one.
    pub fn list_of_message(&self, message_id: i64) -> Result<Option<ListRow>> {
        let list: Option<i64> =
            self.db().query_row("SELECT list_id FROM messages WHERE id = ?1", [message_id], |r| r.get(0)).optional()?.flatten();
        list.map(|l| self.list_row(l)).transpose()
    }

    /// The IMAP server of a list's mailbox, which decides whose verdict counts.
    pub fn list_imap_host(&self, row: &ListRow) -> Option<String> {
        self.account(&row.account_id).ok().and_then(|a| a.settings).map(|s| s.imap_host)
    }

    fn to_mailing_list(&self, row: ListRow) -> Result<MailingList> {
        let host = self.list_imap_host(&row);
        let (count, unread, newest, is_local): (i64, i64, i64, bool) = self.db().query_row(
            &format!(
                "SELECT COUNT(m.id), COALESCE(SUM(m.unread), 0), COALESCE(MAX(m.date), 0),
                    (SELECT kind = 'local' FROM accounts WHERE id = ?2)
                 FROM messages m WHERE m.list_id = ?1 AND m.hidden = 0 AND {LIST_FOLDERS}"
            ),
            params![row.id, row.account_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, Option<bool>>(3)?.unwrap_or(false))),
        )?;
        Ok(MailingList {
            id: list_key(row.id),
            account_id: row.account_id.clone(),
            name: row.shown_name(),
            sender: row.sender.clone(),
            count: count as u32,
            unread: if row.muted { 0 } else { unread as u32 },
            newest: iso(newest),
            place: row.place,
            muted: row.muted,
            delete_new: row.delete_new,
            unsubscribe: row.unsubscribe_way(host.as_deref()),
            unsubscribed_at: row.unsubscribed_at.map(iso),
            is_local,
        })
    }

    pub fn mailing_list(&self, id: i64) -> Result<MailingList> {
        let row = self.list_row(id)?;
        self.to_mailing_list(row)
    }

    /// The lists of one mailbox, newest mail first. A list without mail left is not shown,
    /// unless a choice of the user still acts on it (so it can be turned off again).
    pub fn mailing_lists(&self, account_id: &str) -> Result<Vec<MailingList>> {
        let rows: Vec<ListRow> = {
            let db = self.db();
            let mut st = db.prepare(&format!("SELECT {ROW_COLS} FROM lists l WHERE l.account_id = ?1"))?;
            st.query_map([account_id], to_row)?.collect::<rusqlite::Result<_>>()?
        };
        let mut out = Vec::new();
        for row in rows {
            let keep = row.place != ListPlace::Inbox || row.muted || row.delete_new;
            let list = self.to_mailing_list(row)?;
            if list.count > 0 || keep {
                out.push(list);
            }
        }
        out.sort_by(|a, b| b.newest.cmp(&a.newest).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Ok(out)
    }

    /// "Nieuwsbrieven" per mailbox that has any, for the folder pane.
    pub fn lists_places(&self) -> Result<Vec<ListsPlace>> {
        let rows: Vec<(String, i64, i64)> = {
            let db = self.db();
            let mut st = db.prepare(&format!(
                "SELECT l.account_id, COUNT(DISTINCT l.id),
                    COALESCE(SUM(CASE WHEN m.unread = 1 AND l.place != 'inbox' AND l.muted = 0 THEN 1 ELSE 0 END), 0)
                 FROM lists l
                 JOIN accounts a ON a.id = l.account_id
                 JOIN messages m ON m.list_id = l.id AND m.hidden = 0 AND {LIST_FOLDERS}
                 GROUP BY l.account_id
                 ORDER BY a.position"
            ))?;
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?
        };
        rows.into_iter()
            .map(|(account_id, lists, unread)| {
                let folder_id = self.lists_folder(&account_id)?.map(|f| f.to_string());
                Ok(ListsPlace { account_id, lists: lists as u32, unread: unread as u32, folder_id })
            })
            .collect()
    }

    /// The mail of one list, newest first, outside Verwijderde items and Ongewenste e-mail.
    pub fn messages_in_list(&self, list_id: i64, offset: u32, limit: u32) -> Result<Vec<MessageSummary>> {
        self.summaries_where(
            &format!("m.list_id = ?1 AND m.hidden = 0 AND {LIST_FOLDERS} ORDER BY m.date DESC, m.id DESC LIMIT ?2 OFFSET ?3"),
            &[&list_id, &limit, &offset],
        )
    }

    /// Ids of a list's messages in one folder (or, with None, in every folder that counts).
    pub fn list_message_ids(&self, list_id: i64, folder_id: Option<i64>) -> Result<Vec<i64>> {
        let db = self.db();
        let mut st = db.prepare(&format!(
            "SELECT m.id FROM messages m WHERE m.list_id = ?1 AND m.hidden = 0 AND {LIST_FOLDERS}
                AND (?2 IS NULL OR m.folder_id = ?2) ORDER BY m.id"
        ))?;
        let rows = st.query_map(params![list_id, folder_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// The addresses the list's newest message was sent to (To, Cc and the server's delivery
    /// headers), lower case: the one of them that is the user's was subscribed.
    pub fn list_recipients(&self, list_id: i64) -> Result<Vec<String>> {
        let row: Option<(String, String, Option<String>)> = self
            .db()
            .query_row(
                "SELECT to_json, cc_json, delivered_to FROM messages WHERE list_id = ?1 ORDER BY date DESC, id DESC LIMIT 1",
                [list_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((to, cc, delivered)) = row else { return Ok(Vec::new()) };
        let mut out: Vec<String> = delivered.unwrap_or_default().split_whitespace().map(str::to_lowercase).collect();
        for list in [to, cc] {
            let addrs: Vec<Addr> = serde_json::from_str(&list).unwrap_or_default();
            out.extend(addrs.into_iter().map(|a| a.email.to_lowercase()));
        }
        Ok(out)
    }

    /// New mail of a list that "delete new mail" catches: above the mark, not yet deleted.
    pub fn list_new_message_ids(&self, row: &ListRow) -> Result<Vec<i64>> {
        let db = self.db();
        let mut st = db.prepare(&format!(
            "SELECT m.id FROM messages m WHERE m.list_id = ?1 AND m.id > ?2 AND m.hidden = 0 AND {LIST_FOLDERS} ORDER BY m.id"
        ))?;
        let rows = st.query_map(params![row.id, row.delete_after_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn set_list_place(&self, id: i64, place: ListPlace) -> Result<()> {
        self.db().execute("UPDATE lists SET place = ?2 WHERE id = ?1", params![id, place.as_str()])?;
        Ok(())
    }

    pub fn set_list_muted(&self, id: i64, muted: bool) -> Result<()> {
        self.db().execute("UPDATE lists SET muted = ?2 WHERE id = ?1", params![id, muted as i64])?;
        Ok(())
    }

    /// Turning it on marks the newest message there is now: only mail after it is "new".
    pub fn set_list_delete_new(&self, id: i64, on: bool) -> Result<()> {
        self.db().execute(
            "UPDATE lists SET delete_new = ?2,
                delete_after_id = CASE WHEN ?2 = 1 THEN (SELECT COALESCE(MAX(id), 0) FROM messages) ELSE delete_after_id END
             WHERE id = ?1",
            params![id, on as i64],
        )?;
        Ok(())
    }

    pub fn set_list_unsubscribed(&self, id: i64, at: Option<i64>) -> Result<()> {
        self.db().execute("UPDATE lists SET unsubscribed_at = ?2 WHERE id = ?1", params![id, at])?;
        Ok(())
    }

    /// The mailbox's "Nieuwsbrieven" folder, while it still exists.
    pub fn lists_folder(&self, account_id: &str) -> Result<Option<i64>> {
        let Some(id) = self.kv_get::<i64>(&lists_folder_key(account_id))? else { return Ok(None) };
        let exists = self
            .db()
            .query_row("SELECT 1 FROM folders WHERE id = ?1 AND account_id = ?2", params![id, account_id], |_| Ok(()))
            .optional()?
            .is_some();
        Ok(exists.then_some(id))
    }

    pub fn set_lists_folder(&self, account_id: &str, folder_id: i64) -> Result<()> {
        self.kv_set(&lists_folder_key(account_id), &folder_id)
    }

    /// Messages stored before lists were known (an index from before decision 39) are looked at
    /// in batches: the header of their file tells. Messages whose text is still on the server are
    /// looked at when it arrives. Returns how many were looked at; 0 when all are done.
    pub fn check_lists_batch(&self, limit: u32) -> Result<usize> {
        let todo: Vec<(i64, String, String, i64)> = {
            let db = self.db();
            let mut st = db.prepare(
                "SELECT id, account_id, eml_path, date FROM messages
                 WHERE list_checked = 0 AND eml_path IS NOT NULL ORDER BY id DESC LIMIT ?1",
            )?;
            st.query_map([limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?
        };
        for (id, account_id, rel, date) in &todo {
            // A file that cannot be read is left for what reads it next; it is not a list question.
            let list = match std::fs::read(self.mail_dir().join(rel)) {
                Ok(raw) => {
                    let p = parse::parse(header_part(&raw));
                    p.list.map(|h| self.upsert_list(account_id, &h, &p.from, *date)).transpose()?
                }
                Err(_) => None,
            };
            self.db().execute(
                "UPDATE messages SET list_id = COALESCE(list_id, ?2), list_checked = 1 WHERE id = ?1",
                params![id, list],
            )?;
        }
        Ok(todo.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccountKind, FolderRole};
    use crate::store::NewMessage;
    use crate::store::testutil::store;

    fn news(n: u32, list: &str, unsub: &str) -> Vec<u8> {
        format!(
            "From: Bol <nieuws@bol.com>\r\nList-Id: Bol nieuws <{list}>\r\n{unsub}Subject: Aanbieding {n}\r\nDate: Mon, {n} Nov 2026 10:00:00 +0100\r\nMessage-ID: <{n}.{list}@t>\r\n\r\nKoop nu\r\n"
        )
        .into_bytes()
    }

    #[test]
    fn list_mail_is_grouped_and_set_apart_from_postvak_in() {
        let (_d, s) = store();
        let a = s.add_account("Jan", "jan@x.nl", AccountKind::Imap, None).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let trash = s.upsert_folder(&a.id, "Trash", Some("/"), Some(FolderRole::Trash), true).unwrap();
        let put = |raw: Vec<u8>, folder: i64, uid: u32| {
            s.insert_message(&NewMessage { account_id: a.id.clone(), folder_id: folder, uid: Some(uid), raw, unread: true, ..Default::default() })
                .unwrap()
        };
        put(news(1, "nieuws.bol.com", ""), inbox, 1);
        let newest = put(news(3, "nieuws.bol.com", "List-Unsubscribe: <mailto:uit@bol.com>\r\n"), inbox, 2);
        put(news(2, "nieuws.bol.com", ""), inbox, 3);
        put(news(4, "nieuws.bol.com", ""), trash, 4);
        put(b"From: oma@x.nl\r\nSubject: Hoi\r\nDate: Mon, 5 Nov 2026 10:00:00 +0100\r\n\r\nx".to_vec(), inbox, 5);

        let lists = s.mailing_lists(&a.id).unwrap();
        assert_eq!(lists.len(), 1);
        let l = &lists[0];
        assert_eq!((l.name.as_str(), l.sender.as_str(), l.count, l.unread), ("Bol nieuws", "nieuws@bol.com", 3, 3));
        assert_eq!(l.unsubscribe, Some(UnsubscribeWay::Mail), "the newest message with a way to unsubscribe counts");
        assert_eq!(l.place, ListPlace::Inbox);
        let id = parse_list_key(&l.id).unwrap();
        assert_eq!(s.list_of_message(newest).unwrap().unwrap().id, id);
        assert_eq!(s.messages_in_list(id, 0, 50).unwrap().len(), 3, "Verwijderde items does not count");
        assert_eq!(s.messages_in_folder(inbox, 0, 50).unwrap().len(), 4, "in Postvak IN until set apart");
        assert_eq!(s.lists_places().unwrap(), [ListsPlace { account_id: a.id.clone(), lists: 1, unread: 0, folder_id: None }]);

        // Set apart in the app: out of Postvak IN, its unread counted under Nieuwsbrieven.
        s.set_list_place(id, ListPlace::App).unwrap();
        assert_eq!(s.messages_in_folder(inbox, 0, 50).unwrap().len(), 1);
        assert_eq!(s.messages_in_all_inboxes(0, 50).unwrap().len(), 1);
        let f = s.folders(Some(&a.id)).unwrap().into_iter().find(|f| f.id == inbox.to_string()).unwrap();
        assert_eq!((f.unread, f.total), (1, 1));
        assert_eq!(s.inbox_unread().unwrap(), 1);
        assert_eq!(s.lists_places().unwrap()[0].unread, 3);

        // Muted: nowhere counted as unread, also not under Nieuwsbrieven.
        s.set_list_place(id, ListPlace::Inbox).unwrap();
        s.set_list_muted(id, true).unwrap();
        assert_eq!(s.messages_in_folder(inbox, 0, 50).unwrap().len(), 1, "muted is out of Postvak IN too");
        assert_eq!(s.lists_places().unwrap()[0].unread, 0);
        assert_eq!(s.mailing_list(id).unwrap().unread, 0);
        assert_eq!(s.messages_in_list(id, 0, 50).unwrap().len(), 3, "still under Nieuwsbrieven");
    }

    #[test]
    fn delete_new_marks_where_new_mail_starts() {
        let (_d, s) = store();
        let a = s.add_account("Jan", "jan@x.nl", AccountKind::Imap, None).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let put = |raw: Vec<u8>, uid: u32| {
            s.insert_message(&NewMessage { account_id: a.id.clone(), folder_id: inbox, uid: Some(uid), raw, ..Default::default() }).unwrap()
        };
        let old = put(news(1, "a.b.nl", ""), 1);
        let id = s.list_of_message(old).unwrap().unwrap().id;
        s.set_list_delete_new(id, true).unwrap();
        let fresh = put(news(2, "a.b.nl", ""), 2);
        let row = s.list_row(id).unwrap();
        assert!(row.delete_new);
        assert_eq!(s.list_new_message_ids(&row).unwrap(), [fresh]);
        assert!(s.mailing_lists(&a.id).unwrap()[0].delete_new);
    }

    /// An index from before decision 39: its stored messages are looked at in batches.
    #[test]
    fn older_messages_are_checked_in_batches() {
        let (_d, s) = store();
        let a = s.add_account("Jan", "jan@x.nl", AccountKind::Imap, None).unwrap();
        let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
        let with_body = |raw: Vec<u8>, uid: u32| {
            s.insert_message(&NewMessage { account_id: a.id.clone(), folder_id: inbox, uid: Some(uid), raw, has_body: true, ..Default::default() })
                .unwrap()
        };
        let m1 = with_body(news(1, "a.b.nl", ""), 1);
        let m2 = with_body(b"From: oma@x.nl\r\nSubject: hoi\r\n\r\nx".to_vec(), 2);
        // As an old index left them: not looked at.
        s.db().execute("UPDATE messages SET list_id = NULL, list_checked = 0", []).unwrap();
        s.db().execute("DELETE FROM lists", []).unwrap();
        assert!(s.mailing_lists(&a.id).unwrap().is_empty());
        assert_eq!(s.check_lists_batch(1).unwrap(), 1);
        assert_eq!(s.check_lists_batch(10).unwrap(), 1);
        assert_eq!(s.check_lists_batch(10).unwrap(), 0, "all done");
        assert!(s.list_of_message(m1).unwrap().is_some());
        assert!(s.list_of_message(m2).unwrap().is_none());
    }

    /// The one-click request is offered only when the verdict came from the mailbox's own
    /// provider; otherwise the mail or the web page is.
    #[test]
    fn one_click_only_with_the_own_providers_verdict() {
        let (_d, s) = store();
        let settings = |host: &str| crate::model::ServerSettings {
            imap_host: host.into(),
            imap_port: 993,
            imap_tls: crate::net::Security::Tls,
            smtp_host: host.into(),
            smtp_port: 465,
            smtp_tls: crate::net::Security::Tls,
            username: "ria".into(),
            smtp_username: None,
            source: "test".into(),
            needs_confirmation: false,
            sign_in: crate::model::SignIn::Password,
        };
        let raw = b"Authentication-Results: mx.google.com; dkim=pass header.d=bol.com\r\nDKIM-Signature: v=1; d=bol.com; h=from:list-unsubscribe:list-unsubscribe-post; b=x\r\nFrom: nieuws@bol.com\r\nList-Id: <n.bol.com>\r\nList-Unsubscribe: <mailto:uit@bol.com>, <https://bol.com/u>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nx".to_vec();
        for (host, way) in [("imap.gmail.com", UnsubscribeWay::OneClick), ("imap.solcon.nl", UnsubscribeWay::Mail)] {
            let a = s.add_account("Ria", &format!("ria@{host}"), AccountKind::Imap, Some(&settings(host))).unwrap();
            let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
            s.insert_message(&NewMessage { account_id: a.id.clone(), folder_id: inbox, uid: Some(1), raw: raw.clone(), ..Default::default() }).unwrap();
            assert_eq!(s.mailing_lists(&a.id).unwrap()[0].unsubscribe, Some(way), "{host}");
        }
    }

    #[test]
    fn header_part_stops_at_the_blank_line() {
        assert_eq!(header_part(b"A: b\r\n\r\nbody\r\n\r\nmore"), b"A: b\r\n\r\n");
        assert_eq!(header_part(b"A: b\n\nbody"), b"A: b\n\n");
        assert_eq!(header_part(b"A: b"), b"A: b");
    }
}
