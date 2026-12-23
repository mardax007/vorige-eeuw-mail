//! What the user does with a newsletter or mailing list (decision 39, `docs/mailing-lists.md`):
//! set it apart (in the app, or in a "Nieuwsbrieven" folder on the server), mute it, delete all
//! its mail (and, if chosen, its new mail from then on), and unsubscribe.
//!
//! Moves and deletes go through `actions`, so they reach the server the same delayed way as the
//! user's own, with "Ongedaan maken". Unsubscribing is the only part that contacts anything other
//! than the user's own mail provider: the sender's website, for the RFC 8058 one-click request,
//! and only when the provider checked the sender's signature (CLAUDE.md, Network).

use std::time::Duration;

use crate::actions::{self, Touched};
use crate::error::{Code, Result, VemError};
use crate::imap::ops::Op;
use crate::model::{AccountKind, Addr, Draft, FolderRole, ListPlace, UndoToken};
use crate::net::{self, Trust};
use crate::store::Store;
use crate::store::lists::{ListRow, parse_list_key};

/// The folder made on the server for lists set apart there. A folder of this name that is
/// already there is used as it is.
pub const LISTS_FOLDER: &str = "Nieuwsbrieven";

/// How long the sender's website gets to answer the one-click request.
const ONE_CLICK_WAIT: Duration = Duration::from_secs(15);

fn row(store: &Store, list_key: &str) -> Result<ListRow> {
    store.list_row(parse_list_key(list_key)?)
}

fn keys(ids: &[i64]) -> Vec<String> {
    ids.iter().map(i64::to_string).collect()
}

/// The mailbox's "Nieuwsbrieven" folder: the one used before, else one of that name on the
/// server, else a new one that a queued step makes there.
pub fn ensure_lists_folder(store: &Store, account_id: &str) -> Result<i64> {
    if let Some(id) = store.lists_folder(account_id)? {
        return Ok(id);
    }
    let existing = store.folder_infos(account_id)?.into_iter().find(|f| {
        f.role.is_none() && crate::imap::utf7::decode(&f.name).eq_ignore_ascii_case(LISTS_FOLDER)
    });
    let id = match existing {
        Some(f) => f.id,
        None => {
            let delimiter = store
                .folder_by_role(account_id, FolderRole::Inbox)?
                .and_then(|inbox| store.folder(inbox).ok())
                .and_then(|f| f.delimiter);
            store.upsert_folder_to_create(account_id, LISTS_FOLDER, delimiter.as_deref(), |id| Op::Create { folder: id })?
        }
    };
    store.set_lists_folder(account_id, id)?;
    Ok(id)
}

/// Where a list's mail shows. "Op de server" moves what is in Postvak IN into "Nieuwsbrieven"
/// there; back to Postvak IN (or the app only) moves it back.
pub fn set_place(store: &Store, list_key: &str, place: ListPlace) -> Result<Touched> {
    let row = row(store, list_key)?;
    let account = store.account(&row.account_id)?;
    if place == ListPlace::Server && account.kind == AccountKind::Local {
        return Err(VemError::new(Code::AppCmd01).with_detail("no server for mail kept on this computer"));
    }
    let mut touched = Touched::new();
    let inbox = store.folder_by_role(&row.account_id, FolderRole::Inbox)?;
    if place == ListPlace::Server {
        let folder = ensure_lists_folder(store, &row.account_id)?;
        if let Some(inbox) = inbox {
            let ids = store.list_message_ids(row.id, Some(inbox))?;
            if !ids.is_empty() {
                touched.extend(actions::move_messages(store, &keys(&ids), &folder.to_string())?.1);
            }
        }
    } else if row.place == ListPlace::Server
        && let (Some(folder), Some(inbox)) = (store.lists_folder(&row.account_id)?, inbox)
    {
        let ids = store.list_message_ids(row.id, Some(folder))?;
        if !ids.is_empty() {
            touched.extend(actions::move_messages(store, &keys(&ids), &inbox.to_string())?.1);
        }
    }
    store.set_list_place(row.id, place)?;
    touched.insert(row.account_id);
    Ok(touched)
}

/// "Stil": the list's mail stays under Nieuwsbrieven, out of Postvak IN, without counting as
/// unread and without a notification.
pub fn set_muted(store: &Store, list_key: &str, muted: bool) -> Result<Touched> {
    let row = row(store, list_key)?;
    store.set_list_muted(row.id, muted)?;
    Ok(Touched::from([row.account_id]))
}

