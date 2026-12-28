# Database Schema and Migrations

Engine: SQLite (bundled via `rusqlite`), WAL journal mode, `foreign_keys = ON`, `busy_timeout = 5000`.
Location: `%APPDATA%\com.pass.desktop\pass.sqlite3`.

## Versioning
Schema version is stored in SQLite's `user_version` PRAGMA. `database::SCHEMA_VERSION = 1`.
`database::open()` applies migrations in order and refuses to open databases with a `user_version` greater than the supported version (fail closed).

### Migration v1
```sql
CREATE TABLE meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE companies (
    id TEXT PRIMARY KEY,                 -- UUID v4
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL,             -- lower(trim(name)), uniqueness key
    category TEXT NOT NULL,              -- work|personal|finance|social
    logo_ref TEXT NOT NULL DEFAULT '',   -- reserved logo reference
    is_custom INTEGER NOT NULL DEFAULT 1,-- 1 custom, 0 default
    created_at TEXT NOT NULL,            -- ISO-8601 UTC
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX idx_companies_name_norm ON companies(name_norm);

CREATE TABLE accounts (
    id TEXT PRIMARY KEY,                 -- UUID v4
    company_id TEXT NOT NULL REFERENCES companies(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    username TEXT NOT NULL DEFAULT '',
    password_ciphertext TEXT NOT NULL,   -- base64 XChaCha20-Poly1305
    password_nonce TEXT NOT NULL,        -- base64 24-byte nonce
    account_number TEXT NOT NULL DEFAULT '',
    notes_ciphertext TEXT NOT NULL DEFAULT '',  -- base64, empty when no notes
    notes_nonce TEXT NOT NULL DEFAULT '',       -- base64
    is_favorite INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_accounts_company ON accounts(company_id);
CREATE INDEX idx_accounts_fav ON accounts(is_favorite);
CREATE INDEX idx_accounts_name ON accounts(name);
```

## `meta` keys
| Key | Purpose |
| --- | --- |
| `vault_initialized` | `"1"` once initialized |
| `kdf_salt` | base64 32-byte Argon2id salt |
| `kdf_params` | JSON `KdfParams` (m_cost_kib, t_cost, p_cost, output_len) |
| `wrapped_vault_key` | base64 vault key encrypted under KEK |
| `wrap_nonce` | base64 nonce for wrapped vault key |
| `created_at` | vault creation timestamp |
| `auto_lock_minutes` | inactivity lock threshold (default 5, 0 disables) |
| `auto_backup` | `"1"` enables encrypted backup after each mutation |

## Relationships and invariants
- One company → many accounts (`accounts.company_id` FK with `ON DELETE CASCADE`).
- Companies are deduplicated by `name_norm`; adding multiple accounts for the same company name (case-insensitive) reuses the existing company row.
- Plaintext Master Password, KEK, account passwords, and notes are **never** stored in SQLite.
- Mutations that affect multiple rows (account create/update with company creation, backup restore) run in explicit transactions.
- Search uses SQL `LIKE` on non-secret columns (`name`, `username`, `company`, `account_number`); encrypted notes and passwords are not searchable without full decryption.
