use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

use crate::crypto::{self, KdfParams, KEY_LEN, SALT_LEN};
use crate::database;
use crate::errors::{AppError, AppResult};

pub struct VaultState {
    pub conn: Mutex<Connection>,
    pub vault_key: Mutex<Option<Zeroizing<[u8; KEY_LEN]>>>,
    pub db_path: PathBuf,
    pub backup_dir: PathBuf,
    pub last_activity: Mutex<Instant>,
    pub auto_lock_minutes: Mutex<u64>,
    pub auto_backup: Mutex<bool>,
}

impl VaultState {
    pub fn new(db_path: PathBuf, backup_dir: PathBuf) -> AppResult<Self> {
        let conn = database::open(&db_path)?;
        let auto_lock = database::meta_get(&conn, "auto_lock_minutes")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(5u64);
        let auto_backup = database::meta_get(&conn, "auto_backup")?.as_deref() == Some("1");
        Ok(Self {
            conn: Mutex::new(conn),
            vault_key: Mutex::new(None),
            db_path,
            backup_dir,
            last_activity: Mutex::new(Instant::now()),
            auto_lock_minutes: Mutex::new(auto_lock),
            auto_backup: Mutex::new(auto_backup),
        })
    }

    pub fn touch(&self) {
        if let Ok(mut t) = self.last_activity.lock() {
            *t = Instant::now();
        }
    }

    pub fn is_initialized(&self) -> AppResult<bool> {
        let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
        Ok(database::meta_get(&conn, "vault_initialized")?.as_deref() == Some("1"))
    }

    pub fn is_unlocked(&self) -> bool {
        self.vault_key.lock().map(|k| k.is_some()).unwrap_or(false)
    }

    pub fn lock(&self) {
        if let Ok(mut k) = self.vault_key.lock() {
            *k = None; // Zeroizing drops
        }
    }

    pub fn require_unlocked(&self) -> AppResult<()> {
        if !self.is_initialized()? {
            return Err(AppError::NotInitialized);
        }
        if !self.is_unlocked() {
            return Err(AppError::Locked);
        }
        Ok(())
    }

    pub fn with_key<T>(&self, f: impl FnOnce(&[u8; KEY_LEN]) -> AppResult<T>) -> AppResult<T> {
        self.require_unlocked()?;
        self.touch();
        let guard = self.vault_key.lock().map_err(|_| AppError::Internal("key lock poisoned".into()))?;
        let key = guard.as_ref().ok_or(AppError::Locked)?;
        f(key)
    }