/// "Alles verwijderen": every message of the list to Verwijderde items, with "Ongedaan maken".
/// With `also_new`, mail of the list that comes in from now on goes there by itself too.
pub fn delete_all(store: &Store, list_key: &str, also_new: bool) -> Result<(UndoToken, Touched)> {
    let row = row(store, list_key)?;
    let ids = store.list_message_ids(row.id, None)?;
    let (token, mut touched) = actions::delete_messages(store, &keys(&ids))?;
    if also_new {
        store.set_list_delete_new(row.id, true)?;
    }
    touched.insert(row.account_id);
    Ok((token, touched))
}

/// Turn "delete new mail" on or off on its own.
pub fn set_delete_new(store: &Store, list_key: &str, on: bool) -> Result<Touched> {
    let row = row(store, list_key)?;
    store.set_list_delete_new(row.id, on)?;
    Ok(Touched::from([row.account_id]))
}

/// The choices that act on mail by themselves, for mail that came in since: new mail of a list
/// with "delete new mail" goes to Verwijderde items, and mail of a list kept in "Nieuwsbrieven"
/// on the server is moved there from Postvak IN. Run after every sync.
pub fn apply_rules(store: &Store, account_id: &str) -> Result<Touched> {
    let mut touched = Touched::new();
    if store.account(account_id)?.kind == AccountKind::Local {
        return Ok(touched);
    }
    for row in store.lists_with_rules(account_id)? {
        if row.delete_new {
            let ids = store.list_new_message_ids(&row)?;
            if !ids.is_empty() {
                touched.extend(actions::delete_messages(store, &keys(&ids))?.1);
            }
        }
        if row.place == ListPlace::Server
            && let Some(inbox) = store.folder_by_role(account_id, FolderRole::Inbox)?
        {
            let ids = store.list_message_ids(row.id, Some(inbox))?;
            if !ids.is_empty() {
                let folder = ensure_lists_folder(store, account_id)?;
                touched.extend(actions::move_messages(store, &keys(&ids), &folder.to_string())?.1);
            }
        }
    }
    Ok(touched)
}

/// A new message that must not give a notification: its list is muted, or its new mail is
/// deleted by itself.
pub fn is_silent(store: &Store, message_id: i64) -> bool {
    match store.list_of_message(message_id) {
        Ok(Some(row)) => row.muted || (row.delete_new && message_id > row.delete_after_id),
        _ => false,
    }
}

/// `%41` and the like in a mailto address, as RFC 6068 writes them. `+` stays a plus.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = s.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The message that unsubscribes by mail, from a List-Unsubscribe `mailto:` address: to its
/// address, with its subject and text, or "unsubscribe" when it gives none. Sent from the
/// address the list was sent to, when that is one of the mailbox's own.
pub fn mailto_draft(account_id: &str, mailto: &str, from_address: Option<String>) -> Option<Draft> {
    let rest = mailto.get(..7).filter(|p| p.eq_ignore_ascii_case("mailto:")).map(|_| &mailto[7..])?;
    let (to, query) = rest.split_once('?').unwrap_or((rest, ""));
    let to = percent_decode(to).split(',').next().unwrap_or("").trim().to_string();
    if !crate::compose::valid_email(&to) {
        return None;
    }
    let mut subject = String::new();
    let mut body = String::new();
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else { continue };
        match k.to_ascii_lowercase().as_str() {
            "subject" => subject = percent_decode(v),
            "body" => body = percent_decode(v),
            _ => {}
        }
    }
    let or_unsubscribe = |s: String| if s.trim().is_empty() { "unsubscribe".to_string() } else { s };
    Some(Draft {
        account_id: account_id.to_string(),
        to: vec![Addr::new(None, &to)],
        subject: or_unsubscribe(subject),
        body_text: or_unsubscribe(body),
        from_address,
        ..Default::default()
    })
}

/// Whether the sender's website took the one-click request: a 2xx answer. Anything else,
/// a redirect included (RFC 8058 does not allow one), is its refusal, with its status line.
fn one_click_answer(status: u16, reason: Option<&str>) -> Result<()> {
    if (200..300).contains(&status) {
        Ok(())
    } else {
        let line = format!("HTTP {status} {}", reason.unwrap_or("")).trim_end().to_string();
        Err(VemError::new(Code::ListUnsub01).with_reply(line))
    }
}

