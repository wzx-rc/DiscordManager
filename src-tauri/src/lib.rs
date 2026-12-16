//! Desktop shell for Discord Pilot.
//!
//! For now the UI runs on mock data (see `src/data/mock`). When the Node engine
//! (bot + SQLite + MCP) exists, it will run as a sidecar process and these
//! commands will forward to it. The frontend already talks to a `DataSource`
//! interface, so swapping the mock for this bridge is a one-line change there.

use serde::Serialize;

#[derive(Serialize)]
struct EngineStatus {
    connected: bool,
    mode: &'static str,
    version: &'static str,
}

/// Lets the UI know whether a real engine is attached. Today: mock mode.
#[tauri::command]
fn engine_status() -> EngineStatus {
    EngineStatus {
        connected: false,
        mode: "mock",
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());
    builder
        .invoke_handler(tauri::generate_handler![engine_status])
        .run(tauri::generate_context!())
        .expect("error while running Discord Pilot");
}
