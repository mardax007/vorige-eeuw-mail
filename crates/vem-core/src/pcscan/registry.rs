//! The few registry values the scan needs, read into plain data so the readers on top of it are
//! tested without a registry. Only names in `WANTED` are ever read: a saved password is not.

use std::collections::HashMap;
use std::path::PathBuf;

/// Every value the scan may read, in lower case. No password value belongs in this list.
pub const WANTED: &[&str] = &[
    "account name",
    "email",
    "display name",
    "imap server",
    "imap port",
    "imap user",
    "imap user name",
    "pop3 server",
    "pop3 user",
    "pop3 user name",
    "smtp server",
    "smtp port",
    "smtp user",
    "smtp user name",
    "smtp display name",
    "smtp email address",
    // The path of a PST in an Outlook profile (PR_PST_PATH), as Unicode and as ANSI.
    PST_PATH,
    PST_PATH_ANSI,
];
pub const PST_PATH: &str = "001f6700";
pub const PST_PATH_ANSI: &str = "001e6700";

/// Deep enough for an Outlook profile (profile, section, account), and no deeper.
#[cfg(windows)]
const PROFILE_DEPTH: usize = 3;
#[cfg(windows)]
const ACCOUNTS_DEPTH: usize = 1;

/// One registry key with its wanted values (names in lower case) and the keys below it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Key {
    pub values: HashMap<String, String>,
    pub keys: Vec<(String, Key)>,
}

impl Key {
    pub fn value(&self, name: &str) -> Option<String> {
        self.values.get(&name.to_ascii_lowercase()).cloned()
    }

    pub fn key(&self, name: &str) -> Option<&Key> {
        self.keys.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, k)| k)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Binary,
    Number,
}

