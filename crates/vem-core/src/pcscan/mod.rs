//! What the mail programs already on this PC know (decision 40, docs/pc-scan.md): the e-mail
//! addresses and servers of Outlook, the new Outlook, Windows Live Mail, Windows Mail and Outlook
//! Express, and where their old mail lies.
//!
//! Everything here only reads, and nothing leaves the PC. Passwords those programs saved are never
//! read: only the values named in `registry::WANTED` and `livemail::WANTED` are looked at.

mod livemail;
mod outlook;
pub mod registry;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::log;

/// The mail program an address was found in; the screens have the words for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Program {
    Outlook,
    NewOutlook,
    LiveMail,
    WindowsMail,
    OutlookExpress,
}

/// One mailbox as another program on this PC has it. Hosts are cleaned up (`clean_host`); a
/// server without encryption is no reason to drop it, since our own lookup decides how to connect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub email: String,
    pub name: Option<String>,
    pub program: Program,
    pub imap_host: Option<String>,
    pub pop_host: Option<String>,
    pub smtp_host: Option<String>,
    pub imap_port: Option<u16>,
    pub smtp_port: Option<u16>,
    pub username: Option<String>,
    pub smtp_username: Option<String>,
}

impl Found {
    fn has_server(&self) -> bool {
        self.imap_host.is_some() || self.pop_host.is_some()
    }
}

/// What the screens get: no server names, those are not for this user (docs/screens.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundAccount {
    pub email: String,
    pub name: Option<String>,
    pub program: Program,
}

/// The addresses other programs on this PC use, without the ones in `known` (already added).
pub fn accounts(known: &[String]) -> Vec<FoundAccount> {
    let known: HashSet<String> = known.iter().map(|k| k.trim().to_lowercase()).collect();
    let found = scan();
    log::event("pcscan.accounts", &[("found", &found.len().to_string())]);
    found
        .into_iter()
        .filter(|f| !known.contains(&f.email.to_lowercase()))
        .map(|f| FoundAccount { email: f.email, name: f.name, program: f.program })
        .collect()
}

/// The mailbox of this address as another program has it, for the settings lookup.
pub fn account_for(email: &str) -> Option<Found> {
    let wanted = email.trim().to_lowercase();
    scan().into_iter().find(|f| f.email.to_lowercase() == wanted)
}

/// Every mailbox found, each address once.
fn scan() -> Vec<Found> {
    let mut all = Vec::new();
    for profiles in registry::outlook_profiles() {
        all.extend(outlook::accounts(&profiles));
    }
    for (root, program) in live_mail_roots() {
        all.extend(livemail::accounts(&root, program));
    }
    for accounts in registry::account_managers() {
        all.extend(outlook::account_manager(&accounts));
    }
    if let Some(local) = local_app_data() {
        all.extend(new_outlook(&local.join("Microsoft").join("Olk").join("UserSettings.json")));
    }
    each_once(all)
}

/// One entry per address. One with a server wins from one without; else the first stays.
fn each_once(all: Vec<Found>) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for f in all {
        match out.iter().position(|o| o.email.eq_ignore_ascii_case(&f.email)) {
            None => out.push(f),
            Some(i) if !out[i].has_server() && f.has_server() => {
                let name = f.name.clone().or_else(|| out[i].name.clone());
                out[i] = Found { name, ..f };
            }
            Some(_) => {}
        }
    }
    out
}

/// The new Outlook keeps only the address on the PC (`Identities.IdentityMap`); the servers are
/// in Microsoft's cloud, so our own lookup finds those.
fn new_outlook(settings: &Path) -> Vec<Found> {
    let Some(text) = read_small(settings) else { return Vec::new() };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { return Vec::new() };
    let Some(map) = json.pointer("/Identities/IdentityMap").and_then(|m| m.as_object()) else { return Vec::new() };
    map.keys()
        .filter_map(|k| clean_email(k))
        .map(|email| Found {
            email,
            name: None,
            program: Program::NewOutlook,
            imap_host: None,
            pop_host: None,
            smtp_host: None,
            imap_port: None,
            smtp_port: None,
            username: None,
            smtp_username: None,
        })
        .collect()
}

// ---- old mail ----------------------------------------------------------------------------

/// The PST files Outlook's profiles point at, wherever they lie (another disk, OneDrive).
pub fn outlook_files() -> Vec<PathBuf> {
    registry::outlook_profiles().iter().flat_map(outlook::pst_paths).collect()
}

/// The mail folders of Windows Live Mail and Vista's Windows Mail: the place in the registry
/// first (it can be moved), then the usual one. Only folders that exist, each once.
pub fn live_mail_roots() -> Vec<(PathBuf, Program)> {
    let local = local_app_data();
    let mut out: Vec<(PathBuf, Program)> = Vec::new();
    for (name, program) in [("Windows Live Mail", Program::LiveMail), ("Windows Mail", Program::WindowsMail)] {
        let usual = local.as_ref().map(|l| l.join("Microsoft").join(name));
        for path in registry::store_root(name).into_iter().chain(usual) {
            if path.is_dir() && !out.iter().any(|(p, _)| same_path(p, &path)) {
                out.push((path, program));
            }
        }
    }
    out
}

/// Windows paths do not tell capitals apart, and a stored folder often ends in a backslash.
pub fn same_path(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    plain(a) == plain(b)
}

fn local_app_data() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

// ---- values from other programs: checked before use --------------------------------------

