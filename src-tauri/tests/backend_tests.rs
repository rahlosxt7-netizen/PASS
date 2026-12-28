use pass_lib::accounts::{self, CreateAccountInput, UpdateAccountInput};
use pass_lib::backup;
use pass_lib::companies;
use pass_lib::crypto::{self, KdfParams};
use pass_lib::database;
use pass_lib::errors::AppError;
use pass_lib::vault::VaultState;
use std::sync::Arc;
use tempfile::tempdir;

struct Fixture {
    _dir: tempfile::TempDir,
    state: Arc<VaultState>,
}

fn fixture() -> Fixture {
    let dir = tempdir().unwrap();
    let db = dir.path().join("vault.sqlite3");
    let backups = dir.path().join("backups");
    let state = Arc::new(VaultState::new(db, backups).unwrap());
    Fixture { _dir: dir, state }
}

fn sample_input(company: &str, name: &str) -> CreateAccountInput {
    CreateAccountInput {
        company: company.to_string(),
        name: name.to_string(),
        user: "demo-user@example.test".to_string(),
        password: "Demo-Password-!23".to_string(),
        number: "1001".to_string(),
        category: "work".to_string(),
        notes: "Test note".to_string(),
    }
}

#[test]
fn vault_initialization_and_lock_unlock() {
    let f = fixture();
    assert!(!f.state.is_initialized().unwrap());
    assert!(!f.state.is_unlocked());
    assert!(matches!(f.state.unlock("anything"), Err(AppError::NotInitialized)));
    assert!(matches!(f.state.initialize("short"), Err(AppError::Validation(_))));
    assert!(!f.state.is_initialized().unwrap());

    f.state.initialize("Test-Master-123").unwrap();
    assert!(f.state.is_initialized().unwrap());
    assert!(f.state.is_unlocked());
    assert!(matches!(f.state.initialize("Test-Master-123"), Err(AppError::AlreadyInitialized)));

    f.state.lock();
    assert!(!f.state.is_unlocked());
    assert!(matches!(f.state.require_unlocked(), Err(AppError::Locked)));

    assert!(matches!(f.state.unlock("Wrong-Master"), Err(AppError::InvalidPassword)));
    assert!(!f.state.is_unlocked());
    f.state.unlock("Test-Master-123").unwrap();
    assert!(f.state.is_unlocked());

    // Master password must never appear in SQLite.
    let bytes = std::fs::read(&f.state.db_path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("Test-Master-123"));
}

#[test]
fn crypto_round_trip_tamper_and_aad() {
    let key = crypto::random_key();
    let (ct, nonce) = crypto::encrypt(&key, b"secret payload", b"ctx:v1").unwrap();
    assert_eq!(&crypto::decrypt(&key, &nonce, &ct, b"ctx:v1").unwrap()[..], b"secret payload");
    assert!(crypto::decrypt(&key, &nonce, &ct, b"ctx:v2").is_err());

    let mut tampered = ct.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    assert!(crypto::decrypt(&key, &nonce, &tampered, b"ctx:v1").is_err());

    let mut bad_nonce = nonce;
    bad_nonce[0] ^= 1;
    assert!(crypto::decrypt(&key, &bad_nonce, &ct, b"ctx:v1").is_err());

    let salt = crypto::random_bytes(crypto::SALT_LEN);
    let params = KdfParams { m_cost_kib: 8192, t_cost: 1, p_cost: 1, output_len: 32 };
    let kek = crypto::derive_kek("master", &salt, &params).unwrap();
    let wrong = crypto::derive_kek("master2", &salt, &params).unwrap();
    let (wrapped, wnonce) = crypto::wrap_vault_key(&kek, &key).unwrap();
    let unwrapped = crypto::unwrap_vault_key(&kek, &wrapped, &wnonce).unwrap();
    assert_eq!(&*unwrapped, &*key);
    assert!(crypto::unwrap_vault_key(&wrong, &wrapped, &wnonce).is_err());
}

