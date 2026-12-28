use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

use crate::crypto;
use crate::database;
use crate::errors::{AppError, AppResult};
use crate::vault::now_iso;

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupEnvelope {
    pub format: String,
    pub version: u32,
    pub created_at: String,
    pub kdf_salt: String,
    pub kdf_params: serde_json::Value,
    pub wrapped_vault_key: String,
    pub wrap_nonce: String,
    pub payload_nonce: String,
    pub payload_ciphertext: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupPayload {
    companies: Vec<BackupCompany>,
    accounts: Vec<BackupAccount>,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupCompany {
    id: String, name: String, name_norm: String, category: String, logo_ref: String,
    is_custom: i64, created_at: String, updated_at: String,
}
#[derive(Debug, Serialize, Deserialize)]
struct BackupAccount {
    id: String, company_id: String, name: String, username: String,
    password_ciphertext: String, password_nonce: String,
    account_number: String, notes_ciphertext: String, notes_nonce: String,
    is_favorite: i64, created_at: String, updated_at: String,
}

fn read_payload_source(conn: &Connection) -> AppResult<BackupPayload> {
    let mut cstmt = conn.prepare("SELECT id,name,name_norm,category,logo_ref,is_custom,created_at,updated_at FROM companies")?;
    let companies = cstmt.query_map([], |r| Ok(BackupCompany {
        id: r.get(0)?, name: r.get(1)?, name_norm: r.get(2)?, category: r.get(3)?,
        logo_ref: r.get(4)?, is_custom: r.get(5)?, created_at: r.get(6)?, updated_at: r.get(7)?,
    }))?.collect::<Result<Vec<_>, _>>()?;

    let mut astmt = conn.prepare("SELECT id,company_id,name,username,password_ciphertext,password_nonce,account_number,notes_ciphertext,notes_nonce,is_favorite,created_at,updated_at FROM accounts")?;
    let accounts = astmt.query_map([], |r| Ok(BackupAccount {
        id: r.get(0)?, company_id: r.get(1)?, name: r.get(2)?, username: r.get(3)?,
        password_ciphertext: r.get(4)?, password_nonce: r.get(5)?, account_number: r.get(6)?,
        notes_ciphertext: r.get(7)?, notes_nonce: r.get(8)?, is_favorite: r.get(9)?,
        created_at: r.get(10)?, updated_at: r.get(11)?,
    }))?.collect::<Result<Vec<_>, _>>()?;
    Ok(BackupPayload { companies, accounts })
}

pub fn create_backup(conn: &Connection, vault_key: &[u8; 32], backup_dir: &Path) -> AppResult<PathBuf> {
    let kdf_salt = database::meta_get(conn, "kdf_salt")?.ok_or_else(|| AppError::Backup("missing kdf_salt".into()))?;
    let kdf_params_str = database::meta_get(conn, "kdf_params")?.ok_or_else(|| AppError::Backup("missing kdf_params".into()))?;
    let wrapped_vault_key = database::meta_get(conn, "wrapped_vault_key")?.ok_or_else(|| AppError::Backup("missing wrapped_vault_key".into()))?;
    let wrap_nonce = database::meta_get(conn, "wrap_nonce")?.ok_or_else(|| AppError::Backup("missing wrap_nonce".into()))?;
    let kdf_params: serde_json::Value = serde_json::from_str(&kdf_params_str).map_err(|e| AppError::Backup(format!("invalid kdf_params: {e}")))?;

    let payload = read_payload_source(conn)?;
    let payload_json = serde_json::to_vec(&payload).map_err(|e| AppError::Backup(e.to_string()))?;
    let (ct, nonce) = crypto::encrypt(vault_key, &payload_json, b"pass:backup:v1")?;

    let envelope = BackupEnvelope {
        format: "pass-backup".to_string(),
        version: 1,
        created_at: now_iso(),
        kdf_salt,
        kdf_params,
        wrapped_vault_key,
        wrap_nonce,
        payload_nonce: crypto::b64_encode(&nonce),
        payload_ciphertext: crypto::b64_encode(&ct),
    };

    fs::create_dir_all(backup_dir)?;
    let ts = envelope.created_at.replace(':', "-");
    let mut path = backup_dir.join(format!("pass-backup-{ts}.passbak"));
    let mut n = 1u32;
    while path.exists() {
        path = backup_dir.join(format!("pass-backup-{ts}-{n}.passbak"));
        n += 1;
    }
    let json = serde_json::to_string_pretty(&envelope).map_err(|e| AppError::Backup(e.to_string()))?;
    fs::write(&path, json)?;
    Ok(path)
}

pub fn restore_backup(conn: &mut Connection, master_password: &str, backup_path: &Path) -> AppResult<Zeroizing<[u8; 32]>> {
    let raw = fs::read_to_string(backup_path).map_err(|e| AppError::Backup(format!("cannot read backup: {e}")))?;
    let env: BackupEnvelope = serde_json::from_str(&raw).map_err(|e| AppError::Backup(format!("invalid backup file: {e}")))?;
    if env.format != "pass-backup" {
        return Err(AppError::Backup("unsupported backup format".into()));
    }
    if env.version != 1 {
        return Err(AppError::Backup(format!("unsupported backup version: {}", env.version)));
    }

    let salt = crypto::b64_decode(&env.kdf_salt)?;
    let params: crate::crypto::KdfParams = serde_json::from_value(env.kdf_params.clone())
        .map_err(|e| AppError::Backup(format!("invalid kdf params: {e}")))?;
    let kek = crypto::derive_kek(master_password, &salt, &params)?;
    let vault_key = crypto::unwrap_vault_key(&kek, &env.wrapped_vault_key, &env.wrap_nonce)
        .map_err(|_| AppError::InvalidPassword)?;

    let ct = crypto::b64_decode(&env.payload_ciphertext)?;
    let nonce = crypto::b64_decode(&env.payload_nonce)?;
    let pt = crypto::decrypt(&vault_key, &nonce, &ct, b"pass:backup:v1")
        .map_err(|_| AppError::Backup("backup integrity check failed (corrupted or tampered)".into()))?;
    let payload: BackupPayload = serde_json::from_slice(&pt)
        .map_err(|e| AppError::Backup(format!("backup payload is invalid: {e}")))?;

    for a in &payload.accounts {
        if !payload.companies.iter().any(|c| c.id == a.company_id) {
            return Err(AppError::Backup(format!("backup is inconsistent: account {} references missing company", a.id)));
        }
        let pw_aad = format!("account:{}:password", a.id);
        crypto::decrypt_secret(&vault_key, &a.password_ciphertext, &a.password_nonce, pw_aad.as_bytes())
            .map_err(|_| AppError::Backup("backup contains undecryptable account secrets".into()))?;
        if !a.notes_ciphertext.is_empty() {
            let notes_aad = format!("account:{}:notes", a.id);
            crypto::decrypt_secret(&vault_key, &a.notes_ciphertext, &a.notes_nonce, notes_aad.as_bytes())
                .map_err(|_| AppError::Backup("backup contains undecryptable notes".into()))?;
        }
    }

    let tx = conn.transaction().map_err(|e| AppError::Database(e.to_string()))?;
    tx.execute_batch("DELETE FROM accounts; DELETE FROM companies;")?;

    for c in &payload.companies {
        tx.execute(
            "INSERT INTO companies(id,name,name_norm,category,logo_ref,is_custom,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![c.id, c.name, c.name_norm, c.category, c.logo_ref, c.is_custom, c.created_at, c.updated_at],
        )?;
    }
    for a in &payload.accounts {
        tx.execute(
            "INSERT INTO accounts(id,company_id,name,username,password_ciphertext,password_nonce,account_number,notes_ciphertext,notes_nonce,is_favorite,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![a.id, a.company_id, a.name, a.username, a.password_ciphertext, a.password_nonce, a.account_number, a.notes_ciphertext, a.notes_nonce, a.is_favorite, a.created_at, a.updated_at],
        )?;
    }

    database::meta_set(&tx, "kdf_salt", &env.kdf_salt)?;
    database::meta_set(&tx, "kdf_params", &serde_json::to_string(&env.kdf_params).unwrap_or_default())?;
    database::meta_set(&tx, "wrapped_vault_key", &env.wrapped_vault_key)?;
    database::meta_set(&tx, "wrap_nonce", &env.wrap_nonce)?;
    database::meta_set(&tx, "vault_initialized", "1")?;
    tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
    Ok(vault_key)
}

pub fn list_backups(backup_dir: &Path) -> AppResult<Vec<String>> {
    if !backup_dir.exists() { return Ok(vec![]); }
    let mut out = Vec::new();
    for entry in fs::read_dir(backup_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("passbak") {
            if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
                out.push(name.to_string());
            }
        }
    }
    out.sort();
    out.reverse();
    Ok(out)
}
