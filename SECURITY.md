# PASS Security Design and Limitations

## Threat model (intended)
PASS is a **local, single-user Windows vault**. It protects credentials at rest against someone who obtains the SQLite file or a backup file while the application is locked or closed. It does **not** defend against a compromised OS, malware with process-memory access, or an attacker who can inject code into the WebView.

## Key lifecycle
1. **Initialization** (`vault_initialize`):
   - Generate a cryptographically random 32-byte `salt` (OS RNG) and a random 32-byte **vault key** (`Vk`).
   - Derive a 32-byte **KEK** from the Master Password with **Argon2id** (`m=19456 KiB, t=2, p=1`, v0x13, 32-byte output).
   - Encrypt `Vk` with `KEK` using **XChaCha20-Poly1305** (AAD `pass:vault-key:v1`, fresh 24-byte nonce).
   - Persist `salt`, KDF params, wrapped `Vk`, wrap nonce, and `vault_initialized=1` in a single SQLite transaction.
   - Keep `Vk` in memory (`Zeroizing<[u8; 32]>`) for the unlocked session.
   - **The Master Password is never stored** — not in SQLite, not in the frontend, not in backups.
2. **Authentication / verification** (`vault_unlock`):
   - Read `salt`, `kdf_params`, `wrapped_vault_key`, `wrap_nonce`.
   - Recompute `KEK` from the entered password and attempt to unwrap `Vk`.
   - AEAD tag validation *is* the verification: wrong password, corrupted metadata, or tampering yields `InvalidPassword` / `Crypto`. Authentication and encryption-key derivation are the same Argon2id step by design, with no separate password verifier hash stored.
3. **Per-record encryption**:
   - Each account `password` and `notes` is encrypted with `Vk` using XChaCha20-Poly1305 and a fresh 24-byte nonce.
   - AAD binds each ciphertext to its record: `account:<uuid>:password` and `account:<uuid>:notes`, preventing ciphertext swapping between fields or accounts.
   - Company names, account names, usernames, account numbers and timestamps remain in plaintext to support search, sorting and filtering. **Metadata is not confidential.**
4. **Lock / auto-lock**:
   - Explicit `vault_lock`, closing the window to the tray, application exit, or inactivity timeout drops the `Zeroizing` key.
   - Inactivity is tracked from pointer, keyboard, wheel, and touch activity in the WebView (throttled to one backend notification per 5 seconds), as well as backend operations.
   - The scheduler uses one condition-variable worker and no periodic polling loop. It is re-armed from the actual last-activity timestamp after activity, settings changes, unlock, and restore.
   - The frontend clears decrypted account state and transient account selection when the backend emits `vault-locked`.
5. **Backups**:
   - Backups are versioned JSON envelopes (`format: pass-backup`, `version: 1`) containing the wrapped `Vk`, KDF metadata, and the entire database payload encrypted with `Vk` (AAD `pass:backup:v1`).
   - Backups never contain plaintext account passwords or notes. The Master Password is required to restore.

## Libraries
- `argon2 0.5` (Argon2id)
- `chacha20poly1305 0.10` (XChaCha20-Poly1305)
- `rand 0.8` (`OsRng`)
- `zeroize 1` (`Zeroizing`)
- `rusqlite 0.32` (bundled SQLite, WAL, foreign keys)

No custom cryptographic primitives; no hardcoded keys.

## Memory-handling limitations (honest disclosure)
- `Zeroizing` wipes the derived KEK and the vault key on drop, but Rust's allocator may retain copies, and memory pages can be swapped to disk. Windows memory protection (`VirtualLock`) is **not** implemented.
- Decrypted account values exist in Rust `String`s and in the WebView's JS heap while unlocked; they are not zeroized in JS. Clipboard contents are managed by Windows and are not cleared automatically.
- Argon2id is CPU/memory intensive; new vaults use 19 MiB, 2 iterations, one lane. Imported KDF parameters are bounded (8–128 MiB, 1–10 iterations, 1–4 lanes) before memory allocation to limit malicious-backup resource exhaustion.
- New Master Passwords must contain at least 8 Unicode characters; existing vaults remain unlockable with their original password for compatibility.

## Remaining risks and production requirements
- No OS credential guard, no Windows Hello / DPAPI binding, no hardware-backed key storage.
- Clipboard contents are not automatically cleared. Automatic backups have no rotation/retention limit.
- No anti-brute-force throttle beyond Argon2id cost; no rate limiting on repeated unlock calls.
- No independent third-party cryptographic audit or code review.
- SQLite database file permissions rely on Windows user-profile ACLs; no explicit ACL hardening.
- WebView CSP is inherited from the original `tauri.conf.json`; no additional hardening was added to avoid changing behavior.
- Backups are stored locally only; no off-site redundancy.
- **Passing the automated tests does not establish production security.**
