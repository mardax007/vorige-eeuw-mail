//! The real program over stdio, as Claude Desktop or Claude Code starts it (decision 38): the
//! agent finds the support mail and never the private mail, and the program does not start
//! while agent access is off.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};
use vem_core::agent::{AgentAddress, AgentSettings, save_settings};
use vem_core::model::{AccountKind, FolderRole};
use vem_core::store::{NewMessage, Store};

fn seeded(enabled: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path()).unwrap();
    let a = s.add_account("Martijn", "martijn@mardax.tech", AccountKind::Imap, None).unwrap();
    s.set_account_addresses(&a.id, &["martijn@webwinkel.test".into()]).unwrap();
    let inbox = s.upsert_folder(&a.id, "INBOX", Some("/"), Some(FolderRole::Inbox), true).unwrap();
    s.upsert_folder(&a.id, "Drafts", Some("/"), Some(FolderRole::Drafts), true).unwrap();
    for (to, subject) in [("martijn@webwinkel.test", "Storing bij klant"), ("martijn@mardax.tech", "Verjaardag oma")] {
        let raw = format!("From: iemand@x.nl\r\nTo: {to}\r\nSubject: {subject}\r\nDate: Mon, 16 Nov 2026 10:00:00 +0100\r\nMessage-ID: <{}@t>\r\n\r\nTekst\r\n", subject.len());
        s.insert_message(&NewMessage { account_id: a.id.clone(), folder_id: inbox, raw: raw.into_bytes(), has_body: true, ..Default::default() }).unwrap();
    }
    save_settings(
        &s,
        &AgentSettings { enabled, addresses: vec![AgentAddress { email: "martijn@webwinkel.test".into(), drafts: true, send: false }] },
    )
    .unwrap();
    dir
}

struct Client {
    child: std::process::Child,
    out: BufReader<std::process::ChildStdout>,
    next: u64,
}

impl Client {
    fn start(dir: &std::path::Path) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_vem-mcp"))
            .arg("--data")
            .arg(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let mut c = Client { child, out, next: 1 };
        let init = c.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
        );
        assert_eq!(init["result"]["serverInfo"]["name"], "vorige-eeuw-mail");
        c.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        c
    }

    fn send(&mut self, v: Value) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert!(self.out.read_line(&mut line).unwrap() > 0, "the program stopped");
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"] == id {
                return v;
            }
        }
    }

    /// A tool's text answer and whether it is an error.
    fn tool(&mut self, name: &str, args: Value) -> (String, bool) {
        let r = self.request("tools/call", json!({"name": name, "arguments": args}));
        let res = &r["result"];
        (res["content"][0]["text"].as_str().unwrap_or_default().to_string(), res["isError"].as_bool().unwrap_or(false))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn the_agent_sees_support_mail_and_never_private_mail() {
    let dir = seeded(true);
    let mut c = Client::start(dir.path());

    let tools = c.request("tools/list", json!({}));
    let mut names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["create_draft", "get_attachment", "list_addresses", "read_message", "read_thread", "search_mail", "send_draft"]);

    let (addresses, _) = c.tool("list_addresses", json!({}));
    assert!(addresses.contains("martijn@webwinkel.test") && !addresses.contains("mardax"));

    let (found, err) = c.tool("search_mail", json!({}));
    assert!(!err);
    assert!(found.contains("Storing bij klant"));
    assert!(!found.contains("Verjaardag oma"), "private mail must not come through: {found}");

    let (none, _) = c.tool("search_mail", json!({"query": "verjaardag"}));
    assert!(!none.contains("Verjaardag"));

    // Every message id up to a few beyond the seeded ones: only the support one opens.
    let opened: Vec<String> = (1..6).filter_map(|n| {
        let (text, err) = c.tool("read_message", json!({"id": n.to_string()}));
        (!err).then_some(text)
    }).collect();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].contains("Storing bij klant"));

    let (denied, err) = c.tool("create_draft", json!({"from": "martijn@mardax.tech", "to": ["a@b.nl"], "body": "x"}));
    assert!(err && denied.starts_with("VEM-AGENT-DENY-01"), "{denied}");
    let (draft, err) = c.tool("create_draft", json!({"from": "martijn@webwinkel.test", "to": ["a@b.nl"], "subject": "Antwoord", "body": "x"}));
    assert!(!err, "{draft}");
    let id = serde_json::from_str::<Value>(&draft).unwrap()["id"].as_str().unwrap().to_string();
    let (no_send, err) = c.tool("send_draft", json!({"draft_id": id}));
    assert!(err && no_send.starts_with("VEM-AGENT-DENY-01"), "Versturen is off: {no_send}");

    // Switched off while running: the next call is refused.
    let s = Store::open(dir.path()).unwrap();
    let mut settings = vem_core::agent::settings(&s).unwrap();
    settings.enabled = false;
    save_settings(&s, &settings).unwrap();
    let (off, err) = c.tool("search_mail", json!({}));
    assert!(err && off.starts_with("VEM-AGENT-OFF-01"), "{off}");

    let actions = vem_core::agent::actions(&s).unwrap();
    assert_eq!(actions[0].tool, "search_mail");
    assert_eq!(actions[0].error.as_deref(), Some("VEM-AGENT-OFF-01"));
}

#[test]
fn it_does_not_start_while_agent_access_is_off_or_without_data() {
    let dir = seeded(false);
    let out = Command::new(env!("CARGO_BIN_EXE_vem-mcp")).arg("--data").arg(dir.path()).stdin(Stdio::null()).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("VEM-AGENT-OFF-01"));

    let empty = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_vem-mcp")).arg("--data").arg(empty.path()).stdin(Stdio::null()).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!empty.path().join("index.sqlite").exists(), "never makes an empty store");
}