    pub fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
        f(&conn)
    }

    pub fn with_conn_mut<T>(&self, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
        f(&mut conn)
    }

    pub fn initialize(&self, master_password: &str) -> AppResult<()> {
        if master_password.chars().count() < 8 {
            return Err(AppError::Validation(
                "Master password must be at least 8 characters long".into(),
            ));
        }
        if self.is_initialized()? {
            return Err(AppError::AlreadyInitialized);
        }
        let salt = crypto::random_bytes(SALT_LEN);
        let params = KdfParams::default();
        let kek = crypto::derive_kek(master_password, &salt, &params)?;
        let vault_key = crypto::random_key();
        let (wrapped, wrap_nonce) = crypto::wrap_vault_key(&kek, &vault_key)?;
        let params_json = serde_json::to_string(&params).map_err(|e| AppError::Internal(e.to_string()))?;

        let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
        if database::meta_get(&conn, "kdf_salt")?.is_some() {
            return Err(AppError::AlreadyInitialized);
        }
        let existing: i64 = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        if existing > 0 {
            return Err(AppError::AlreadyInitialized);
        }
        let tx = conn.unchecked_transaction().map_err(|e| AppError::Database(e.to_string()))?;
        database::meta_set(&tx, "kdf_salt", &crypto::b64_encode(&salt))?;
        database::meta_set(&tx, "kdf_params", &params_json)?;
        database::meta_set(&tx, "wrapped_vault_key", &wrapped)?;
        database::meta_set(&tx, "wrap_nonce", &wrap_nonce)?;
        database::meta_set(&tx, "vault_initialized", "1")?;
        database::meta_set(&tx, "created_at", &now_iso())?;
        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        drop(conn);

        let mut guard = self.vault_key.lock().map_err(|_| AppError::Internal("key lock poisoned".into()))?;
        *guard = Some(vault_key);
        self.touch();
        Ok(())
    }

    pub fn unlock(&self, master_password: &str) -> AppResult<()> {
        if !self.is_initialized()? {
            return Err(AppError::NotInitialized);
        }
        if master_password.is_empty() {
            return Err(AppError::InvalidPassword);
        }
        let (salt_b64, params_json, wrapped, wrap_nonce) = {
            let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
            (
                database::meta_get(&conn, "kdf_salt")?.ok_or_else(|| AppError::Database("missing kdf_salt".into()))?,
                database::meta_get(&conn, "kdf_params")?.ok_or_else(|| AppError::Database("missing kdf_params".into()))?,
                database::meta_get(&conn, "wrapped_vault_key")?.ok_or_else(|| AppError::Database("missing wrapped_vault_key".into()))?,
                database::meta_get(&conn, "wrap_nonce")?.ok_or_else(|| AppError::Database("missing wrap_nonce".into()))?,
            )
        };
        let salt = crypto::b64_decode(&salt_b64)?;
        let params: KdfParams = serde_json::from_str(&params_json).map_err(|e| AppError::Database(format!("invalid kdf_params: {e}")))?;
        let kek = crypto::derive_kek(master_password, &salt, &params)?;
        let vault_key = crypto::unwrap_vault_key(&kek, &wrapped, &wrap_nonce)
            .map_err(|_| AppError::InvalidPassword)?;
        let mut guard = self.vault_key.lock().map_err(|_| AppError::Internal("key lock poisoned".into()))?;
        *guard = Some(vault_key);
        self.touch();
        Ok(())
    }

    pub fn check_auto_lock(&self) -> bool {
        if self.should_auto_lock_now() {
            self.lock();
            true
        } else {
            false
        }
    }

    pub fn should_auto_lock_now(&self) -> bool {
        let mins = self.auto_lock_minutes.lock().map(|m| *m).unwrap_or(5);
        if mins == 0 { return false; }
        let last = self.last_activity.lock().map(|t| *t).unwrap_or_else(|_| Instant::now());
        last.elapsed().as_secs() >= mins * 60
    }

    pub fn set_auto_lock_minutes(&self, minutes: u64) -> AppResult<()> {
        let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
        database::meta_set(&conn, "auto_lock_minutes", &minutes.to_string())?;
        drop(conn);
        let mut m = self.auto_lock_minutes.lock().map_err(|_| AppError::Internal("lock poisoned".into()))?;
        *m = minutes;
        Ok(())
    }

    pub fn get_auto_lock_minutes(&self) -> u64 {
        self.auto_lock_minutes.lock().map(|m| *m).unwrap_or(5)
    }

    pub fn auto_lock_remaining(&self) -> Option<Duration> {
        let minutes = self.get_auto_lock_minutes();
        if minutes == 0 || !self.is_unlocked() {
            return None;
        }
        let elapsed = self.last_activity.lock().map(|t| t.elapsed()).unwrap_or_default();
        Some(Duration::from_secs(minutes.saturating_mul(60)).saturating_sub(elapsed))
    }

    pub fn set_auto_backup(&self, enabled: bool) -> AppResult<()> {
        let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
        database::meta_set(&conn, "auto_backup", if enabled { "1" } else { "0" })?;
        drop(conn);
        let mut m = self.auto_backup.lock().map_err(|_| AppError::Internal("lock poisoned".into()))?;
        *m = enabled;
        Ok(())
    }

    pub fn get_auto_backup(&self) -> bool {
        self.auto_backup.lock().map(|m| *m).unwrap_or(false)
    }

    pub fn set_vault_key(&self, key: Zeroizing<[u8; KEY_LEN]>) {
        if let Ok(mut k) = self.vault_key.lock() {
            *k = Some(key);
        }
        self.touch();
    }

    /// Best-effort automatic backup after mutations; never fails the mutation itself.
    pub fn maybe_auto_backup(&self) {
        if !self.get_auto_backup() || !self.is_unlocked() {
            return;
        }
        let _ = (|| -> AppResult<()> {
            let conn = self.conn.lock().map_err(|_| AppError::Internal("db lock poisoned".into()))?;
            let key = self.vault_key.lock().map_err(|_| AppError::Internal("key lock poisoned".into()))?;
            let key = key.as_ref().ok_or(AppError::Locked)?;
            crate::backup::create_backup(&conn, key, &self.backup_dir)?;
            Ok(())
        })();
    }
}

pub fn now_iso() -> String {
    // ISO-8601 UTC without external time crate: use system time.
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    // Simple UTC formatting (sufficient for local app; stable and dependency-free)
    let days = (secs / 86400) as i64;
    let time_of_day = secs % 86400;
    let h = time_of_day / 3600;
    let m = (time_of_day % 3600) / 60;
    let s = time_of_day % 60;
    let (year, month, day) = days_to_ymd(days);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", year, month, day, h, m, s)
}

fn days_to_ymd(mut days: i64) -> (i64, i64, i64) {
    // Civil days from 1970-01-01, algorithm from Howard Hinnant (public domain).
    days += 719468;
    let era = if days >= 0 { days } else { days - 146096 } / 146097;
    let doe = days - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d)
}