#[test]
fn account_create_read_update_delete_and_encryption_at_rest() {
    let f = fixture();
    f.state.initialize("Test-Master-123").unwrap();

    let created = {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        f.state.with_conn(|conn| accounts::create(conn, k, sample_input("Acme Corp", "Email"))).unwrap()
    };
    assert_eq!(created.company, "Acme Corp");
    assert_eq!(created.user, "demo-user@example.test");
    assert_eq!(created.password, "Demo-Password-!23");
    assert_eq!(created.notes, "Test note");
    assert!(!created.fav);

    let raw = std::fs::read(&f.state.db_path).unwrap();
    let text = String::from_utf8_lossy(&raw);
    assert!(!text.contains("Demo-Password-!23"), "password stored in plaintext");
    assert!(!text.contains("Test note"), "notes stored in plaintext");

    let updated = {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        f.state.with_conn(|conn| {
            accounts::update(conn, k, UpdateAccountInput {
                id: created.id.clone(),
                company: "Acme Corp".into(),
                name: "Email Updated".into(),
                user: "new@example.test".into(),
                password: "New-Password-!99".into(),
                number: "2002".into(),
                category: "finance".into(),
                notes: "".into(),
            })
        }).unwrap()
    };
    assert_eq!(updated.name, "Email Updated");
    assert_eq!(updated.password, "New-Password-!99");
    assert!(updated.notes.is_empty());

    let fav = {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        f.state.with_conn(|conn| accounts::set_favorite(conn, k, &created.id, true)).unwrap()
    };
    assert!(fav.fav);

    {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        let list = f.state.with_conn(|conn| accounts::list(conn, k)).unwrap();
        assert_eq!(list.len(), 1);
        assert!(list[0].fav);
        let found = f.state.with_conn(|conn| accounts::search(conn, k, "new@example")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, created.id);
        let none = f.state.with_conn(|conn| accounts::search(conn, k, "no-match")).unwrap();
        assert!(none.is_empty());
    }

    f.state.with_conn_mut(|conn| accounts::delete(conn, &created.id)).unwrap();
    assert!(matches!(
        f.state.with_conn_mut(|conn| accounts::delete(conn, &created.id)),
        Err(AppError::NotFound(_))
    ));
}

#[test]
fn company_deduplication_and_relationships() {
    let f = fixture();
    f.state.initialize("Test-Master-123").unwrap();
    let k = f.state.vault_key.lock().unwrap();
    let k = k.as_ref().unwrap();
    let a1 = f.state.with_conn(|conn| accounts::create(conn, k, sample_input("Northwind Bank", "Savings"))).unwrap();
    let a2 = f.state.with_conn(|conn| accounts::create(conn, k, sample_input("northwind bank", "Card"))).unwrap();
    let a3 = f.state.with_conn(|conn| accounts::create(conn, k, sample_input("Contoso", "VPN"))).unwrap();

    assert_eq!(a1.company_id, a2.company_id, "duplicate company created");
    assert_ne!(a1.company_id, a3.company_id);
    let comps = f.state.with_conn(|conn| companies::list(conn)).unwrap();
    assert_eq!(comps.len(), 2);

    assert!(matches!(
        f.state.with_conn(|conn| companies::create(conn, "Northwind Bank", "finance", "", true)),
        Err(AppError::Conflict(_))
    ));
}

#[test]
fn database_migrations_and_versioning() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("v1.sqlite3");
    let conn = database::open(&path).unwrap();
    let version: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
    assert_eq!(version, database::SCHEMA_VERSION);
    conn.pragma_update(None, "user_version", 999).unwrap();
    drop(conn);
    assert!(matches!(database::open(&path), Err(AppError::Database(_))));
}

#[test]
fn backup_creation_restore_and_integrity() {
    let f = fixture();
    f.state.initialize("Master-One").unwrap();
    let created = {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        let acc = f.state.with_conn(|conn| accounts::create(conn, k, sample_input("Acme", "Mail"))).unwrap();
        let path = f.state.with_conn(|conn| backup::create_backup(conn, k, &f.state.backup_dir)).unwrap();
        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(!content.contains("Demo-Password-!23"));
        acc
    };

    // Mutate vault, then restore backup.
    f.state.with_conn_mut(|conn| accounts::delete(conn, &created.id)).unwrap();
    f.state.lock();
    let backup_path = backup::list_backups(&f.state.backup_dir).unwrap();
    assert_eq!(backup_path.len(), 1);
    let full = f.state.backup_dir.join(&backup_path[0]);

    assert!(matches!(
        f.state.with_conn_mut(|conn| backup::restore_backup(conn, "Wrong-Master", &full)),
        Err(AppError::InvalidPassword)
    ));

    let key = f.state.with_conn_mut(|conn| backup::restore_backup(conn, "Master-One", &full)).unwrap();
    f.state.set_vault_key(key);
    {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        let list = f.state.with_conn(|conn| accounts::list(conn, k)).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, created.id);
        assert_eq!(list[0].password, "Demo-Password-!23");
    }

    // Tampered backup is rejected.
    let mut raw = std::fs::read_to_string(&full).unwrap();
    let needle = "\"format\": \"pass-backup\"";
    assert!(raw.contains(needle));
    raw = raw.replacen(needle, "\"format\": \"pass-backup-tampered\"", 1);
    let tampered = f.state.backup_dir.join("tampered.passbak");
    std::fs::write(&tampered, raw).unwrap();
    assert!(matches!(
        f.state.with_conn_mut(|conn| backup::restore_backup(conn, "Master-One", &tampered)),
        Err(AppError::Backup(_))
    ));
}

