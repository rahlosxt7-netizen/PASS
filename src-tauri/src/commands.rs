use std::path::PathBuf;
use std::sync::Arc;

use crate::accounts::{self, AccountView, CreateAccountInput, UpdateAccountInput};
use crate::backup;
use crate::companies::{self, Company};
use crate::config::AppConfig;
use crate::errors::{AppError, AppResult};
use crate::lifecycle::AutoLockScheduler;
use crate::vault::{VaultState, now_iso};
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt as AutostartExt;

#[derive(Debug, Serialize)]
pub struct VaultStatus {
    pub initialized: bool,
    pub unlocked: bool,
    pub auto_lock_minutes: u64,
    pub auto_backup: bool,
}

#[derive(Debug, Serialize)]
pub struct HomeStats {
    pub accounts: usize,
    pub favorites: usize,
    pub companies: usize,
}

#[tauri::command]
pub fn app_info(config: tauri::State<'_, AppConfig>) -> AppConfig {
    config.inner().clone()
}

#[tauri::command]
pub async fn vault_status(state: tauri::State<'_, Arc<VaultState>>) -> AppResult<VaultStatus> {
    state.check_auto_lock();
    Ok(VaultStatus {
        initialized: state.is_initialized()?,
        unlocked: state.is_unlocked(),
        auto_lock_minutes: state.get_auto_lock_minutes(),
        auto_backup: state.get_auto_backup(),
    })
}

fn rearm_auto_lock(app: &AppHandle) {
    if let Some(scheduler) = app.try_state::<AutoLockScheduler>() {
        scheduler.arm(app.clone());
    }
}

