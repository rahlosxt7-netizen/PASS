# PASS — Windows Password Manager
hi im just wanna saying the app will be have a just one Release , bye , u can edit it or change anything 
PASS is a local-first Windows password manager built with Tauri 2, React + TypeScript, Rust, and SQLite. The vault encrypts account passwords and notes locally and supports encrypted backups.

The interface layout and visual components remain unchanged in this maintenance pass. Typography now uses Windows-native Segoe UI Variable / Segoe UI with Arabic system fallbacks; proprietary Apple SF font files are not bundled.

## Requirements (Windows 10/11)
- Node.js 20+
- Rust stable with MSVC toolchain (`rustup default stable-msvc`)
- Visual Studio C++ Build Tools
- WebView2 Runtime
- For MSI installer: WiX Toolset v3 (`wix311` on PATH)

## Install and develop
```powershell
npm install
npm run tauri dev
```

## Build frontend only
```powershell
npm run build
```

## Build Windows release executable / installer
```powershell
npm run tauri build
```
Outputs appear under `src-tauri/target/release/` (executable) and `src-tauri/target/release/bundle/`.

## Run automated backend tests
```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo test --manifest-path src-tauri/Cargo.toml
```

## First run
On first launch the vault is uninitialized. Enter a Master Password of at least 8 characters in the existing unlock screen to **initialize** the vault. Subsequent launches require the same Master Password to unlock. There is no recovery if the Master Password is forgotten; use encrypted backups before changing it.

## Data location
- Database: `%APPDATA%\com.pass.desktop\pass.sqlite3`
- Encrypted backups: `%APPDATA%\com.pass.desktop\backups\`

## Keyboard shortcuts
- `Ctrl+K` focuses search; `Escape` clears it.
- Right-click an account row for the existing context menu.

## Documentation
- `ARCHITECTURE.md` — module layout and frontend-to-backend integration points
- `SECURITY.md` — cryptographic design, key lifecycle, limitations
- `DATABASE.md` — schema and migrations
- `INTEGRATION_REQUEST.md` — UI text/control issues requiring the original designer's approval
- `BUILD_REPORT.md` — current verification status (historical results are labelled)
- `TEST_REPORT.md` — test scope and current CI status
# PASS — Secure Password Manager

PASS is a lightweight, offline-first password manager designed to securely store and manage passwords and sensitive account information locally on your device.

## Features

- **Encrypted Vault:** Securely stores passwords and sensitive information in an encrypted local database.
- **Master Password:** Protects the vault with a single master password.
- **Strong Encryption:** Uses Argon2id for key derivation and XChaCha20-Poly1305 for authenticated encryption.
- **Account Management:** Add, edit, delete, and organize saved accounts.
- **Fast Search:** Quickly find stored accounts and credentials.
- **Automatic Locking:** Automatically locks the vault after inactivity or when the application closes.
- **Encrypted Backups:** Export and import encrypted vault backups.
- **Offline-First:** Works without an internet connection. Your vault stays on your device.
- **Modern Interface:** Clean and intuitive user interface focused on simplicity and usability.

## Tech Stack

- Tauri 2
- Rust
- React
- TypeScript
- Vite
- SQLite
- Argon2id
- XChaCha20-Poly1305

## Philosophy

PASS is built around three principles:

- **Privacy:** Keep sensitive data local.
- **Security:** Protect stored credentials with modern cryptography.
- **Simplicity:** Make password management fast and straightforward.

**PASS — Your passwords. Your device. Your control.**
