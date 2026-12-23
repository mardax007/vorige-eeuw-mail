//! Windows Live Mail and Vista's Windows Mail: one `account{…}.oeaccount` file per mailbox, a
//! small XML file in the mail folder or one level below it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use quick_xml::Reader;
use quick_xml::events::Event;

use super::{Fields, Found, Program, read_small};

/// The elements the scan may read. The saved passwords in the same file are left alone.
const WANTED: &[&str] = &[
    "SMTP_Email_Address",
    "SMTP_Display_Name",
    "IMAP_Server",
    "IMAP_Port",
    "IMAP_User_Name",
    "POP3_Server",
    "POP3_User_Name",
    "SMTP_Server",
    "SMTP_Port",
    "SMTP_User_Name",
];

const FIELDS: Fields<'static> = Fields {
    email: &["SMTP_Email_Address"],
    name: &["SMTP_Display_Name"],
    imap_host: "IMAP_Server",
    pop_host: "POP3_Server",
    smtp_host: "SMTP_Server",
    imap_port: "IMAP_Port",
    smtp_port: "SMTP_Port",
    imap_user: &["IMAP_User_Name"],
    pop_user: &["POP3_User_Name"],
    smtp_user: &["SMTP_User_Name"],
};

/// The mailboxes whose account files lie in this mail folder.
pub fn accounts(root: &Path, program: Program) -> Vec<Found> {
    account_files(root)
        .iter()
        .filter_map(|p| read_small(p))
        .filter_map(|xml| {
            let values = parse(&xml);
            FIELDS.read(program, &|n| values.get(n).cloned())
        })
        .collect()
}

fn account_files(root: &Path) -> Vec<PathBuf> {
    let list = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).collect()).unwrap_or_default()
    };
    let top = list(root);
    let below: Vec<PathBuf> = top.iter().filter(|p| p.is_dir()).flat_map(|p| list(p)).collect();
    let mut files: Vec<PathBuf> = top
        .into_iter()
        .chain(below)
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("oeaccount")))
        .collect();
    files.sort();
    files
}

/// The wanted elements with their text. Numbers are eight hex digits (`type="DWORD"`) and come
/// out in decimal.
fn parse(xml: &str) -> HashMap<String, String> {
    let mut reader = Reader::from_str(xml);
    let mut out = HashMap::new();
    let mut field: Option<(String, bool)> = None;
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name().as_ref().to_string();
                let number = e.attributes().flatten().any(|a| a.key.as_ref() == "type" && a.value.as_ref().eq_ignore_ascii_case("DWORD"));
                field = WANTED.contains(&name.as_str()).then_some((name, number));
                text.clear();
            }
            Ok(Event::Text(t)) if field.is_some() => text.push_str(t.as_ref()),
            Ok(Event::GeneralRef(r)) if field.is_some() => text.push_str(entity(r.as_ref())),
            Ok(Event::End(_)) => {
                if let Some((name, number)) = field.take() {
                    let v = text.trim();
                    let v = if number { u32::from_str_radix(v, 16).map(|n| n.to_string()).unwrap_or_default() } else { v.to_string() };
                    out.insert(name, v);
                }
            }
            // What was read before a damaged spot still counts.
            Ok(Event::Eof) | Err(_) => return out,
            Ok(_) => {}
        }
    }
}

fn entity(name: &str) -> &'static str {
    match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="utf-16" ?>
<MessageAccount>
<Account_Name type="SZ">Solcon (jan)</Account_Name>
<IMAP_Server type="SZ">imap.solcon.nl</IMAP_Server>
<IMAP_User_Name type="SZ">jan</IMAP_User_Name>
<IMAP_Password2 type="BINARY">01000000D08C9DDF</IMAP_Password2>
<IMAP_Port type="DWORD">000003e1</IMAP_Port>
<SMTP_Server type="SZ">mail.solcon.nl</SMTP_Server>
<SMTP_Port type="DWORD">0000024b</SMTP_Port>
<SMTP_Display_Name type="SZ">Jan &amp; Ria</SMTP_Display_Name>
<SMTP_Email_Address type="SZ">jan@solcon.nl</SMTP_Email_Address>
</MessageAccount>"#;

    fn utf16_file(xml: &str) -> Vec<u8> {
        [0xff, 0xfe].into_iter().chain(xml.encode_utf16().flat_map(u16::to_le_bytes)).collect()
    }

    #[test]
    fn a_live_mail_account_file_reads_in_both_encodings() {
        for bytes in [utf16_file(XML), XML.as_bytes().to_vec()] {
            let root = tempfile::tempdir().unwrap();
            let folder = root.path().join("Solcon (jan)");
            std::fs::create_dir(&folder).unwrap();
            let file = folder.join("account{ABC}.oeaccount");
            std::fs::write(&file, &bytes).unwrap();
            let found = accounts(root.path(), Program::LiveMail);
            assert_eq!(found.len(), 1);
            let f = &found[0];
            assert_eq!((f.email.as_str(), f.name.as_deref()), ("jan@solcon.nl", Some("Jan & Ria")));
            assert_eq!((f.imap_host.as_deref(), f.imap_port), (Some("imap.solcon.nl"), Some(993)));
            assert_eq!((f.smtp_host.as_deref(), f.smtp_port), (Some("mail.solcon.nl"), Some(587)));
            assert_eq!(std::fs::read(&file).unwrap(), bytes, "the file itself is only read");
        }
    }

    #[test]
    fn a_saved_password_is_not_read() {
        let values = parse(XML);
        assert!(!format!("{values:?}").contains("01000000D08C9DDF"));
        assert!(WANTED.iter().all(|n| !n.to_lowercase().contains("password")));
    }

    #[test]
    fn a_newsgroup_or_a_damaged_file_gives_nothing() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("a.oeaccount"), "<MessageAccount><NNTP_Server type=\"SZ\">news.x.nl</NNTP_Server></MessageAccount>").unwrap();
        std::fs::write(root.path().join("b.oeaccount"), "<MessageAccount><SMTP_Email").unwrap();
        assert!(accounts(root.path(), Program::LiveMail).is_empty());
    }
}