#[tauri::command]
pub async fn vault_initialize(
    master_password: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<VaultStatus> {
    state.initialize(&master_password)?;
    rearm_auto_lock(&app);
    Ok(VaultStatus {
        initialized: true,
        unlocked: true,
        auto_lock_minutes: state.get_auto_lock_minutes(),
        auto_backup: state.get_auto_backup(),
    })
}

#[tauri::command]
pub async fn vault_unlock(
    master_password: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<VaultStatus> {
    state.unlock(&master_password)?;
    rearm_auto_lock(&app);
    Ok(VaultStatus {
        initialized: true,
        unlocked: true,
        auto_lock_minutes: state.get_auto_lock_minutes(),
        auto_backup: state.get_auto_backup(),
    })
}

#[tauri::command]
pub async fn touch_activity(
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<()> {
    if state.is_unlocked() {
        state.touch();
        rearm_auto_lock(&app);
    }
    Ok(())
}

#[tauri::command]
pub async fn vault_lock(app: AppHandle) -> AppResult<()> {
    crate::lifecycle::lock_vault(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_auto_lock_minutes(
    minutes: u64,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<()> {
    state.require_unlocked()?;
    state.set_auto_lock_minutes(minutes)?;
    rearm_auto_lock(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_auto_backup(
    enabled: bool,
    state: tauri::State<'_, Arc<VaultState>>,
) -> AppResult<()> {
    state.require_unlocked()?;
    state.set_auto_backup(enabled)
}

fn key_of(state: &VaultState) -> AppResult<zeroize::Zeroizing<[u8; 32]>> {
    state.require_unlocked()?;
    let guard = state.vault_key.lock().map_err(|_| AppError::Internal("key lock poisoned".into()))?;
    guard.clone().ok_or(AppError::Locked)
}

#[tauri::command]
pub async fn list_accounts(
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<Vec<AccountView>> {
    state.check_auto_lock();
    let key = key_of(&state)?;
    state.touch();
    rearm_auto_lock(&app);
    state.with_conn(|conn| accounts::list(conn, &key))
}

#[tauri::command]
pub async fn get_account(
    id: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<AccountView> {
    state.check_auto_lock();
    let key = key_of(&state)?;
    state.touch();
    rearm_auto_lock(&app);
    state.with_conn(|conn| accounts::get(conn, &key, &id))
}

#[tauri::command]
pub async fn create_account(
    input: CreateAccountInput,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<AccountView> {
    state.require_unlocked()?;
    let key = key_of(&state)?;
    let result = state.with_conn_mut(|conn| {
        let tx = conn.transaction().map_err(|e| AppError::Database(e.to_string()))?;
        let created = accounts::create(&tx, &key, input)?;
        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        Ok(created)
    });
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn update_account(
    input: UpdateAccountInput,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<AccountView> {
    state.require_unlocked()?;
    let key = key_of(&state)?;
    let result = state.with_conn_mut(|conn| {
        let tx = conn.transaction().map_err(|e| AppError::Database(e.to_string()))?;
        let updated = accounts::update(&tx, &key, input)?;
        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        Ok(updated)
    });
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn delete_account(
    id: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<()> {
    state.require_unlocked()?;
    let result = state.with_conn_mut(|conn| {
        let tx = conn.transaction().map_err(|e| AppError::Database(e.to_string()))?;
        accounts::delete(&tx, &id)?;
        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    });
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn set_favorite(
    id: String,
    fav: bool,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<AccountView> {
    state.require_unlocked()?;
    let key = key_of(&state)?;
    let result = state.with_conn_mut(|conn| {
        let tx = conn.transaction().map_err(|e| AppError::Database(e.to_string()))?;
        let updated = accounts::set_favorite(&tx, &key, &id, fav)?;
        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        Ok(updated)
    });
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn search_accounts(
    query: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<Vec<AccountView>> {
    state.check_auto_lock();
    let key = key_of(&state)?;
    state.touch();
    rearm_auto_lock(&app);
    state.with_conn(|conn| accounts::search(conn, &key, &query))
}

#[tauri::command]
pub async fn list_companies(
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<Vec<Company>> {
    state.require_unlocked()?;
    state.touch();
    rearm_auto_lock(&app);
    state.with_conn(|conn| companies::list(conn))
}

#[tauri::command]
pub async fn create_company(
    name: String,
    category: String,
    logo_ref: String,
    is_custom: bool,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<Company> {
    state.require_unlocked()?;
    let result = state.with_conn_mut(|conn| companies::create(conn, &name, &category, &logo_ref, is_custom));
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn update_company(
    id: String,
    name: String,
    category: String,
    logo_ref: String,
    is_custom: bool,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<Company> {
    state.require_unlocked()?;
    let result = state.with_conn_mut(|conn| companies::update(conn, &id, &name, &category, &logo_ref, is_custom));
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn delete_company(
    id: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<()> {
    state.require_unlocked()?;
    let result = state.with_conn_mut(|conn| companies::delete(conn, &id));
    state.touch();
    rearm_auto_lock(&app);
    state.maybe_auto_backup();
    result
}

#[tauri::command]
pub async fn home_stats(
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<HomeStats> {
    state.check_auto_lock();
    let key = key_of(&state)?;
    state.touch();
    rearm_auto_lock(&app);
    state.with_conn(|conn| {
        let list = accounts::list(conn, &key)?;
        let comps = companies::list(conn)?;
        Ok(HomeStats {
            accounts: list.len(),
            favorites: list.iter().filter(|a| a.fav).count(),
            companies: comps.len(),
        })
    })
}

#[tauri::command]
pub async fn create_backup(
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<String> {
    state.require_unlocked()?;
    let key = key_of(&state)?;
    let path = state.with_conn(|conn| backup::create_backup(conn, &key, &state.backup_dir))?;
    state.touch();
    rearm_auto_lock(&app);
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn list_backups(
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<Vec<String>> {
    state.require_unlocked()?;
    state.touch();
    rearm_auto_lock(&app);
    backup::list_backups(&state.backup_dir)
}

#[tauri::command]
pub async fn restore_backup(
    master_password: String,
    backup_path: String,
    state: tauri::State<'_, Arc<VaultState>>,
    app: AppHandle,
) -> AppResult<()> {
    let path = PathBuf::from(backup_path);
    if !path.exists() {
        return Err(AppError::Backup("backup file does not exist".into()));
    }
    let key = state.with_conn_mut(|conn| backup::restore_backup(conn, &master_password, &path))?;
    state.set_vault_key(key);
    state.touch();
    rearm_auto_lock(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_autostart(
    enabled: bool,
    app: AppHandle,
) -> AppResult<()> {
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable().map_err(|e| AppError::Internal(format!("autostart enable failed: {e}")))?;
    } else {
        mgr.disable().map_err(|e| AppError::Internal(format!("autostart disable failed: {e}")))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn get_autostart(app: AppHandle) -> AppResult<bool> {
    app.autolaunch().is_enabled().map_err(|e| AppError::Internal(format!("autostart query failed: {e}")))
}

/// Diagnostic only: returns non-sensitive counts/timestamps. Never exposed to UI yet.
#[tauri::command]
pub async fn vault_diagnostics(state: tauri::State<'_, Arc<VaultState>>) -> AppResult<serde_json::Value> {
    Ok(serde_json::json!({
        "db_path": state.db_path.to_string_lossy(),
        "schema_version": crate::database::SCHEMA_VERSION,
        "created_at": state.with_conn(|c| crate::database::meta_get(c, "created_at"))?,
        "last_activity_iso": now_iso(),
    }))
}
