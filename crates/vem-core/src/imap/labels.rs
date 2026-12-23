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
use crate::store::tags::keyword_for;

const GMAIL: &str = "gmail:";
/// Messages per STORE command, so a tag on a large folder does not become one endless line.
const STORE_CHUNK: usize = 500;

/// The IMAP keyword of a tag. None for a Gmail label without a letter or digit: no keyword can be
/// made from it that another device would recognise.
fn keyword_of(stored: &str, name: &str) -> Option<String> {
    if !stored.starts_with(GMAIL) {
        return Some(stored.to_string());
    }
    name.chars().any(|c| c.is_ascii_alphanumeric()).then(|| keyword_for(name))
}

/// The Gmail label of a tag, as Gmail writes it (modified UTF-7).
fn label_of(stored: &str, name: &str) -> String {
    stored.strip_prefix(GMAIL).map(str::to_string).unwrap_or_else(|| utf7::encode(name))
}

/// Put a tag on one message of the open folder, or take it off.
pub(super) async fn set_on_message(imap: &mut Imap, uid: u32, stored: &str, name: &str, add: bool, keywords_ok: bool) -> Result<()> {
    let gmail = imap.is_gmail();
    if gmail && add && stored.starts_with(GMAIL) {
        return imap.gmail_label(&[uid], true, &label_of(stored, name)).await;
    }
    if (gmail || keywords_ok)
        && let Some(keyword) = keyword_of(stored, name)
    {
        imap.store(&[uid], add, &keyword).await?;
    }
    // On Gmail the same word can be there as a label too; left alone it would bring the tag back.
    if gmail && !add {
        imap.gmail_label(&[uid], false, &label_of(stored, name)).await?;
    }
    Ok(()) // A server that keeps no keywords: the tag stays local only.
}

/// Take a deleted tag off every message of a folder, also off those not fetched here yet.
pub(super) async fn clear_folder(imap: &mut Imap, folder: &str, stored: &str, name: &str) -> Result<()> {
    let state = imap.open(folder, false).await?;
    let gmail = imap.is_gmail();
    if state.exists == 0 || !(gmail || state.keywords_ok) {
        return Ok(());
    }
    if let Some(keyword) = keyword_of(stored, name) {
        let uids = imap.uids_with_keyword(&keyword).await?;
        for part in uids.chunks(STORE_CHUNK) {
            imap.store(part, false, &keyword).await?;
        }
    }
    // A Gmail label is a folder as well. Its own folder is left alone: taking the label off there
    // takes the message out of the only folder an archived message may be in.
    let label = label_of(stored, name);
    if gmail && folder != label {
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
    Ok(store.ops::<Op>(account_id)?.into_iter().any(|p| match p.op {
        Op::ClearTag { folder, keyword, name } if folder == folder_id => match on_server.strip_prefix(GMAIL) {
            Some(label) => label_of(&keyword, &name) == label,
            None => keyword_of(&keyword, &name).is_some_and(|k| k.eq_ignore_ascii_case(on_server)),
        },
        _ => false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_has_a_name_for_each_kind_of_server() {
        assert_eq!(keyword_of("$vem_Familie", "Familie").unwrap(), "$vem_Familie");
        assert_eq!(keyword_of("gmail:Oma, opa", "Oma, opa").unwrap(), "$vem_Oma_opa");
        assert_eq!(keyword_of("gmail:&IKw-", "€"), None);
        assert_eq!(label_of("gmail:Priv&AOk-", "Privé"), "Priv&AOk-");
        assert_eq!(label_of("$vem_Priv_", "Privé"), "Priv&AOk-");
    }

    #[test]
    fn a_tag_being_deleted_is_known_under_both_names_and_only_in_its_folder() {
        let (_d, s) = crate::store::testutil::store();
        let a = s.add_account("J", "j@x.nl", crate::model::AccountKind::Imap, None).unwrap();
        s.push_op(&a.id, &Op::ClearTag { folder: 7, keyword: "$vem_Familie".into(), name: "Familie".into() }).unwrap();
        assert!(is_being_deleted(&s, &a.id, 7, "$vem_familie").unwrap());
        assert!(is_being_deleted(&s, &a.id, 7, "gmail:Familie").unwrap());
        assert!(!is_being_deleted(&s, &a.id, 7, "$vem_Kerst").unwrap());
        assert!(!is_being_deleted(&s, &a.id, 8, "$vem_Familie").unwrap());
    }
}