/// A value as text. Outlook writes its text as text or, in older versions, as UTF-16 bytes in a
/// binary value; ANSI properties (`001e…`) are in the PC's old code page.
pub fn decode(name: &str, kind: Kind, bytes: &[u8]) -> Option<String> {
    let text = match kind {
        Kind::Number => u32::from_le_bytes(bytes.try_into().ok()?).to_string(),
        Kind::Binary if name.to_ascii_lowercase().starts_with("001e") => {
            encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned()
        }
        Kind::Text | Kind::Binary => {
            let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
            String::from_utf16(&units).ok()?
        }
    };
    let text = text.split('\0').next().unwrap_or_default().trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// `%USERPROFILE%\Mail` with the names filled in; an unknown name stays as it is.
pub fn expand(path: &str, lookup: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else { break };
        let name = &rest[start + 1..start + 1 + len];
        out.push_str(&rest[..start]);
        match lookup(name).filter(|_| !name.is_empty()) {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out + rest
}

#[cfg(windows)]
mod windows {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, RegType};

    const OFFICE: &str = r"Software\Microsoft\Office";
    /// Outlook 2010 and older.
    const OLD_PROFILES: &[&str] = &[
        r"Software\Microsoft\Windows NT\CurrentVersion\Windows Messaging Subsystem\Profiles",
        r"Software\Microsoft\Windows Messaging Subsystem\Profiles",
    ];
    /// Outlook Express, and Outlook 98 to 2000.
    const ACCOUNT_MANAGERS: &[&str] = &[
        r"Software\Microsoft\Internet Account Manager\Accounts",
        r"Software\Microsoft\Office\Outlook\OMI Account Manager\Accounts",
    ];
    /// A damaged registry must not keep the screen waiting.
    const MAX_KEYS: usize = 2000;
    const MAX_VALUE_BYTES: usize = 4096;

    fn open(path: &str) -> Option<RegKey> {
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(path, KEY_READ).ok()
    }

    fn text(key: &RegKey, name: &str) -> Option<String> {
        let raw = key.get_raw_value(name).ok()?;
        let kind = match raw.vtype {
            RegType::REG_SZ | RegType::REG_EXPAND_SZ => Kind::Text,
            RegType::REG_BINARY => Kind::Binary,
            RegType::REG_DWORD => Kind::Number,
            _ => return None,
        };
        if raw.bytes.len() > MAX_VALUE_BYTES {
            return None;
        }
        decode(name, kind, &raw.bytes)
    }

    fn load(key: &RegKey, depth: usize, left: &mut usize) -> Key {
        let values = WANTED.iter().filter_map(|n| Some((n.to_string(), text(key, n)?))).collect();
        let mut keys = Vec::new();
        if depth > 0 {
            for name in key.enum_keys().flatten() {
                if *left == 0 {
                    break;
                }
                *left -= 1;
                if let Ok(sub) = key.open_subkey_with_flags(&name, KEY_READ) {
                    keys.push((name, load(&sub, depth - 1, left)));
                }
            }
        }
        Key { values, keys }
    }

    /// A key below HKEY_CURRENT_USER, its wanted values and `depth` levels below it.
    pub fn read(path: &str, depth: usize) -> Option<Key> {
        let mut left = MAX_KEYS;
        Some(load(&open(path)?, depth, &mut left))
    }

    pub fn outlook_profiles() -> Vec<Key> {
        let versions = open(OFFICE).map(|k| k.enum_keys().flatten().collect::<Vec<_>>()).unwrap_or_default();
        let mut paths: Vec<String> = versions.iter().map(|v| format!(r"{OFFICE}\{v}\Outlook\Profiles")).collect();
        // The newest version first ("16.0" before "15.0"): its settings are the ones in use.
        paths.sort_by(|a, b| b.cmp(a));
        paths.extend(OLD_PROFILES.iter().map(|p| p.to_string()));
        paths.iter().filter_map(|p| read(p, PROFILE_DEPTH)).collect()
    }

    pub fn account_managers() -> Vec<Key> {
        ACCOUNT_MANAGERS.iter().filter_map(|p| read(p, ACCOUNTS_DEPTH)).collect()
    }

    fn folder(key: &str, value: &str) -> Option<PathBuf> {
        let path = text(&open(key)?, value)?;
        Some(PathBuf::from(expand(&path, &|n| std::env::var(n).ok())))
    }

    pub fn store_root(program: &str) -> Option<PathBuf> {
        folder(&format!(r"Software\Microsoft\{program}"), "Store Root")
    }

    pub fn documents() -> Option<PathBuf> {
        folder(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", "Personal")
    }
}

#[cfg(windows)]
pub use windows::{account_managers, documents, outlook_profiles, read, store_root};

/// Only Windows has these programs; on a phone nothing is found.
#[cfg(not(windows))]
mod nothing {
    use super::*;

    pub fn outlook_profiles() -> Vec<Key> {
        Vec::new()
    }
    pub fn account_managers() -> Vec<Key> {
        Vec::new()
    }
    pub fn store_root(_program: &str) -> Option<PathBuf> {
        None
    }
    pub fn documents() -> Option<PathBuf> {
        None
    }
}

#[cfg(not(windows))]
pub use nothing::{account_managers, documents, outlook_profiles, store_root};

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str) -> Vec<u8> {
        s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn text_comes_out_of_text_binary_and_ansi_values() {
        assert_eq!(decode("Email", Kind::Text, &utf16("jan@solcon.nl")), Some("jan@solcon.nl".into()));
        assert_eq!(decode("Email", Kind::Binary, &utf16("jan@solcon.nl")), Some("jan@solcon.nl".into()));
        assert_eq!(decode("001e6700", Kind::Binary, b"D:\\Mail\\Andr\xe9.pst\0"), Some("D:\\Mail\\André.pst".into()));
        assert_eq!(decode("IMAP Port", Kind::Number, &993u32.to_le_bytes()), Some("993".into()));
        assert_eq!(decode("IMAP Port", Kind::Number, &[1, 2]), None);
        assert_eq!(decode("Email", Kind::Text, &utf16("")), None);
    }

    #[test]
    fn no_password_is_ever_asked_for() {
        assert!(WANTED.iter().all(|n| !n.contains("password")), "{WANTED:?}");
        assert!(WANTED.iter().all(|n| *n == n.to_ascii_lowercase()));
    }

    #[test]
    fn names_between_percent_signs_are_filled_in() {
        let env = |n: &str| (n == "USERPROFILE").then(|| r"C:\Users\Jan".to_string());
        assert_eq!(expand(r"%USERPROFILE%\Mail", &env), r"C:\Users\Jan\Mail");
        assert_eq!(expand(r"%WEG%\Mail 100%", &env), r"%WEG%\Mail 100%");
        assert_eq!(expand(r"D:\Mail", &env), r"D:\Mail");
    }

    /// A made-up Outlook profile in a key of our own, removed again afterwards.
    #[cfg(windows)]
    #[test]
    fn a_real_registry_key_reads_without_its_password() {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, RegType};
        struct Gone(String);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.0);
            }
        }
        let root = format!(r"Software\vem-core-test-{}", uuid::Uuid::new_v4().simple());
        let _gone = Gone(root.clone());
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (account, _) =
            hkcu.create_subkey(format!(r"{root}\Outlook\9375CFF0413111d3B88A00104B2A6676\00000002")).unwrap();
        let raw = |bytes: Vec<u8>| winreg::RegValue { bytes: bytes.into(), vtype: RegType::REG_BINARY };
        account.set_raw_value("Email", &raw(utf16("jan@solcon.nl"))).unwrap();
        account.set_raw_value("IMAP Password", &raw(b"\x02geheim".to_vec())).unwrap();
        account.set_value("IMAP Server", &"imap.solcon.nl").unwrap();
        account.set_value("IMAP Port", &993u32).unwrap();
        let profiles = read(&root, PROFILE_DEPTH).unwrap();
        let found = crate::pcscan::outlook::accounts(&profiles);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].email.as_str(), found[0].imap_port), ("jan@solcon.nl", Some(993)));
        assert!(!format!("{profiles:?}").to_lowercase().contains("password"));
    }
}
