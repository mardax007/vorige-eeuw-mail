//! Newsletters (decision 39) against local GreenMail (never a real mailbox: CLAUDE.md, Mail
//! safety): a list set apart on the server lands in "Nieuwsbrieven" there, its new mail follows,
//! and "Alles verwijderen" with new mail too sends both to Verwijderde items.
//!     cargo test -p vem-core --features test-support --test lists_greenmail
//! Without a server on 127.0.0.1:3993 the test prints a note and passes.
#![cfg(feature = "test-support")]

use std::time::Duration;

use vem_core::imap::{Auth, Imap, ImapConfig, ops::Op, sync};
use vem_core::lists;
use vem_core::model::{AccountKind, FolderRole, ListPlace};
use vem_core::net::{Security, Trust};
use vem_core::store::Store;

fn server_up() -> bool {
    let up = std::net::TcpStream::connect_timeout(&"127.0.0.1:3993".parse().unwrap(), Duration::from_secs(1)).is_ok();
    if !up {
        eprintln!("GreenMail is not running; skipping");
    }
    up
}

fn cfg() -> ImapConfig {
    ImapConfig {
        host: "127.0.0.1".into(),
        port: 3993,
        security: Security::Tls,
        username: "piet@example.test".into(),
        auth: Auth::Password("geheim".into()),
        trust: Trust::AcceptAnyLocalTestServer,
    }
}

fn news(list: &str, n: u32) -> Vec<u8> {
    format!(
        "From: Club <nieuws@club.test>\r\nTo: piet@example.test\r\nList-Id: Club nieuws <{list}>\r\nList-Unsubscribe: <mailto:uit@club.test>\r\nSubject: {list} nummer {n}\r\nMessage-ID: <{list}.{n}@club.test>\r\nDate: Mon, 16 Nov 2026 10:00:00 +0100\r\n\r\nNieuws\r\n"
    )
    .into_bytes()
}

/// The undo window is not waited for here: the queued moves are made due at once.
fn make_due(s: &Store, account: &str) {
    for p in s.ops::<Op>(account).unwrap() {
        if let Op::Move { message_id, from_folder, uid, to_folder, .. } = p.op {
            s.replace_op(p.id, &Op::Move { message_id, from_folder, uid, to_folder, after: 0 }).unwrap();
        }
    }
}

/// Subjects of the run's list mail in a server folder.
async fn on_server(imap: &mut Imap, folder: &str, list: &str) -> Vec<String> {
    imap.open(folder, true).await.unwrap();
    let mut out: Vec<String> = imap
        .fetch("1:*", false)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|m| vem_core::parse::parse(&m.raw).subject)
        .filter(|s| s.starts_with(list))
        .collect();
    out.sort();
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_list_set_apart_on_the_server_and_deleted_with_its_new_mail() {
    if !server_up() {
        return;
    }
    let list = format!("lijst-{}.club.test", &uuid::Uuid::new_v4().simple().to_string()[..10]);
    let mut seed = Imap::connect(&cfg()).await.unwrap();
    let _ = seed.create_folder("Trash").await;
    for n in 1..=3 {
        seed.append("INBOX", false, false, &news(&list, n)).await.unwrap();
    }

    let d = tempfile::tempdir().unwrap();
    let s = Store::open(d.path()).unwrap();
    let acc = s.add_account("Piet", "piet@example.test", AccountKind::Imap, None).unwrap().id;
    let mut imap = Imap::connect(&cfg()).await.unwrap();
    sync::sync_account(&s, &mut imap, &acc, true).await.unwrap();

    let found = s.mailing_lists(&acc).unwrap().into_iter().find(|l| l.name == "Club nieuws" && l.count == 3);
    let list_key = found.expect("the list is recognised").id;
    let list_id: i64 = list_key.parse().unwrap();
    assert_eq!(s.list_message_ids(list_id, None).unwrap().len(), 3);

    // Apart, also on the server: the folder is made there and the three move into it.
    lists::set_place(&s, &list_key, ListPlace::Server).unwrap();
    make_due(&s, &acc);
    sync::sync_account(&s, &mut imap, &acc, false).await.unwrap();
    let names: Vec<String> = seed.list_folders().await.unwrap().into_iter().map(|f| f.name).collect();
    assert!(names.iter().any(|n| n == lists::LISTS_FOLDER), "Nieuwsbrieven on the server: {names:?}");
    assert_eq!(on_server(&mut seed, lists::LISTS_FOLDER, &list).await.len(), 3);
    assert!(on_server(&mut seed, "INBOX", &list).await.is_empty());

    // New mail of the list follows after the next sync.
    seed.append("INBOX", false, false, &news(&list, 4)).await.unwrap();
    sync::sync_account(&s, &mut imap, &acc, false).await.unwrap();
    lists::apply_rules(&s, &acc).unwrap();
    make_due(&s, &acc);
    sync::sync_account(&s, &mut imap, &acc, false).await.unwrap();
    assert_eq!(on_server(&mut seed, lists::LISTS_FOLDER, &list).await.len(), 4);
    assert!(on_server(&mut seed, "INBOX", &list).await.is_empty());

    // Alles verwijderen, also new mail: all four to Verwijderde items, and the next one too.
    let trash = s.folder_by_role(&acc, FolderRole::Trash).unwrap().expect("Trash is known");
    let (token, _) = lists::delete_all(&s, &list_key, true).unwrap();
    assert_eq!(token.count, 4);
    make_due(&s, &acc);
    sync::sync_account(&s, &mut imap, &acc, false).await.unwrap();
    seed.append("INBOX", false, false, &news(&list, 5)).await.unwrap();
    sync::sync_account(&s, &mut imap, &acc, false).await.unwrap();
    lists::apply_rules(&s, &acc).unwrap();
    make_due(&s, &acc);
    sync::sync_account(&s, &mut imap, &acc, false).await.unwrap();
    let trash_name = s.folder(trash).unwrap().name;
    assert_eq!(on_server(&mut seed, &trash_name, &list).await.len(), 5);
    assert!(on_server(&mut seed, "INBOX", &list).await.is_empty());
    assert!(on_server(&mut seed, lists::LISTS_FOLDER, &list).await.is_empty());

    imap.logout().await;
    seed.logout().await;
}
