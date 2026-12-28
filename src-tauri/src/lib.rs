pub mod accounts;
pub mod backup;
pub mod commands;
pub mod companies;
pub mod config;
pub mod crypto;
pub mod database;
pub mod errors;
pub mod lifecycle;
pub mod validation;
pub mod vault;

use std::sync::Arc;
use tauri::Manager;
use vault::VaultState;

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            lifecycle::setup_single_instance(app, args, cwd);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![]),
        ))
        .manage(config::AppConfig::default())
        .manage(lifecycle::AutoLockScheduler::default())
        .on_window_event(|window, event| lifecycle::handle_window_event(window, event))
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let db_path = data_dir.join("pass.sqlite3");
            let backup_dir = data_dir.join("backups");
            let state = Arc::new(VaultState::new(db_path, backup_dir)?);
            app.manage(state);

            lifecycle::setup_tray(app.handle())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::vault_status,
            commands::vault_initialize,
            commands::vault_unlock,
            commands::vault_lock,
            commands::touch_activity,
            commands::set_auto_lock_minutes,
            commands::set_auto_backup,
            commands::set_autostart,
            commands::get_autostart,
            commands::list_accounts,
            commands::get_account,
            commands::create_account,
            commands::update_account,
            commands::delete_account,
            commands::set_favorite,
            commands::search_accounts,
            commands::list_companies,
            commands::create_company,
            commands::update_company,
            commands::delete_company,
            commands::home_stats,
            commands::create_backup,
            commands::list_backups,
            commands::restore_backup,
            commands::vault_diagnostics,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build PASS");

    app.run(|app_handle, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            if let Some(state) = app_handle.try_state::<Arc<VaultState>>() {
                state.lock();
            }
        }
    });
}
