//! `vem-mcp`: agent access for Vorige Eeuw Mail (decision 38, docs/agent-access.md).
//!
//! An MCP client (Claude Desktop, Claude Code) starts this program and talks to it over stdio.
//! It opens the app's own store, reads the scope from it at every call, and only calls
//! `vem_core::agent`, which enforces the scope. No network, no secrets: it never opens the
//! secrets file and never talks IMAP or SMTP. A send waits in Postvak UIT for the app.
//!
//! Usage: `vem-mcp [--data <the app's data folder>]`. Without `--data`, on Windows the app's
//! folder is `%LOCALAPPDATA%\tech.mardax.vem`.

mod server;

use std::path::PathBuf;
use std::sync::Arc;

use rmcp::ServiceExt;
use vem_core::agent::Scope;
use vem_core::store::Store;

/// The app's identifier (CLAUDE.md, Stack); Tauri keeps its data in a folder of that name.
const APP_ID: &str = "tech.mardax.vem";

fn data_dir() -> Result<PathBuf, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => {}
        ["--data", dir] => return Ok(PathBuf::from(dir)),
        ["--version"] => {
            println!("vem-mcp {}", vem_core::version());
            std::process::exit(0);
        }
        _ => return Err(format!("unexpected arguments {args:?}; usage: vem-mcp [--data <folder>]")),
    }
    if let Some(d) = std::env::var_os("VEM_DATA_DIR") {
        return Ok(PathBuf::from(d));
    }
    std::env::var_os("LOCALAPPDATA")
        .map(|l| PathBuf::from(l).join(APP_ID))
        .ok_or_else(|| "no data folder: pass --data <the app's data folder>".to_string())
}

fn fail(msg: &str) -> ! {
    // stderr: the MCP client shows it as the server's log; stdout belongs to the protocol.
    eprintln!("vem-mcp: {msg}");
    std::process::exit(2)
}

fn main() {
    let dir = data_dir().unwrap_or_else(|e| fail(&e));
    // Never make a new, empty store: that would hide a wrong folder behind "no mail".
    if !dir.join("index.sqlite").is_file() {
        fail(&format!("no Vorige Eeuw Mail data in {}", dir.display()));
    }
    let store = Store::open(&dir).unwrap_or_else(|e| fail(&server::explain(&e)));
    vem_core::log::init(&dir.join("agent"));
    if let Err(e) = Scope::load(&store) {
        vem_core::log::error("agent.refused", &e);
        fail(&server::explain(&e));
    }
    vem_core::log::event("agent.start", &[("version", vem_core::version())]);

    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap_or_else(|e| fail(&e.to_string()));
    rt.block_on(async move {
        let service = server::Mail::new(Arc::new(store))
            .serve(rmcp::transport::stdio())
            .await
            .unwrap_or_else(|e| fail(&format!("MCP start: {e}")));
        let _ = service.waiting().await;
    });
    vem_core::log::event("agent.stop", &[]);
}
