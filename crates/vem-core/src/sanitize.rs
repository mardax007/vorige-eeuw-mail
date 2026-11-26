//! Making HTML mail safe to show, and the warnings shown above a message (docs/screens.md).
//!
//! The frame on screen is sandboxed with a strict CSP as well; this is the first wall, not the only.
//! Here: scripts, forms, frames and event handlers go; pictures from the internet are removed
//! until the user allows them; pictures inside the message (cid:) become data: URLs; links open
//! in a new window, which the shell catches and sends to the system browser.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use base64::Engine;

use crate::model::{MailWarning, WarningKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanHtml {
    pub html: String,
    pub has_remote_images: bool,
}

const EXTRA_TAGS: &[&str] = &["center", "font", "span", "div", "table", "thead", "tbody", "tfoot", "tr", "td", "th", "caption", "col", "colgroup"];
const GENERIC_ATTRS: &[&str] = &["style", "align", "valign", "bgcolor", "width", "height", "border", "dir", "class"];
const STYLE_PROPERTIES: &[&str] = &[
    "color", "background-color", "font", "font-family", "font-size", "font-style", "font-weight",
    "text-align", "text-decoration", "text-indent", "text-transform", "line-height", "letter-spacing",
    "white-space", "vertical-align", "margin", "margin-top", "margin-right", "margin-bottom",
    "margin-left", "padding", "padding-top", "padding-right", "padding-bottom", "padding-left",
    "border", "border-top", "border-right", "border-bottom", "border-left", "border-color",
    "border-style", "border-width", "border-radius", "border-collapse", "border-spacing", "width",
    "height", "max-width", "min-width", "max-height", "min-height", "display", "table-layout",
    "list-style-type", "direction",
    // What newsletters hide their preview line with (the line a mail program shows in its list).
    // Without these the line showed on screen, one letter wide (LinkedIn, 23 November 2026).
    // They can only hide or clip; `position` stays out, so nothing can be laid over other text.
    "overflow", "overflow-x", "overflow-y", "visibility", "opacity",
];

/// Clean an HTML body. `inline` is the message's cid images: (content id, mime, bytes).
pub fn clean_html(html: &str, inline: &[(String, String, Vec<u8>)], allow_remote: bool) -> CleanHtml {
    let b64 = base64::engine::general_purpose::STANDARD;
    let cids: HashMap<String, String> = inline
        .iter()
        .map(|(cid, mime, bytes)| (cid.to_ascii_lowercase(), format!("data:{mime};base64,{}", b64.encode(bytes))))
        .collect();
    let remote_seen = Arc::new(Mutex::new(false));
    let seen = remote_seen.clone();

    let mut builder = ammonia::Builder::default();
    builder
        .add_tags(EXTRA_TAGS)
        .add_generic_attributes(GENERIC_ATTRS)
        .add_tag_attributes("font", &["color", "face", "size"])
        .add_tag_attributes("td", &["colspan", "rowspan", "nowrap"])
        .add_tag_attributes("th", &["colspan", "rowspan"])
        .add_tag_attributes("table", &["cellpadding", "cellspacing"])
        .add_tag_attributes("img", &["width", "height"])
        .url_schemes(HashSet::from(["http", "https", "mailto", "cid", "data"]))
        .url_relative(ammonia::UrlRelative::Deny)
        .filter_style_properties(STYLE_PROPERTIES.iter().copied().collect())
        .link_rel(Some("noopener noreferrer"))
        .set_tag_attribute_value("a", "target", "_blank")
        .attribute_filter(move |element, attribute, value| {
            let v = value.trim();
            let lower = v.to_ascii_lowercase();
            match (element, attribute) {
                ("img", "src") => {
                    if let Some(cid) = lower.strip_prefix("cid:") {
                        return cids.get(cid).map(|d| d.clone().into());
                    }
                    if lower.starts_with("data:image/") {
                        return Some(value.into());
                    }
                    if lower.starts_with("https://") || lower.starts_with("http://") {
                        *seen.lock().unwrap_or_else(|e| e.into_inner()) = true;
                        // Plain http pictures would load without TLS; the frame only allows https.
                        return (allow_remote && lower.starts_with("https://")).then(|| value.into());
                    }
                    None
                }
                ("a", "href") => {
                    // Never a link to this computer: on a phone a tapped link leads the app's own
                    // window, and the app itself lives at tauri.localhost.
                    let local = host_of(&lower).is_some_and(|h| is_local_host(&h));
                    (!local && (lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")))
                        .then(|| value.into())
                }
                (_, "src" | "href") => None,
                (_, "class") => None,
                (_, "style") => Some(safe_style(v).into()),
                _ => Some(value.into()),
            }
        });
    let html = builder.clean(html).to_string();
    let has_remote_images = *remote_seen.lock().unwrap_or_else(|e| e.into_inner());
    CleanHtml { html, has_remote_images }
}

/// This computer or phone itself: localhost, any *.localhost name, and loopback addresses.
fn is_local_host(host: &str) -> bool {
    let host = host.trim_end_matches('.');
    host == "localhost"
        || host.ends_with(".localhost")
        || host.starts_with("127.")
        || host == "[::1]"
        || host == "0.0.0.0"
}

/// A style attribute without the declarations that could load something or run code: `url()`,
/// `image-set()`, old `expression()`, and CSS escapes that could spell those. The CSP blocks such
/// loads as well; this keeps them out of the frame altogether.
fn safe_style(style: &str) -> String {
    style
        .split(';')
        .filter(|d| {
            let d = d.to_ascii_lowercase();
            !["url(", "image-set(", "expression(", "\\", "@import"].iter().any(|bad| d.contains(bad))
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// The part of a host that a person recognises: "ing.nl" for "www.mijn.ing.nl".
pub fn registrable_domain(host: &str) -> String {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    if labels.len() <= 2 {
        return labels.join(".");
    }
    let second = labels[labels.len() - 2];
    let take = if ["co", "com", "org", "net", "gov", "ac", "edu"].contains(&second) && labels.len() >= 3 { 3 } else { 2 };
    labels[labels.len() - take..].join(".")
}

fn host_of(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?.split(':').next()?;
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
}

/// Links whose visible text names another site than where they really go.
pub fn link_warnings(clean_html: &str) -> Vec<MailWarning> {
    let anchor = regex::Regex::new(r#"(?is)<a\s[^>]*href="([^"]+)"[^>]*>(.*?)</a>"#).expect("valid regex");
    let domain_in_text =
        regex::Regex::new(r"(?i)\b((?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+[a-z]{2,})\b").expect("valid regex");
    let mut out: Vec<MailWarning> = Vec::new();
    for cap in anchor.captures_iter(clean_html) {
        let href = cap[1].replace("&amp;", "&");
        let Some(real) = host_of(&href) else { continue };
        let text = strip_tags(&cap[2]);
        let Some(shown) = domain_in_text.captures(&text).map(|c| c[1].to_ascii_lowercase()) else { continue };
        if shown.contains('@') || !shown.contains('.') {
            continue;
        }
        if registrable_domain(&shown) != registrable_domain(&real) {
            let w = MailWarning { kind: WarningKind::LinkMismatch, shown: Some(shown), actual: Some(real) };
            if !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// Words that point at a request for money or a password; used only for a sender the user never
/// had mail from. Whole words only: "entrepreneur 3x" is no amount in euros and "cryptography"
/// is no coin (a LinkedIn mail got the warning for such a match, 23 November 2026).
pub fn mentions_money(text: &str) -> bool {
    const WORDS: &[&str] = &[
        "iban", "rekeningnummer", "bankrekening", "overmaken", "overboeken", "betaalverzoek", "tikkie",
        "bitcoin", "bitcoins", "cadeaukaart", "cadeaukaarten", "giftcard", "gift card", "western union",
        "moneygram", "inloggegevens", "pincode", "wachtwoord bevestigen", "uw rekening is geblokkeerd",
        "bank account", "wire transfer",
    ];
    static AMOUNT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(€\s?\d|\b(eur|euro)\s?\d|\d\s?(€|(eur|euro)\b))").expect("valid regex")
    });
    let t = text.to_lowercase();
    WORDS.iter().any(|w| has_word(&t, w)) || AMOUNT.is_match(&t)
}

/// Whether `word` stands in `text` with no letter or digit right before or after it.
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_and_handlers_go() {
        let c = clean_html(
            r#"<p onclick="x()">Hoi<script>alert(1)</script></p><iframe src="https://x.nl"></iframe><form><input></form><a href="javascript:alert(1)">klik</a>"#,
            &[],
            false,
        );
        assert!(!c.html.contains("script") && !c.html.contains("onclick") && !c.html.contains("iframe"));
        assert!(!c.html.contains("javascript") && !c.html.contains("<form") && !c.html.contains("<input"));
        assert!(c.html.contains("Hoi"));
    }

    #[test]
    fn remote_images_blocked_until_allowed() {
        let html = r#"<img src="https://tracker.example/p.gif"><img src="http://plain.example/a.png">"#;
        let c = clean_html(html, &[], false);
        assert!(c.has_remote_images);
        assert!(!c.html.contains("tracker.example") && !c.html.contains("plain.example"));
        let c = clean_html(html, &[], true);
        assert!(c.html.contains("https://tracker.example/p.gif"));
        assert!(!c.html.contains("http://plain.example"), "pictures without TLS never load");
    }

    #[test]
    fn cid_images_become_data_urls() {
        let c = clean_html(r#"<img src="cid:Foto1@x">"#, &[("foto1@x".into(), "image/png".into(), vec![1, 2, 3])], false);
        assert!(c.html.contains("data:image/png;base64,AQID"));
        assert!(!c.has_remote_images);
    }

    #[test]
    fn links_open_outside_and_styles_are_filtered() {
        let c = clean_html(
            r#"<a href="https://ing.nl">ING</a><div style="color:red;background:url(https://t.example/x)">x</div>"#,
            &[],
            false,
        );
        assert!(c.html.contains(r#"target="_blank""#) && c.html.contains("noopener"));
        assert!(c.html.contains("color:red") && !c.html.contains("t.example"));
    }

    #[test]
    fn mismatched_link_is_warned() {
        let c = clean_html(
            r#"<a href="https://inloggen-ing.example.ru/x">https://mijn.ing.nl</a> <a href="https://www.ing.nl/a">www.ing.nl</a> <a href="https://x.nl">Klik hier</a>"#,
            &[],
            false,
        );
        let w = link_warnings(&c.html);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].shown.as_deref(), Some("mijn.ing.nl"));
        assert_eq!(w[0].actual.as_deref(), Some("inloggen-ing.example.ru"));
        assert_eq!(registrable_domain("www.bbc.co.uk"), "bbc.co.uk");
    }

    #[test]
    fn money_words() {
        assert!(mentions_money("Kunt u even € 450 overmaken naar dit IBAN?"));
        assert!(mentions_money("Koop een cadeaukaart"));
        assert!(mentions_money("Stuur 450 euro, of EUR 450"));
        assert!(!mentions_money("Tot zaterdag bij oma!"));
        // Parts of other words are no money (a LinkedIn mail with people's job titles).
        assert!(!mentions_money("Entrepreneur 3x founder | Cryptography and payments researcher"));
        assert!(!mentions_money("Libanon, Tikkietakkie en de Eurovisie 2026"));
    }

    #[test]
    fn a_hidden_preview_line_stays_hidden() {
        // What LinkedIn sends: the list preview, hidden with inline styles only.
        let c = clean_html(
            r#"<div class="h-0 opacity-0 invisible overflow-hidden w-0 max-h-[0]" style="height: 0px; opacity: 0; color: transparent; visibility: hidden; overflow: hidden; width: 0px; max-height: 0; position: absolute"><p style="color: #000000; margin: 0">Martijn, see your top recommendations</p></div><p>Hallo</p>"#,
            &[],
            false,
        );
        for kept in ["visibility:hidden", "overflow:hidden", "opacity:0", "max-height:0", "width:0"] {
            assert!(c.html.replace(' ', "").contains(kept), "{kept} missing in {}", c.html);
        }
        assert!(!c.html.contains("position"), "nothing may be laid over other text: {}", c.html);
        assert!(c.html.contains("Hallo"));
    }
}
