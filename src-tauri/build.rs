fn main() {
    // The installer ships what scripts/agent-helper.mjs copied into agent/ (the agent helper,
    // decision 38). The folder may still be empty, as in a plain `cargo check`; Tauri skips an
    // empty folder, but not a missing one.
    let _ = std::fs::create_dir_all("agent");
    tauri_build::build()
}