/// RFC 8058: one POST of `List-Unsubscribe=One-Click` to the list's https address. No cookies,
/// no redirects followed, the system's certificate store. The address is never logged: it often
/// holds a token that names the subscriber.
pub async fn one_click(url: &str) -> Result<()> {
    if !url.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("https://")) {
        return Err(VemError::new(Code::AppCmd01).with_detail("one-click needs https"));
    }
    let tls = net::tls_config(Trust::Platform)?;
    let client = reqwest::Client::builder()
        .use_preconfigured_tls((*tls).clone())
        .https_only(true)
        .timeout(ONE_CLICK_WAIT)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("VorigeEeuwMail/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| VemError::new(Code::ListUnsub02).with_detail(e.without_url().to_string()))?;
    let resp = client
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body("List-Unsubscribe=One-Click")
        .send()
        .await
        .map_err(|e| VemError::new(Code::ListUnsub02).with_detail(e.without_url().to_string()))?;
    let status = resp.status();
    one_click_answer(status.as_u16(), status.canonical_reason())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccountKind, FolderRole};
    use crate::store::NewMessage;
    use crate::store::testutil::store;

    fn news(n: u32) -> Vec<u8> {
        format!(
            "From: Bol <nieuws@bol.com>\r\nTo: jan@x.nl\r\nList-Id: <nieuws.bol.com>\r\nSubject: Aanbieding {n}\r\nDate: Mon, {n} Nov 2026 10:00:00 +0100\r\nMessage-ID: <{n}@bol>\r\n\r\nKoop nu\r\n"
        )
        .into_bytes()
    }

    struct Fixture {
        _d: tempfile::TempDir,
        s: Store,
        acc: String,
        inbox: i64,
        trash: i64,
        list: String,
    }

    fn setup() -> Fixture {
        let (d, s) = store();
        let acc = s.add_account("Jan", "jan@x.nl", AccountKind::Imap, None).unwrap().id;
        let inbox = s.upsert_folder(&acc, "INBOX", Some("."), Some(FolderRole::Inbox), true).unwrap();
        let trash = s.upsert_folder(&acc, "Trash", Some("."), Some(FolderRole::Trash), true).unwrap();
        let mut first = 0;
        for n in 1..=3 {
            let id = s
                .insert_message(&NewMessage { account_id: acc.clone(), folder_id: inbox, uid: Some(n), raw: news(n), unread: true, ..Default::default() })
                .unwrap();
            if n == 1 {
                first = id;
            }
        }
        let list = s.list_of_message(first).unwrap().unwrap().id.to_string();
        Fixture { _d: d, s, acc, inbox, trash, list }
    }

    fn put(b: &Fixture, n: u32) -> i64 {
        b.s.insert_message(&NewMessage { account_id: b.acc.clone(), folder_id: b.inbox, uid: Some(100 + n), raw: news(n), unread: true, ..Default::default() })
            .unwrap()
    }

    fn server_moves(b: &Fixture) -> Vec<(i64, Option<i64>)> {
        b.s.ops::<Op>(&b.acc)
            .unwrap()
            .into_iter()
            .filter_map(|p| match p.op {
                Op::Move { message_id, to_folder, .. } => Some((message_id, to_folder)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn set_apart_on_the_server_makes_the_folder_and_moves_new_mail_too() {
        let b = setup();
        set_place(&b.s, &b.list, ListPlace::Server).unwrap();
        let folder = b.s.lists_folder(&b.acc).unwrap().expect("Nieuwsbrieven is made");
        let info = b.s.folder(folder).unwrap();
        assert_eq!((info.name.as_str(), info.delimiter.as_deref()), ("Nieuwsbrieven", Some(".")));
        let ops = b.s.ops::<Op>(&b.acc).unwrap();
        assert_eq!(ops[0].op, Op::Create { folder }, "the folder is made on the server before anything moves into it");
        assert_eq!(server_moves(&b).len(), 3);
        assert!(server_moves(&b).iter().all(|(_, to)| *to == Some(folder)));
        assert!(b.s.messages_in_folder(b.inbox, 0, 50).unwrap().is_empty());
        assert_eq!(b.s.messages_in_folder(folder, 0, 50).unwrap().len(), 3);
        assert_eq!(b.s.lists_places().unwrap()[0].folder_id, Some(folder.to_string()));

        // New mail of the list follows after a sync.
        let fresh = put(&b, 4);
        let touched = apply_rules(&b.s, &b.acc).unwrap();
        assert!(touched.contains(&b.acc));
        assert_eq!(b.s.message(fresh).unwrap().folder_id, folder);
        assert!(apply_rules(&b.s, &b.acc).unwrap().is_empty(), "nothing twice");

        // Back to Postvak IN: the mail goes back too.
        set_place(&b.s, &b.list, ListPlace::Inbox).unwrap();
        assert_eq!(b.s.messages_in_folder(b.inbox, 0, 50).unwrap().len(), 4);
        assert_eq!(ensure_lists_folder(&b.s, &b.acc).unwrap(), folder, "the same folder is used again");
    }

    #[test]
    fn a_folder_of_that_name_on_the_server_is_used() {
        let b = setup();
        let own = b.s.upsert_folder(&b.acc, "Nieuwsbrieven", Some("."), None, true).unwrap();
        assert_eq!(ensure_lists_folder(&b.s, &b.acc).unwrap(), own);
        assert!(b.s.ops::<Op>(&b.acc).unwrap().is_empty(), "nothing to make");
    }

    #[test]
    fn delete_all_with_undo_and_new_mail_after_it() {
        let b = setup();
        let other = b
            .s
            .insert_message(&NewMessage { account_id: b.acc.clone(), folder_id: b.inbox, uid: Some(50), raw: b"From: oma@x.nl\r\nSubject: hoi\r\n\r\nx".to_vec(), ..Default::default() })
            .unwrap();
        let (token, _) = delete_all(&b.s, &b.list, true).unwrap();
        assert_eq!(token.count, 3);
        assert_eq!(b.s.messages_in_folder(b.trash, 0, 50).unwrap().len(), 3);
        assert_eq!(b.s.message(other).unwrap().folder_id, b.inbox, "other mail stays");
        let l = b.s.mailing_lists(&b.acc).unwrap();
        assert_eq!((l[0].count, l[0].delete_new), (0, true), "still listed, so the choice can be turned off");

        let fresh = put(&b, 9);
        assert!(is_silent(&b.s, fresh), "no notification for mail that is deleted by itself");
        apply_rules(&b.s, &b.acc).unwrap();
        assert_eq!(b.s.message(fresh).unwrap().folder_id, b.trash);

        actions::undo(&b.s, &token.token).unwrap();
        assert_eq!(b.s.messages_in_folder(b.inbox, 0, 50).unwrap().len(), 4, "the three are back; the new one stays deleted");
        set_delete_new(&b.s, &b.list, false).unwrap();
        let later = put(&b, 10);
        assert!(!is_silent(&b.s, later));
        apply_rules(&b.s, &b.acc).unwrap();
        assert_eq!(b.s.message(later).unwrap().folder_id, b.inbox);
    }

    #[test]
    fn muted_gives_no_notification() {
        let b = setup();
        let m = put(&b, 7);
        assert!(!is_silent(&b.s, m));
        set_muted(&b.s, &b.list, true).unwrap();
        assert!(is_silent(&b.s, m));
        assert_eq!(b.s.mailing_list(parse_list_key(&b.list).unwrap()).unwrap().unread, 0);
    }

    #[test]
    fn mail_kept_on_this_computer_has_no_server_folder() {
        let (_d, s) = store();
        let a = s.local_account("Oude mail").unwrap();
        let f = s.ensure_local_folder(&a.id, &[], Some(FolderRole::Inbox)).unwrap();
        let id = s.insert_message(&NewMessage { account_id: a.id.clone(), folder_id: f, raw: news(1), has_body: true, ..Default::default() }).unwrap();
        let list = s.list_of_message(id).unwrap().unwrap().id.to_string();
        assert!(s.mailing_lists(&a.id).unwrap()[0].is_local);
        assert!(set_place(&s, &list, ListPlace::Server).is_err());
        set_place(&s, &list, ListPlace::App).unwrap();
        assert!(apply_rules(&s, &a.id).unwrap().is_empty());
    }

    #[test]
    fn unsubscribe_mail_follows_rfc_6068() {
        let d = mailto_draft("a", "mailto:uit%40bol.com?subject=Afmelden%20nu&body=stop+het", Some("info@familie.nl".into())).unwrap();
        assert_eq!(d.to, vec![Addr::new(None, "uit@bol.com")]);
        assert_eq!((d.subject.as_str(), d.body_text.as_str()), ("Afmelden nu", "stop+het"));
        assert_eq!(d.from_address.as_deref(), Some("info@familie.nl"));
        let d = mailto_draft("a", "MAILTO:uit@bol.com", None).unwrap();
        assert_eq!((d.subject.as_str(), d.body_text.as_str()), ("unsubscribe", "unsubscribe"));
        assert!(mailto_draft("a", "mailto:geen-adres", None).is_none());
        assert!(mailto_draft("a", "https://bol.com", None).is_none());
    }

    #[test]
    fn only_a_2xx_answer_counts() {
        assert!(one_click_answer(200, Some("OK")).is_ok());
        assert!(one_click_answer(204, None).is_ok());
        let e = one_click_answer(302, Some("Found")).unwrap_err();
        assert_eq!((e.code.as_str(), e.server_reply.as_deref()), ("VEM-LIST-UNSUB-01", Some("HTTP 302 Found")));
        assert_eq!(one_click_answer(599, None).unwrap_err().server_reply.as_deref(), Some("HTTP 599"));
    }

    #[tokio::test]
    async fn one_click_refuses_plain_http() {
        assert_eq!(one_click("http://bol.com/u").await.unwrap_err().code, "VEM-APP-CMD-01");
    }
}
