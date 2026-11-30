//! "Geavanceerd" > "Toegang voor een AI-agent" (decision 38, docs/agent-access.md). The scope
//! lives in `vem_core::agent`; these commands read and save it, and a watcher picks up what the
//! helper `vem-mcp` did: lists to refresh, and a send to release with its undo time and a
//! notification.

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use vem_core::agent::{self, AgentAction, AgentSend, AgentSettings, FoundAddress, KnownAddress};
use vem_core::error::{Code, VemError};

use crate::AppState;

type R<T> = std::result::Result<T, VemError>;

/// How often the app looks whether the agent changed something. A read of one small value.
const WATCH_EVERY: Duration = Duration::from_secs(2);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentState {
    settings: AgentSettings,
    known: Vec<KnownAddress>,
    /// Addresses the mail shows a mailbox uses but does not list as its own yet.
    found: Vec<FoundAddress>,
}

#[tauri::command]
pub fn agent_state(state: State<'_, AppState>) -> R<AgentState> {
    let store = &state.engine.store;
    Ok(AgentState { settings: agent::settings(store)?, known: agent::known_addresses(store)?, found: agent::found_addresses(store)? })
}

#[tauri::command]
pub fn save_agent_settings(state: State<'_, AppState>, settings: AgentSettings) -> R<AgentSettings> {
    agent::save_settings(&state.engine.store, &settings)
}

#[tauri::command]
pub fn agent_actions(state: State<'_, AppState>) -> R<Vec<AgentAction>> {
    agent::actions(&state.engine.store)
}

/// The `mcpServers` block for Claude Desktop or Claude Code, with the helper's real path next
/// to the app and this app's data folder.
#[tauri::command]
pub fn agent_client_config(app: AppHandle) -> R<String> {
    let fail = |d: String| VemError::new(Code::AppCmd01).with_detail(d);
    let exe = std::env::current_exe().map_err(|e| fail(e.to_string()))?;
    let helper = exe.with_file_name(format!("vem-mcp{}", std::env::consts::EXE_SUFFIX));
    if !helper.is_file() {
        return Err(fail(format!("{} is not there", helper.display())));
    }
    let data = app.path().app_local_data_dir().map_err(|e| fail(e.to_string()))?;
    let config = serde_json::json!({
        "mcpServers": {
            "vorige-eeuw-mail": {
                "command": helper.to_string_lossy(),
                "args": ["--data", data.to_string_lossy()],
            }
        }
    });
    Ok(serde_json::to_string_pretty(&config).unwrap_or_default())
}

fn notify(app: &AppHandle, s: &AgentSend) {
    let t = app.state::<AppState>().texts.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let body = t.agent_sending.replace("{subject}", &s.subject).replace("{to}", &s.to.join(", "));
    // Shown even with notifications off: a send by the agent is never silent (decision 38).
    let _ = app.notification().builder().title(t.agent_sending_title).body(body).show();
}

/// Look every two seconds whether the helper changed something: refresh the lists of the
/// mailboxes in scope, and give each send by the agent its undo time and a notification.
pub fn spawn_watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut seen: Option<u64> = None;
        loop {
            let state = app.state::<AppState>();
            let store = &state.engine.store;
            if let Ok(seq) = agent::change_seq(store)
                && seen != Some(seq)
            {
                // The first look only notes where things stand; a send held from before the app
                // started is still released below.
                if seen.is_some() {
                    for account_id in agent::scope_accounts(store).unwrap_or_default() {
                        let _ = app.emit("mail:changed", serde_json::json!({ "accountId": account_id, "folderId": null }));
                    }
                }
                seen = Some(seq);
                let undo = store.settings().map(|s| s.undo_send_seconds).unwrap_or(10);
                match agent::release_sends(store, undo) {
                    Ok(sends) if !sends.is_empty() => {
                        for s in &sends {
                            vem_core::log::event("agent.send", &[("outbox", &s.outbox_id)]);
                            notify(&app, s);
                        }
                        state.engine.outbox_changed_elsewhere();
                    }
                    Ok(_) => {}
                    Err(e) => vem_core::log::error("agent.release_failed", &e),
                }
            }
            tokio::time::sleep(WATCH_EVERY).await;
        }
    });
}
