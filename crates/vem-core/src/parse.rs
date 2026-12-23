//! Turn raw RFC 5322 bytes into the fields the index and the reading pane need.

use mail_parser::{AddressList, MessageParser, PartKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Addr {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub email: String,
}

impl Addr {
    pub fn new(name: Option<&str>, email: &str) -> Self {
        Addr {
            name: name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_string),
            email: email.trim().to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentInfo {
    /// Index in the attachment list of the message; stable for the same bytes.
    pub index: usize,
    pub name: String,
    pub size: usize,
    pub mime: String,
    pub content_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedMail {
    pub subject: String,
    pub from: Addr,
    pub to: Vec<Addr>,
    pub cc: Vec<Addr>,
    pub reply_to: Vec<Addr>,
    /// Unix seconds; 0 when the message has no usable date.
    pub date: i64,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub text: Option<String>,
    pub html: Option<String>,
    pub preview: String,
    pub attachments: Vec<AttachmentInfo>,
    /// Lower-case addresses from Delivered-To, X-Original-To and the like: where the server
    /// delivered the message, also when that address is not in To or Cc (BCC, lists).
    pub delivered_to: Vec<String>,
    /// The newsletter or mailing list this message came from (decision 39), when it says so.
    pub list: Option<ListHeaders>,
}

/// What a newsletter or mailing list says about itself in its headers (decision 39,
/// `docs/mailing-lists.md`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListHeaders {
    /// One key per list within a mailbox: `id:` and the List-Id, or `from:` and the sender's
    /// address when the message only has List-Unsubscribe or Precedence: bulk.
    pub key: String,
    /// The list's name as its List-Id gives it; empty when it gives none.
    pub name: String,
    /// The first https (or http) address of List-Unsubscribe.
    pub unsub_web: Option<String>,
    /// The first mailto address of List-Unsubscribe, as written (with its ?subject=).
    pub unsub_mailto: Option<String>,
    /// RFC 8058: List-Unsubscribe-Post says One-Click over https, and the topmost
    /// Authentication-Results says a DKIM signature of the sender's domain, which covers both
    /// headers, passed. Holds the name of the server that wrote that verdict (its authserv-id):
    /// it only counts when that is the user's own provider (`docs/screens.md`, Safety), which the
    /// mailbox's settings tell, not the message.
    pub one_click_by: Option<String>,
}

/// One header's value as text on one line (folding undone).
fn header_text(h: &mail_parser::Header<'_>) -> String {
    let raw = String::from_utf8_lossy(h.raw_value());
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn named<'a>(msg: &'a mail_parser::Message<'_>, name: &str) -> impl Iterator<Item = String> + 'a {
    let name = name.to_string();
    msg.headers().iter().filter(move |h| h.raw_name().eq_ignore_ascii_case(&name)).map(|h| header_text(&h))
}

/// The parts between angle brackets: `<mailto:a@b>, <https://x>` gives both addresses.
fn bracketed(value: &str) -> Vec<String> {
    value
        .split('<')
        .skip(1)
        .filter_map(|part| part.split_once('>').map(|(inside, _)| inside.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect()
}

/// The domain after the last `@`, lower case.
fn domain_part(email: &str) -> String {
    email.rsplit('@').next().unwrap_or("").trim().trim_end_matches('>').to_lowercase()
}

/// Two domains belong to the same organisation: equal, or the same last two labels
/// (`mail.bol.com` and `bol.com`). Rough, and on the safe side for the one-click request: a
/// mismatch only means the screen offers the mail or the web page instead.
fn same_org(a: &str, b: &str) -> bool {
    let tail = |d: &str| d.rsplit('.').take(2).map(str::to_string).collect::<Vec<_>>();
    !a.is_empty() && !b.is_empty() && (a == b || (a.contains('.') && tail(a) == tail(b)))
}

/// A `name=value` tag of a DKIM-Signature or an Authentication-Results entry.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.split([';', ' '])
        .map(str::trim)
        .find_map(|t| {
            let (k, v) = t.split_once('=')?;
            k.trim().eq_ignore_ascii_case(name).then_some(v)
        })
        .map(|v| v.trim().trim_end_matches([';', ')']))
}

/// The verdict in the topmost Authentication-Results only (a sender can add more of these lower
/// down; the receiving provider puts its own on top): the name of the server that wrote it, and
/// the domains whose DKIM signature passed.
fn dkim_passed(msg: &mail_parser::Message<'_>) -> Option<(String, Vec<String>)> {
    let top = named(msg, "authentication-results").next()?;
    let mut parts = top.split(';').map(str::trim);
    let by = parts.next()?.split_whitespace().next()?.to_lowercase();
    if by.contains('=') {
        return None; // No server name at all: nothing tells whose verdict this is.
    }
    let passed = parts
        .filter(|r| r.to_ascii_lowercase().starts_with("dkim=pass"))
        .filter_map(|r| {
            tag(r, "header.d").map(str::to_string).or_else(|| tag(r, "header.i").map(domain_part)).map(|d| d.to_lowercase())
        })
        .collect();
    Some((by, passed))
}

/// Whether the server that wrote an Authentication-Results verdict belongs to the mailbox's own
/// provider: the same organisation as its IMAP server (`mx.solcon.nl` and `imap.solcon.nl`), or
/// Google's own name for its Gmail servers.
pub fn checked_by_own_provider(authserv_id: &str, imap_host: &str) -> bool {
    let a = authserv_id.trim().to_lowercase();
    let h = imap_host.trim().to_lowercase();
    let google = |d: &str| ["google.com", "gmail.com", "googlemail.com"].iter().any(|g| d == *g || d.ends_with(&format!(".{g}")));
    same_org(&a, &h) || (google(&a) && google(&h))
}

/// Whether a DKIM signature of one of `domains` signs both list headers (its `h=` tag).
fn signs_list_headers(msg: &mail_parser::Message<'_>, domains: &[String]) -> bool {
    named(msg, "dkim-signature").any(|sig| {
        let compact: String = sig.chars().filter(|c| !c.is_whitespace()).collect();
        let d = tag(&compact, "d").unwrap_or("").to_lowercase();
        let h = tag(&compact, "h").unwrap_or("").to_lowercase();
        let signed: Vec<&str> = h.split(':').collect();
        domains.contains(&d) && signed.contains(&"list-unsubscribe") && signed.contains(&"list-unsubscribe-post")
    })
}

/// The list headers of a message, or None when it is not list mail.
fn list_headers(msg: &mail_parser::Message<'_>, from: &Addr) -> Option<ListHeaders> {
    let list_id = named(msg, "list-id").next();
    let unsubscribe = named(msg, "list-unsubscribe").next();
    let bulk = named(msg, "precedence")
        .next()
        .is_some_and(|p| matches!(p.trim().to_ascii_lowercase().as_str(), "bulk" | "list"));
    let id_key = list_id.as_deref().and_then(|v| {
        bracketed(v).into_iter().next().or_else(|| {
            // A List-Id without brackets is broken, but its one word still names the list.
            let w = v.trim();
            (!w.is_empty() && !w.contains(' ')).then(|| w.to_string())
        })
    });
    let key = match (&id_key, unsubscribe.is_some() || bulk) {
        (Some(id), _) => format!("id:{}", id.to_lowercase()),
        (None, true) if !from.email.is_empty() => format!("from:{}", from.email.to_lowercase()),
        _ => return None,
    };
    let name = list_id
        .as_deref()
        .and_then(|v| v.split('<').next())
        .map(|n| n.trim().trim_matches('"').trim().to_string())
        .filter(|n| !n.is_empty() && id_key.as_deref() != Some(n.as_str()))
        .map(|n| decode_words(&n))
        .unwrap_or_default();
    let targets = unsubscribe.as_deref().map(bracketed).unwrap_or_default();
    let starts = |t: &String, p: &str| t.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p));
    let unsub_web = targets
        .iter()
        .find(|t| starts(t, "https://"))
        .or_else(|| targets.iter().find(|t| starts(t, "http://")))
        .cloned();
    let unsub_mailto = targets.iter().find(|t| starts(t, "mailto:")).cloned();
    let says_one_click =
        named(msg, "list-unsubscribe-post").any(|v| v.replace(' ', "").eq_ignore_ascii_case("List-Unsubscribe=One-Click"));
    let https = unsub_web.as_ref().is_some_and(|u| starts(u, "https://"));
    let one_click_by = if says_one_click && https {
        let from_domain = domain_part(&from.email);
        dkim_passed(msg).and_then(|(by, passed)| {
            let passed: Vec<String> = passed.into_iter().filter(|d| same_org(d, &from_domain)).collect();
            (!passed.is_empty() && signs_list_headers(msg, &passed)).then_some(by)
        })
    } else {
        None
    };
    Some(ListHeaders { key, name, unsub_web, unsub_mailto, one_click_by })
}

/// RFC 2047 words (`=?utf-8?q?...?=`) in a list name, decoded through the parser itself.
fn decode_words(s: &str) -> String {
    if !s.contains("=?") {
        return s.to_string();
    }
    let raw = format!("Subject: {s}\r\n\r\n");
    MessageParser::new()
        .parse(raw.as_bytes())
        .and_then(|m| m.subject().map(str::to_string))
        .unwrap_or_else(|| s.to_string())
}

/// Headers in which mail servers note the address a message was delivered to.
const DELIVERY_HEADERS: [&str; 5] = ["delivered-to", "x-original-to", "x-delivered-to", "envelope-to", "x-envelope-to"];

/// Every address in the delivery headers, lower case, without duplicates.
fn delivered_to(msg: &mail_parser::Message<'_>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for h in msg.headers().iter() {
        if !DELIVERY_HEADERS.iter().any(|n| h.raw_name().eq_ignore_ascii_case(n)) {
            continue;
        }
        let value = String::from_utf8_lossy(h.raw_value());
        for word in value.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
            let a = word.trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'')).to_lowercase();
            if a.contains('@') && crate::compose::valid_email(&a) && !out.contains(&a) {
                out.push(a);
            }
        }
    }
    out
}