/// A settings file of another program: at most 1 MB, UTF-8 or UTF-16 with its byte order mark.
fn read_small(path: &Path) -> Option<String> {
    const MAX_BYTES: u64 = 1024 * 1024;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let (text, _, _) = encoding_rs::UTF_8.decode(&bytes);
    Some(text.into_owned())
}

/// A whole e-mail address, or nothing.
fn clean_email(value: &str) -> Option<String> {
    let v = value.trim();
    let ok = crate::lookup::domain_of(v).is_some()
        && v.matches('@').count() == 1
        && !v.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | ',' | ';'));
    ok.then(|| v.to_string())
}

/// A server name on the internet. An address in digits is dropped: a certificate never matches
/// it, and old virus scanners put `127.0.0.1` here to read the mail in between.
fn clean_host(value: &str) -> Option<String> {
    let v = value.trim().trim_end_matches('.').to_ascii_lowercase();
    let ok = v.contains('.')
        && v.len() <= 253
        && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        && !v.split('.').any(str::is_empty)
        && v.rsplit('.').next().is_some_and(|tld| !tld.chars().all(|c| c.is_ascii_digit()));
    ok.then_some(v)
}

/// A name or user name: one line, not empty.
fn clean_text(value: &str) -> Option<String> {
    let v = value.trim();
    (!v.is_empty() && v.chars().count() <= 200 && !v.chars().any(char::is_control)).then(|| v.to_string())
}

/// The name the user goes by there; many programs fill in the address itself, which is no name.
fn clean_name(value: &str) -> Option<String> {
    clean_text(value).filter(|n| !n.contains('@'))
}

/// The fields of one mailbox in the words of the program; `get` gives a field's value.
struct Fields<'a> {
    email: &'a [&'a str],
    name: &'a [&'a str],
    imap_host: &'a str,
    pop_host: &'a str,
    smtp_host: &'a str,
    imap_port: &'a str,
    smtp_port: &'a str,
    imap_user: &'a [&'a str],
    pop_user: &'a [&'a str],
    smtp_user: &'a [&'a str],
}

impl Fields<'_> {
    fn read(&self, program: Program, get: &dyn Fn(&str) -> Option<String>) -> Option<Found> {
        let first = |names: &[&str], clean: fn(&str) -> Option<String>| names.iter().find_map(|n| get(n).and_then(|v| clean(&v)));
        let host = |name: &str| get(name).and_then(|v| clean_host(&v));
        let port = |name: &str| get(name).and_then(|v| v.parse::<u16>().ok()).filter(|p| *p > 0);
        let imap_host = host(self.imap_host);
        let users = if imap_host.is_some() { self.imap_user } else { self.pop_user };
        Some(Found {
            email: first(self.email, clean_email)?,
            name: first(self.name, clean_name),
            program,
            pop_host: host(self.pop_host),
            smtp_host: host(self.smtp_host),
            imap_port: port(self.imap_port),
            smtp_port: port(self.smtp_port),
            username: first(users, clean_text),
            smtp_username: first(self.smtp_user, clean_text),
            imap_host,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(email: &str, imap: Option<&str>, program: Program) -> Found {
        Found {
            email: email.into(),
            name: None,
            program,
            imap_host: imap.map(Into::into),
            pop_host: None,
            smtp_host: None,
            imap_port: None,
            smtp_port: None,
            username: None,
            smtp_username: None,
        }
    }

    #[test]
    fn hosts_of_virus_scanners_and_rubbish_are_dropped() {
        assert_eq!(clean_host(" IMAP.Solcon.nl. "), Some("imap.solcon.nl".into()));
        for bad in ["127.0.0.1", "localhost", "10.0.0.5", "", "imap..nl", "imap.x.nl/evil", "imap x.nl", "user@imap.x.nl"] {
            assert_eq!(clean_host(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_whole_addresses_count() {
        assert_eq!(clean_email(" jan@solcon.nl "), Some("jan@solcon.nl".into()));
        for bad in ["Outlook Address Book", "jan", "jan@solcon", "a@b.nl; c@d.nl", "Jan <jan@x.nl>", "a@b@c.nl"] {
            assert_eq!(clean_email(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_address_shows_once_and_the_entry_with_a_server_wins() {
        let all = each_once(vec![
            found("Jan@solcon.nl", None, Program::NewOutlook),
            Found { name: Some("Jan".into()), ..found("jan@solcon.nl", Some("imap.solcon.nl"), Program::Outlook) },
            found("jan@solcon.nl", Some("imap.other.nl"), Program::LiveMail),
        ]);
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].program, all[0].imap_host.as_deref()), (Program::Outlook, Some("imap.solcon.nl")));
    }

    #[test]
    fn the_new_outlook_gives_its_addresses() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("UserSettings.json");
        std::fs::write(&file, "\u{feff}{\"Identities\":{\"IdentityMap\":{\"ria@gmail.com\":\"id-1\",\"geen adres\":\"id-2\"}}}").unwrap();
        let all = new_outlook(&file);
        assert_eq!(all.iter().map(|f| f.email.as_str()).collect::<Vec<_>>(), ["ria@gmail.com"]);
        std::fs::write(&file, "{ kapot").unwrap();
        assert!(new_outlook(&file).is_empty());
        assert!(new_outlook(&dir.path().join("weg.json")).is_empty());
    }

    #[test]
    fn paths_compare_as_windows_does() {
        assert!(same_path(Path::new(r"C:\Users\Jan\Mail\"), Path::new(r"c:\users\jan\mail")));
        assert!(!same_path(Path::new(r"C:\a"), Path::new(r"C:\b")));
    }
}
