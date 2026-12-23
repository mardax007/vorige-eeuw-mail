//! What a tag is called on the server (docs/sync.md, Tags and the star).
//!
//! One tag can sit on mail in several mailboxes. An ordinary server knows it as an IMAP keyword
//! (`$vem_Familie`), Gmail as a label. The tag table holds one name, from where the tag was first
//! seen, so the name for another kind of server is worked out here.

use super::client::Imap;
use super::ops::Op;
use super::utf7;
use crate::error::Result;
use crate::store::Store;
use crate::store::folders::FolderInfo;
use crate::store::tags::keyword_for;

const GMAIL: &str = "gmail:";
/// Messages per STORE command, so a tag on a large folder does not become one endless line.
const STORE_CHUNK: usize = 500;

/// The IMAP keyword of a tag. None for a Gmail label that has no keyword of its own: one without a
/// letter or digit, or one whose word gives the keyword of another tag too ("Oma, opa" and
/// "Oma opa"). Such a tag stays local on an ordinary server.
fn keyword_of(store: &Store, stored: &str, name: &str) -> Result<Option<String>> {
    if !stored.starts_with(GMAIL) {
        return Ok(Some(stored.to_string()));
    }
    if !name.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Ok(None);
    }
    let keyword = keyword_for(name);
    Ok((!store.keyword_is_of_another_tag(&keyword, stored)?).then_some(keyword))
}

/// The Gmail label of a tag, as Gmail writes it (modified UTF-7).
fn label_of(stored: &str, name: &str) -> String {
    stored.strip_prefix(GMAIL).map(str::to_string).unwrap_or_else(|| utf7::encode(name))
}

/// Two Gmail labels are the same one, or a folder is that label's own: Gmail ignores case.
fn is_same_label(a: &str, b: &str) -> bool {
    utf7::decode(a).to_lowercase() == utf7::decode(b).to_lowercase()
}

/// Put a tag on one message of `folder`, which is open, or take it off.
pub(super) async fn set_on_message(store: &Store, imap: &mut Imap, folder: &FolderInfo, uid: u32, stored: &str, add: bool) -> Result<()> {
    // Deleted since: the clean-up of the tag itself follows in the queue.
    let Some(tag) = store.tag_for_keyword(stored)? else { return Ok(()) };
    let gmail = imap.is_gmail();
    if gmail && add && stored.starts_with(GMAIL) {
        return imap.gmail_label(&[uid], true, &label_of(stored, &tag.name)).await;
    }
    if (gmail || folder.keywords_ok)
        && let Some(keyword) = keyword_of(store, stored, &tag.name)?
    {
        imap.store(&[uid], add, &keyword).await?;
    }
    // On Gmail the same word can be there as a label too; left alone it would bring the tag back.
    let label = label_of(stored, &tag.name);
    if gmail && !add && !is_same_label(&folder.name, &label) {
        imap.gmail_label(&[uid], false, &label).await?;
    }
    Ok(()) // A server that keeps no keywords: the tag stays local only.
}

/// Take a deleted tag off every message of a folder, also off those not fetched here yet.
pub(super) async fn clear_folder(store: &Store, imap: &mut Imap, folder: &str, stored: &str, name: &str) -> Result<()> {
    let state = imap.open(folder, false).await?;
    let gmail = imap.is_gmail();
    if state.exists == 0 || !(gmail || state.keywords_ok) {
        return Ok(());
    }
    if let Some(keyword) = keyword_of(store, stored, name)? {
        let uids = imap.uids_with_keyword(&keyword).await?;
        for part in uids.chunks(STORE_CHUNK) {
            imap.store(part, false, &keyword).await?;
        }
    }
    // A Gmail label is a folder as well. Its own folder is left alone, here and above: taking the
    // label off there takes the message out of the only folder an archived message may be in.
    let label = label_of(stored, name);
    if gmail && !is_same_label(folder, &label) {
        let uids = imap.uids_with_label(&label).await?;
        for part in uids.chunks(STORE_CHUNK) {
            imap.gmail_label(part, false, &label).await?;
        }
    }
    Ok(())
}

/// The keyword or label belongs to a tag that was deleted here while the server still has to hear
/// of it: it must not come back as a new tag.
pub(super) fn is_being_deleted(store: &Store, account_id: &str, folder_id: i64, on_server: &str) -> Result<bool> {
    for p in store.ops::<Op>(account_id)? {
        let Op::ClearTag { folder, keyword, name } = p.op else { continue };
        if folder != folder_id {
            continue;
        }
        let is_it = match on_server.strip_prefix(GMAIL) {
            Some(label) => is_same_label(&label_of(&keyword, &name), label),
            None => keyword_of(store, &keyword, &name)?.is_some_and(|k| k.eq_ignore_ascii_case(on_server)),
        };
        if is_it {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_has_a_name_for_each_kind_of_server() {
        let (_d, s) = crate::store::testutil::store();
        let keyword = |stored: &str, name: &str| keyword_of(&s, stored, name).unwrap();
        assert_eq!(keyword("$vem_Familie", "Familie").unwrap(), "$vem_Familie");
        assert_eq!(keyword("gmail:Oma, opa", "Oma, opa").unwrap(), "$vem_Oma_opa");
        assert_eq!(keyword("gmail:&IKw-", "€"), None);
        assert_eq!(label_of("gmail:Priv&AOk-", "Privé"), "Priv&AOk-");
        assert_eq!(label_of("$vem_Priv_", "Privé"), "Priv&AOk-");
    }

    #[test]
    fn a_tag_never_borrows_the_keyword_of_another_tag() {
        let (_d, s) = crate::store::testutil::store();
        s.tag_from_server("gmail:Oma, opa", "Oma, opa").unwrap();
        s.create_tag("Oma opa", "").unwrap();
        assert_eq!(keyword_of(&s, "gmail:Oma, opa", "Oma, opa").unwrap(), None, "deleting it would strip \"Oma opa\"");
        // Two Gmail labels that give the same keyword.
        s.tag_from_server("gmail:Priv&AOk-", "Privé").unwrap();
        s.tag_from_server("gmail:Priv&AOg-", "Privè").unwrap();
        assert_eq!(keyword_of(&s, "gmail:Priv&AOk-", "Privé").unwrap(), None);
    }

    #[test]
    fn a_labels_own_folder_is_known_whatever_its_capitals() {
        assert!(is_same_label("Reizen", "reizen"));
        assert!(is_same_label("PRIV&AMk-", "Priv&AOk-"));
        assert!(!is_same_label("INBOX", "Reizen"));
        assert!(!is_same_label("Familie/Reizen", "Reizen"));
    }

    #[test]
    fn a_tag_being_deleted_is_known_under_both_names_and_only_in_its_folder() {
        let (_d, s) = crate::store::testutil::store();
        let a = s.add_account("J", "j@x.nl", crate::model::AccountKind::Imap, None).unwrap();
        s.push_op(&a.id, &Op::ClearTag { folder: 7, keyword: "$vem_Familie".into(), name: "Familie".into() }).unwrap();
        assert!(is_being_deleted(&s, &a.id, 7, "$vem_familie").unwrap());
        assert!(is_being_deleted(&s, &a.id, 7, "gmail:familie").unwrap());
        assert!(!is_being_deleted(&s, &a.id, 7, "$vem_Kerst").unwrap());
        assert!(!is_being_deleted(&s, &a.id, 8, "$vem_Familie").unwrap());
    }
}