pub const PREVIEW_LEN: usize = 200;

fn addrs(list: Option<AddressList<'_>>) -> Vec<Addr> {
    list.map(|l| {
        l.mailboxes()
            .filter_map(|m| m.address().map(|a| Addr::new(m.name(), a)))
            .collect()
    })
    .unwrap_or_default()
}

/// Parse a message. Never fails: damaged mail still gives whatever could be read.
pub fn parse(raw: &[u8]) -> ParsedMail {
    let parser = MessageParser::new();
    let Some(msg) = parser.parse(raw) else {
        return ParsedMail::default();
    };
    let from = addrs(msg.from()).into_iter().next().unwrap_or_default();
    let html = msg
        .html_body()
        .find(|p| matches!(p.kind(), PartKind::Html))
        .and_then(|p| p.text())
        .map(|c| c.into_owned());
    let text = {
        let parts: Vec<String> = msg
            .text_body()
            .filter(|p| matches!(p.kind(), PartKind::Text))
            .filter_map(|p| p.text().map(|c| c.into_owned()))
            .collect();
        if parts.is_empty() { None } else { Some(parts.join("\n")) }
    };
    let preview = msg
        .root()
        .body_preview(PREVIEW_LEN * 2)
        .map(|p| collapse_space(&p, PREVIEW_LEN))
        .unwrap_or_default();
    let attachments = msg
        .attachments()
        .enumerate()
        .map(|(index, part)| {
            let mime = part
                .content_type()
                .map(|ct| match ct.subtype() {
                    Some(sub) => format!("{}/{}", ct.ctype(), sub),
                    None => ct.ctype().to_string(),
                })
                .unwrap_or_else(|| "application/octet-stream".into())
                .to_ascii_lowercase();
            let name = part
                .attachment_name()
                .map(str::to_string)
                .or_else(|| part.nested().and_then(|n| n.subject().map(|s| format!("{s}.eml"))))
                .unwrap_or_else(|| format!("bijlage-{}", index + 1));
            AttachmentInfo {
                index,
                name: safe_file_name(&name),
                size: part.decoded_len(),
                mime,
                content_id: part.content_id().map(|c| c.trim_matches(['<', '>']).to_string()),
            }
        })
        .collect();
    let list = list_headers(&msg, &from);
    ParsedMail {
        subject: msg.subject().unwrap_or_default().trim().to_string(),
        list,
        from,
        to: addrs(msg.to()),
        cc: addrs(msg.cc()),
        reply_to: addrs(msg.reply_to()),
        date: msg.date().map(|d| d.to_timestamp()).unwrap_or(0),
        message_id: msg.message_id().map(str::to_string),
        in_reply_to: msg.in_reply_to().and_then(|l| l.first().map(str::to_string)),
        references: msg
            .references()
            .map(|l| l.iter().map(str::to_string).collect())
            .unwrap_or_default(),
        text,
        html,
        preview,
        attachments,
        delivered_to: delivered_to(&msg),
    }
}

