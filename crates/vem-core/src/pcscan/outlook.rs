//! Outlook's profiles, and the older account list of Outlook Express, as `registry::Key`s.

use std::path::PathBuf;

use super::registry::{Key, PST_PATH, PST_PATH_ANSI};
use super::{Fields, Found, Program};

/// The section of a profile that holds its e-mail accounts, the same in every Outlook.
const ACCOUNTS_SECTION: &str = "9375CFF0413111d3B88A00104B2A6676";

/// Outlook's names, and Outlook Express's where they differ.
const FIELDS: Fields<'static> = Fields {
    // A Microsoft 365 account has no "Email", only its address as "Account Name".
    email: &["Email", "SMTP Email Address", "Account Name"],
    name: &["Display Name", "SMTP Display Name"],
    imap_host: "IMAP Server",
    pop_host: "POP3 Server",
    smtp_host: "SMTP Server",
    imap_port: "IMAP Port",
    smtp_port: "SMTP Port",
    imap_user: &["IMAP User", "IMAP User Name"],
    pop_user: &["POP3 User", "POP3 User Name"],
    smtp_user: &["SMTP User", "SMTP User Name"],
};

/// The accounts of every profile below a "Profiles" key.
pub fn accounts(profiles: &Key) -> Vec<Found> {
    profiles
        .keys
        .iter()
        .filter_map(|(_, profile)| profile.key(ACCOUNTS_SECTION))
        .flat_map(|section| &section.keys)
        .filter_map(|(_, k)| FIELDS.read(Program::Outlook, &|n| k.value(n)))
        .collect()
}

/// The accounts below an "Accounts" key of Outlook Express.
pub fn account_manager(accounts: &Key) -> Vec<Found> {
    accounts.keys.iter().filter_map(|(_, k)| FIELDS.read(Program::OutlookExpress, &|n| k.value(n))).collect()
}

/// The PST files the profiles below a "Profiles" key point at.
pub fn pst_paths(profiles: &Key) -> Vec<PathBuf> {
    profiles
        .keys
        .iter()
        .flat_map(|(_, profile)| &profile.keys)
        .filter_map(|(_, section)| section.value(PST_PATH).or_else(|| section.value(PST_PATH_ANSI)))
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(values: &[(&str, &str)], keys: Vec<(&str, Key)>) -> Key {
        Key {
            values: values.iter().map(|(n, v)| (n.to_ascii_lowercase(), v.to_string())).collect(),
            keys: keys.into_iter().map(|(n, k)| (n.to_string(), k)).collect(),
        }
    }

    fn profile(accounts: Vec<(&str, Key)>) -> Key {
        key(&[], vec![("Outlook", key(&[], vec![(ACCOUNTS_SECTION, key(&[], accounts))]))])
    }

    #[test]
    fn imap_pop_and_microsoft_accounts_come_out_and_the_address_book_does_not() {
        let found = accounts(&profile(vec![
            ("00000001", key(&[("Account Name", "Outlook Address Book")], vec![])),
            (
                "00000002",
                key(
                    &[
                        ("Account Name", "Solcon"),
                        ("Email", "jan@solcon.nl"),
                        ("Display Name", "Jan de Vries"),
                        ("IMAP Server", "imap.solcon.nl"),
                        ("IMAP User", "jdevries"),
                        ("SMTP Server", "mail.solcon.nl"),
                        ("SMTP Port", "587"),
                    ],
                    vec![],
                ),
            ),
            ("00000003", key(&[("Email", "ria@familie.nl"), ("POP3 Server", "pop.hoster.nl"), ("POP3 User", "ria")], vec![])),
            ("00000004", key(&[("Account Name", "werk@bedrijf.nl")], vec![])),
        ]));
        assert_eq!(found.iter().map(|f| f.email.as_str()).collect::<Vec<_>>(), ["jan@solcon.nl", "ria@familie.nl", "werk@bedrijf.nl"]);
        assert_eq!(found[0].name.as_deref(), Some("Jan de Vries"));
        assert_eq!((found[0].username.as_deref(), found[0].smtp_port), (Some("jdevries"), Some(587)));
        assert_eq!((found[1].pop_host.as_deref(), found[1].username.as_deref()), (Some("pop.hoster.nl"), Some("ria")));
        assert!(!found[2].has_server());
    }

    #[test]
    fn outlook_express_uses_its_own_names() {
        let found = account_manager(&key(
            &[],
            vec![(
                "00000001",
                key(
                    &[
                        ("SMTP Email Address", "opa@hetnet.nl"),
                        ("SMTP Display Name", "Opa"),
                        ("POP3 Server", "pop.hetnet.nl"),
                        ("POP3 User Name", "opa"),
                    ],
                    vec![],
                ),
            )],
        ));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].program, found[0].username.as_deref()), (Program::OutlookExpress, Some("opa")));
    }

    #[cfg(windows)]
    #[test]
    fn pst_files_of_a_profile() {
        let k = key(
            &[],
            vec![(
                "Outlook",
                key(
                    &[],
                    vec![
                        ("aa", key(&[(PST_PATH, r"D:\Mail\Oud.pst")], vec![])),
                        ("bb", key(&[(PST_PATH_ANSI, r"C:\Oud\a.pst")], vec![])),
                        ("cc", key(&[(PST_PATH, "los.pst")], vec![])),
                    ],
                ),
            )],
        );
        assert_eq!(pst_paths(&k), [PathBuf::from(r"D:\Mail\Oud.pst"), PathBuf::from(r"C:\Oud\a.pst")]);
    }
}
