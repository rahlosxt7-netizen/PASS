# PASS — Build and Verification Status

## Scope of this maintenance revision

This report describes the source changes in this revision. It does not reuse the previous release's build results as proof that this revision compiles.

## Changes in this revision

- Removed bundled Apple SF font files. Typography now uses Windows-native Segoe UI Variable / Segoe UI and system Arabic fallbacks; no Apple font binary is redistributed.
- Enforced an eight-character minimum for newly initialized Master Passwords in Rust. Existing vault unlock remains backward-compatible.
- Bounded KDF parameters read from backup envelopes before Argon2id allocates memory.
- Added throttled frontend activity notifications and backend timer re-arming.
- Re-armed auto-lock from the actual last-activity timestamp and prevented the worker from becoming permanently disarmed after a stale deadline.
- Lock and clear frontend account state when the window is closed to the system tray.
- Re-armed auto-lock after company operations, backup operations, and backup restore.
- Added `.gitignore` and a Windows CI workflow.

## Verification status

The source archive was inspected and edited in a Linux environment. Node.js is available, but Rust/Cargo and the Windows Tauri toolchain are not installed in that environment.

Therefore, for this revision:
- TypeScript/Vite build: pending local/CI execution.
- `cargo fmt --check`: pending Windows CI.
- `cargo test`: pending Windows CI.
- `cargo build --release`: pending Windows CI.
- Tauri installer build and interactive tray/WebView testing: pending Windows machine verification.

Do not treat the earlier `BUILD_REPORT.md` results or the old `OLD-BUILD-without-new-changes` binaries as validation of this revision.

## Release gate

A release should be produced only after the GitHub Actions workflow passes and the Windows application is manually checked for:
1. first-run initialization and existing-vault unlock;
2. create/edit/delete/favorite/search account operations;
3. encrypted backup and restore;
4. auto-lock while idle and no premature lock while actively using the app;
5. close-to-tray immediately locking the vault;
6. tray Open, Lock, and Exit actions;
7. Arabic RTL and English rendering on Windows 10 and Windows 11.
