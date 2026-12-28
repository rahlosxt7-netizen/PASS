# PASS Architecture

## Stack
Tauri 2 + Rust (`pass_lib`) + SQLite (`rusqlite`, bundled) + React 18 + TypeScript + Vite.

## Frontend (visual design frozen)
- `src/App.tsx`: shell, navigation, state, preferences, Settings, lock-state cleanup, and throttled activity notifications.
- `src/screens.tsx`: existing visual screens and unlock callback contract.
- CSS layout, component markup, labels, and navigation structure are retained. `src/brand.css` only changes font selection to license-safe Windows-native system fonts.
- `src/data.ts`: `Account` type and `categories`; `mockAccounts` retained exclusively for browser-only preview (`!inTauri`).
- `src/services/backend.ts`: **new** isolated service module wrapping `invoke()` and mapping UUID-backed backend records to the stable numeric IDs expected by the existing UI.

## Rust backend (`src-tauri/src`)
| Module | Responsibility |
| --- | --- |
| `main.rs` | Thin binary entry calling `pass_lib::run()` |
| `lib.rs` | Tauri builder, `app_data_dir` setup, state management, command registration |
| `config.rs` | Static `AppConfig` (`app_info`) |
| `errors.rs` | Typed `AppError` with stable serializable error codes |
| `validation.rs` | Input length/category/password validation |
| `crypto/mod.rs` | Argon2id KDF, XChaCha20-Poly1305 AEAD, secure random salts/nonces, key wrapping |
| `database/mod.rs` | SQLite connection, WAL, foreign keys, `user_version` migrations, `meta` store |
| `vault/mod.rs` | `VaultState`: initialization, verification, lock/unlock, auto-lock, auto-backup trigger |
| `companies/mod.rs` | Company CRUD, normalized-name deduplication |
| `accounts/mod.rs` | Account CRUD, encrypted secrets, favorites, search |
| `backup/mod.rs` | Versioned encrypted backup envelope, integrity validation, transactional restore |
| `commands.rs` | Async Tauri command surface (delegates to modules above) |

## Frontend-to-backend integration points
| Existing UI interaction | Command(s) | Service function |
| --- | --- | --- |
| Unlock screen submit (first run) | `vault_initialize` | `backend.vaultInitialize` |
| Unlock screen submit (existing vault) | `vault_unlock` | `backend.vaultUnlock` |
| Startup / focus state | `vault_status` | `backend.vaultStatus` |
| User activity (throttled) | `touch_activity` | `backend.touchActivity` |
| Sidebar Lock → confirmation dialog | `vault_lock` | `backend.vaultLock` |
| Home counters, favorites, recent, category/company chips | `list_accounts` | `backend.listAccounts` |
| Add Account form | `create_account` | `backend.createAccount` |
| Account Details → show/copy password | `list_accounts` (decrypted in unlocked session) | `backend.listAccounts` |
| Context menu / detail Favorite | `set_favorite` | `backend.setFavorite` |
| Search box / category & company chips | client-side filter over unlocked list (SQL `search_accounts` also available) | `backend.searchAccounts` |

Backend-only commands (no visual control exists in the frozen UI; see `INTEGRATION_REQUEST.md`):
`update_account`, `delete_account`, `get_account`, `search_accounts`, `list_companies`, `create_company`, `update_company`, `delete_company`, `home_stats`, `create_backup`, `list_backups`, `restore_backup`, `set_auto_lock_minutes`, `set_auto_backup`, `vault_diagnostics`.

## Data flow and trust boundary
1. The React WebView never touches SQLite or ciphertext. It calls Tauri commands through `invoke`.
2. `VaultState` owns the single SQLite connection (`Mutex<Connection>`) and the derived vault key (`Mutex<Option<Zeroizing<[u8; 32]>>>`).
3. All secret encryption/decryption happens inside Rust. The UI receives decrypted values only while the vault is unlocked.
4. On lock, the vault key is zeroized and decrypted account state plus transient selection state in React is cleared.
5. Tauri 2 async commands (`async fn`) offload Argon2id and crypto work from the UI thread.

## ID mapping
SQLite uses UUID v4 strings for stable global IDs. The existing UI and its CSS selectors (`[data-id]`) assume numeric IDs; `src/services/backend.ts` maintains a session-scoped bidirectional map so visual components need no changes.