#[test]
fn tampered_backup_payload_is_rejected() {
    let f = fixture();
    f.state.initialize("Master-One").unwrap();
    {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        f.state.with_conn(|conn| accounts::create(conn, k, sample_input("Acme", "Mail"))).unwrap();
        f.state.with_conn(|conn| backup::create_backup(conn, k, &f.state.backup_dir)).unwrap();
    }
    let name = backup::list_backups(&f.state.backup_dir).unwrap().remove(0);
    let path = f.state.backup_dir.join(name);
    let mut env: backup::BackupEnvelope = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut ct = crypto::b64_decode(&env.payload_ciphertext).unwrap();
    let last = ct.len() - 1;
    ct[last] ^= 0x01;
    env.payload_ciphertext = crypto::b64_encode(&ct);
    std::fs::write(&path, serde_json::to_string(&env).unwrap()).unwrap();
    assert!(matches!(
        f.state.with_conn_mut(|conn| backup::restore_backup(conn, "Master-One", &path)),
        Err(AppError::Backup(_))
    ));
}

#[test]
fn tampered_ciphertext_in_database_is_rejected() {
    let f = fixture();
    f.state.initialize("Master-One").unwrap();
    {
        let k = f.state.vault_key.lock().unwrap();
        let k = k.as_ref().unwrap();
        f.state.with_conn(|conn| accounts::create(conn, k, sample_input("Acme", "Mail"))).unwrap();
    }
    f.state.with_conn_mut(|conn| {
        conn.execute("UPDATE accounts SET password_ciphertext = 'AAAA'", []).unwrap();
        Ok(())
    }).unwrap();
    let k = f.state.vault_key.lock().unwrap();
    let k = k.as_ref().unwrap();
    assert!(matches!(
        f.state.with_conn(|conn| accounts::list(conn, k)),
        Err(AppError::Crypto(_))
    ));
}

#[test]
fn invalid_input_handling() {
    let f = fixture();
    assert!(matches!(f.state.initialize("   "), Err(AppError::Validation(_))));
    f.state.initialize("Master-One").unwrap();
    let k = f.state.vault_key.lock().unwrap();
    let k = k.as_ref().unwrap();
    assert!(matches!(
        f.state.with_conn(|conn| accounts::create(conn, k, sample_input("", "Mail"))),
        Err(AppError::Validation(_))
    ));
    assert!(matches!(
        f.state.with_conn(|conn| accounts::create(conn, k, CreateAccountInput {
            password: "".into(), ..sample_input("Acme", "Mail")
        })),
        Err(AppError::Validation(_))
    ));
    assert!(matches!(
        f.state.with_conn(|conn| companies::create(conn, "Acme", "invalid-category", "", true)),
        Err(AppError::Validation(_))
    ));
}

#[test]
fn auto_lock_expiry_locks_vault_and_clears_access() {
    use std::time::{Duration, Instant};
    let f = fixture();
    f.state.initialize("Master-One").unwrap();
    f.state.set_auto_lock_minutes(1).unwrap();
    let remaining = f.state.auto_lock_remaining().unwrap();
    assert!(remaining > Duration::ZERO && remaining <= Duration::from_secs(60));
    assert!(!f.state.should_auto_lock_now());
    *f.state.last_activity.lock().unwrap() = Instant::now() - Duration::from_secs(120);
    assert!(f.state.should_auto_lock_now());
    assert!(f.state.check_auto_lock());
    assert!(!f.state.is_unlocked());
    assert!(matches!(f.state.require_unlocked(), Err(AppError::Locked)));
    f.state.unlock("Master-One").unwrap();
    assert!(f.state.is_unlocked());
}

#[test]
fn auto_lock_settings_and_lock() {
    let f = fixture();
    f.state.initialize("Master-One").unwrap();
    f.state.set_auto_lock_minutes(0).unwrap();
    assert_eq!(f.state.get_auto_lock_minutes(), 0);
    assert!(!f.state.check_auto_lock());
    f.state.lock();
    assert!(!f.state.is_unlocked());
}
