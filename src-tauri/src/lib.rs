//! Desktop shell for Discord Pilot: the UI plus the Discord engine (bot + local
//! MCP server for Claude). The UI talks to the engine through these commands.

mod engine;

use engine::model::*;
use engine::Engine;
use std::sync::Arc;
use tauri::{Manager, State};

type E<'a> = State<'a, Arc<Engine>>;

#[tauri::command]
fn engine_status(e: E) -> EngineInfo {
    e.info()
}

#[tauri::command]
async fn engine_connect(e: E<'_>, token: String) -> Result<EngineInfo, String> {
    e.inner().connect(token, true).await
}

#[tauri::command]
async fn engine_disconnect(e: E<'_>) -> Result<EngineInfo, String> {
    Ok(e.disconnect().await)
}

#[tauri::command]
fn engine_guilds(e: E) -> Vec<GuildSummary> {
    e.guilds()
}

#[tauri::command]
async fn engine_select_guild(e: E<'_>, guild_id: String) -> Result<EngineInfo, String> {
    e.inner().select_guild(guild_id).await
}

#[tauri::command]
fn engine_servers(e: E) -> Vec<ServerSummary> {
    e.servers()
}

#[tauri::command]
fn engine_overview(e: E, period: i64) -> Result<Overview, String> {
    e.overview(period)
}

#[tauri::command]
fn engine_channels(e: E) -> Result<ChannelTree, String> {
    e.channels()
}

#[tauri::command]
fn engine_permissions(e: E, channel_id: String) -> Result<PermissionMatrix, String> {
    e.permissions(&channel_id)
}

#[tauri::command]
fn engine_roles(e: E) -> Result<Vec<Role>, String> {
    e.roles()
}

#[tauri::command]
fn engine_activity(e: E) -> Result<ActivityBreakdown, String> {
    e.activity()
}

#[tauri::command]
fn engine_members(e: E, query: MemberQuery) -> Result<MemberPage, String> {
    e.members(query)
}

#[tauri::command]
fn engine_plans(e: E) -> Vec<Plan> {
    e.plans()
}

#[tauri::command]
fn engine_log(e: E) -> Vec<LogEntry> {
    e.log()
}

#[tauri::command]
fn engine_suggestions(e: E, scope: String) -> Vec<Suggestion> {
    e.suggestions(&scope)
}

#[tauri::command]
fn engine_ask(e: E, scope: String, text: String) -> Plan {
    e.ask(scope, text)
}

#[tauri::command]
fn engine_create_plan(e: E, draft: serde_json::Value) -> Result<Plan, String> {
    let mut d: PlanDraft = serde_json::from_value(draft).map_err(|x| format!("Bad plan: {x}"))?;
    if d.source.is_none() {
        d.source = Some("app".into());
    }
    e.create_plan(d)
}

#[tauri::command]
async fn engine_approve(e: E<'_>, plan_id: String) -> Result<(), String> {
    e.inner().approve_plan(&plan_id).await
}

#[tauri::command]
fn engine_reject(e: E, plan_id: String) -> Result<(), String> {
    e.reject_plan(&plan_id)
}

#[tauri::command]
fn engine_snapshot(e: E, reason: String) -> Result<SnapshotInfo, String> {
    e.snapshot(&reason)
}

#[tauri::command]
fn engine_snapshots(e: E) -> Vec<SnapshotInfo> {
    e.snapshots()
}

#[tauri::command]
async fn engine_restore(e: E<'_>, snapshot_id: String) -> Result<String, String> {
    e.inner().restore(&snapshot_id).await
}

#[tauri::command]
fn engine_spam_guard(e: E) -> engine::guard::GuardConfig {
    e.spam_guard()
}

#[tauri::command]
fn engine_set_spam_guard(e: E, on: bool) -> engine::guard::GuardConfig {
    e.set_spam_guard(on)
}

#[tauri::command]
fn engine_mcp(e: E) -> McpInfo {
    let url = engine::mcp::url();
    McpInfo { running: url.is_some(), url: url.unwrap_or_default(), token: e.mcp_token() }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        // A second launch (desktop shortcut while it runs in the tray) opens the
        // running app instead of starting a second bot.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![HIDDEN_ARG])))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init());
    builder
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            let engine = Engine::new(app.handle().clone(), root);
            engine::mcp::start(engine.clone());
            engine.autostart();
            app.manage(engine);
            #[cfg(desktop)]
            {
                // Runs in the background: starts with Windows (hidden, in the tray) so the
                // bot keeps counting messages and guarding the server while the PC is on.
                use tauri_plugin_autostart::ManagerExt;
                let auto = app.autolaunch();
                if !auto.is_enabled().unwrap_or(false) {
                    let _ = auto.enable();
                }
                tray(app)?;
                if !std::env::args().any(|a| a == HIDDEN_ARG) {
                    show_main(app.handle());
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps the app running in the tray. Quit from the tray menu.
            #[cfg(desktop)]
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
                return;
            }
            // WebView2 sometimes keeps its old bounds after maximize/restore or a move to a
            // monitor with another scale; the page then stays stuck in a corner. Re-apply the
            // window's inner size to the webview now and once more after the resize settles.
            #[cfg(windows)]
            if matches!(
                event,
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }
            ) {
                fit_webview(window);
                let w = window.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    fit_webview(&w);
                });
            }
            #[cfg(not(windows))]
            let _ = (window, event);
        })
        .invoke_handler(tauri::generate_handler![
            engine_status,
            engine_connect,
            engine_disconnect,
            engine_guilds,
            engine_select_guild,
            engine_servers,
            engine_overview,
            engine_channels,
            engine_permissions,
            engine_roles,
            engine_activity,
            engine_members,
            engine_plans,
            engine_log,
            engine_suggestions,
            engine_ask,
            engine_create_plan,
            engine_approve,
            engine_reject,
            engine_snapshot,
            engine_snapshots,
            engine_restore,
            engine_mcp,
            engine_spam_guard,
            engine_set_spam_guard
        ])
        .run(tauri::generate_context!())
        .expect("error while running Discord Pilot");
}

#[cfg(desktop)]
const HIDDEN_ARG: &str = "--hidden";

#[cfg(desktop)]
fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

#[cfg(desktop)]
fn tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let open = MenuItem::with_id(app, "open", "Open Discord Pilot", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit (stops watching the server)", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &sep, &quit])?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("Discord Pilot: watching your server")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_main(t.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

#[cfg(windows)]
fn fit_webview(window: &tauri::Window) {
    let Ok(size) = window.inner_size() else { return };
    if size.width == 0 || size.height == 0 {
        return; // minimized
    }
    for webview in window.webviews() {
        let _ = webview.set_position(tauri::PhysicalPosition::new(0, 0));
        let _ = webview.set_size(size);
    }
}