/// The decoded bytes of one attachment, by its index in [`ParsedMail::attachments`].
pub fn attachment_bytes(raw: &[u8], index: usize) -> Option<Vec<u8>> {
    let parser = MessageParser::new();
    let msg = parser.parse(raw)?;
    let part = msg.attachments().nth(index)?;
    if part.is_message() {
        // A forwarded message: hand it out as the original .eml bytes.
        return part.nested().map(|n| n.raw().to_vec());
    }
    Some(part.decoded().into_owned())
}

/// Inline images referenced by `cid:`, for the reading pane: (content id, mime, bytes).
pub fn inline_images(raw: &[u8]) -> Vec<(String, String, Vec<u8>)> {
    let parser = MessageParser::new();
    let Some(msg) = parser.parse(raw) else { return Vec::new() };
    msg.parts()
        .filter_map(|p| {
            let cid = p.content_id()?.trim_matches(['<', '>']).to_string();
            let ct = p.content_type()?;
            if !ct.ctype().eq_ignore_ascii_case("image") {
                return None;
            }
            let mime = format!("image/{}", ct.subtype().unwrap_or("png")).to_ascii_lowercase();
            Some((cid, mime, p.decoded().into_owned()))
        })
        .collect()
}

fn collapse_space(s: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(max_chars);
    let mut last_space = true;
    for ch in s.chars() {
        if out.chars().count() >= max_chars {
            break;
        }
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim_end().to_string()
}

/// A file name that is safe to write on Windows: no path parts, no reserved characters.
pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "LPT1", "LPT2"];
    let stem = trimmed.split('.').next().unwrap_or("").to_ascii_uppercase();
    if trimmed.is_empty() || reserved.contains(&stem.as_str()) {
        format!("bijlage_{trimmed}")
    } else {
        trimmed.chars().take(150).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_headers_give_the_address_the_mail_came_in_on() {
        let raw = b"Delivered-To: <Info@Familie.nl>
X-Original-To: info@familie.nl, Oma@familie.nl
To: lijst@club.nl
Subject: x

hoi
";
        assert_eq!(parse(raw).delivered_to, ["info@familie.nl", "oma@familie.nl"]);
        assert!(parse(b"To: a@b.nl

x").delivered_to.is_empty());
    }

    /// Decision 39: a newsletter is known by its List-Id, else by List-Unsubscribe or
    /// Precedence: bulk and its sender; ordinary mail is no list mail.
    #[test]
    fn list_mail_is_recognised_by_its_headers() {
        let l = parse(b"From: Bol <nieuws@mail.bol.com>\r\nList-Id: \"Bol.com nieuws\" <NIEUWS.bol.com>\r\nList-Unsubscribe: <mailto:uit@bol.com?subject=uit>,\r\n <http://bol.com/x>, <https://bol.com/afmelden?u=1>\r\nSubject: x\r\n\r\nx")
            .list
            .unwrap();
        assert_eq!(l.key, "id:nieuws.bol.com");
        assert_eq!(l.name, "Bol.com nieuws");
        assert_eq!(l.unsub_web.as_deref(), Some("https://bol.com/afmelden?u=1"), "https before http");
        assert_eq!(l.unsub_mailto.as_deref(), Some("mailto:uit@bol.com?subject=uit"));
        assert_eq!(l.one_click_by, None);

        let l = parse(b"From: Club <Info@Club.nl>\r\nPrecedence: bulk\r\n\r\nx").list.unwrap();
        assert_eq!((l.key.as_str(), l.name.as_str(), l.unsub_web, l.unsub_mailto), ("from:info@club.nl", "", None, None));
        let l = parse(b"From: a@b.nl\r\nList-Id: =?utf-8?q?Caf=C3=A9_nieuws?= <cafe.b.nl>\r\n\r\nx").list.unwrap();
        assert_eq!(l.name, "Café nieuws");
        let l = parse(b"From: a@b.nl\r\nList-Id: <kaal.b.nl>\r\n\r\nx").list.unwrap();
        assert_eq!((l.key.as_str(), l.name.as_str()), ("id:kaal.b.nl", ""));

        assert_eq!(parse(b"From: oma@x.nl\r\nSubject: hoi\r\n\r\nx").list, None);
        assert_eq!(parse(b"From: oma@x.nl\r\nPrecedence: first-class\r\n\r\nx").list, None);
    }

    /// RFC 8058 one-click only when the receiving provider's verdict (the topmost
    /// Authentication-Results) says the sender's own DKIM signature passed and signed both headers.
    #[test]
    fn one_click_needs_a_signature_the_provider_checked() {
        let mail = |ar: &str, sig_d: &str, h: &str, from: &str| {
            format!(
                "{ar}DKIM-Signature: v=1; a=rsa-sha256; d={sig_d}; s=k;\r\n h=from:subject:\r\n {h}; bh=x; b=y\r\nFrom: {from}\r\nList-Unsubscribe: <https://bol.com/u?x=1>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n\r\nx"
            )
        };
        let good_ar = "Authentication-Results: mx.google.com;\r\n dkim=pass header.i=@mail.bol.com header.s=k;\r\n spf=pass\r\n";
        let both = "list-unsubscribe:list-unsubscribe-post";
        let one = |raw: String| parse(raw.as_bytes()).list.unwrap().one_click_by.is_some();
        let by = |raw: String| parse(raw.as_bytes()).list.unwrap().one_click_by;
        assert_eq!(by(mail(good_ar, "mail.bol.com", both, "Bol <nieuws@bol.com>")).as_deref(), Some("mx.google.com"));
        assert!(one(mail("Authentication-Results: mx; dkim=pass header.d=mail.bol.com\r\n", "mail.bol.com", both, "n@bol.com")));
        assert!(!one(mail("Authentication-Results: dkim=pass header.d=mail.bol.com\r\n", "mail.bol.com", both, "n@bol.com")), "no server name");
        assert!(!one(mail("", "mail.bol.com", both, "n@bol.com")), "no verdict from the provider");
        assert!(!one(mail(good_ar, "mail.bol.com", "list-unsubscribe", "n@bol.com")), "the Post header is not signed");
        assert!(!one(mail(good_ar, "mail.bol.com", both, "n@ing.nl")), "a signature of another domain than the sender's");
        assert!(!one(mail("Authentication-Results: mx; dkim=fail header.d=mail.bol.com\r\n", "mail.bol.com", both, "n@bol.com")));
        // Only the top one counts: a pass the sender wrote lower down is not believed.
        let forged = "Authentication-Results: mx; dkim=none\r\nAuthentication-Results: mx; dkim=pass header.d=mail.bol.com\r\n";
        assert!(!one(mail(forged, "mail.bol.com", both, "n@bol.com")));
        let plain_http = mail(good_ar, "mail.bol.com", both, "n@bol.com").replace("https://", "http://");
        assert!(!one(plain_http), "never over plain http");
    }

    /// The verdict counts only when it is the mailbox's own provider's (docs/screens.md, Safety).
    #[test]
    fn the_verdict_must_come_from_the_own_provider() {
        assert!(checked_by_own_provider("mx.google.com", "imap.gmail.com"));
        assert!(checked_by_own_provider("mx.solcon.nl", "imap.solcon.nl"));
        assert!(checked_by_own_provider("solcon.nl", "mail.solcon.nl"));
        assert!(!checked_by_own_provider("mx.google.com", "imap.solcon.nl"), "Google's verdict in a Solcon mailbox was written by the sender");
        assert!(!checked_by_own_provider("mx", "imap.solcon.nl"));
        assert!(!checked_by_own_provider("evil-solcon.nl", "imap.solcon.nl"));
    }

    const SAMPLE: &[u8] = b"From: =?utf-8?q?Jan_de_Vr=C3=AFes?= <jan@example.nl>\r\n\
To: Ann <ann@example.com>, bob@example.com\r\n\
Subject: Verjaardag\r\n\
Date: Mon, 16 Nov 2026 10:00:00 +0100\r\n\
Message-ID: <abc@example.nl>\r\n\
References: <r1@x> <r2@x>\r\n\
In-Reply-To: <r2@x>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=b\r\n\
\r\n\
--b\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Hallo   allemaal,\r\nTot zaterdag!\r\n\
--b\r\n\
Content-Type: image/jpeg; name=\"../foto:1.jpg\"\r\n\
Content-Disposition: attachment; filename=\"../foto:1.jpg\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
/9j/4AAQ\r\n\
--b--\r\n";

    #[test]
    fn parses_headers_and_body() {
        let p = parse(SAMPLE);
        assert_eq!(p.subject, "Verjaardag");
        assert_eq!(p.from, Addr::new(Some("Jan de Vrïes"), "jan@example.nl"));
        assert_eq!(p.to.len(), 2);
        assert_eq!(p.to[1].email, "bob@example.com");
        assert_eq!(p.message_id.as_deref(), Some("abc@example.nl"));
        assert_eq!(p.in_reply_to.as_deref(), Some("r2@x"));
        assert_eq!(p.references, vec!["r1@x", "r2@x"]);
        assert!(p.text.unwrap().contains("Tot zaterdag"));
        assert_eq!(p.preview, "Hallo allemaal, Tot zaterdag!");
        assert!(p.date > 1_700_000_000);
    }

    #[test]
    fn attachments_get_safe_names_and_bytes() {
        let p = parse(SAMPLE);
        assert_eq!(p.attachments.len(), 1);
        assert_eq!(p.attachments[0].name, "foto_1.jpg");
        assert_eq!(p.attachments[0].mime, "image/jpeg");
        let bytes = attachment_bytes(SAMPLE, 0).unwrap();
        assert_eq!(&bytes[..3], &[0xff, 0xd8, 0xff]);
    }

    #[test]
    fn garbage_does_not_panic() {
        let p = parse(b"\x00\x01 not a mail");
        assert!(p.subject.is_empty() || !p.subject.is_empty());
    }

    #[test]
    fn reserved_names_are_prefixed() {
        assert_eq!(safe_file_name("CON.txt"), "bijlage_CON.txt");
        assert_eq!(safe_file_name("a\\b\\c.pdf"), "c.pdf");
    }
}
