# Maintenance and security fixes, 28 December 2026

- Replaced bundled Apple SF font files with Windows-native Segoe UI Variable / Segoe UI system typography and Arabic system fallbacks. The font files are no longer included.
- Enforced the minimum length for newly created Master Passwords in Rust.
- Added safe bounds for KDF parameters imported from encrypted backups and regression tests for rejected values.
- Added throttled real user-activity notifications to the backend auto-lock scheduler.
- Re-armed the timer from the true last-activity timestamp and after company, backup, and restore operations.
- Closing the main window to the tray now locks the vault and emits the lock event so decrypted UI state is cleared.
- Added `.gitignore`, Windows CI, and updated security/build/test documentation.

## Verification status
The current revision has not yet been built in this environment. `npm ci` could not complete before the environment timeout, and Cargo/Rust are not installed here. See `BUILD_REPORT.md` and `TEST_REPORT.md`; do not treat previous release results as validation of these changes.

---

# UI update, 28 December 2026
- New logo (lock screen, title bar, sidebar, About, Windows icon) and SF Pro / SF Arabic fonts.
- First run asks for the master password twice, minimum 8 characters (checked in the UI only).
- Account edit and delete; auto-lock, automatic backup, back up and restore in Settings.
- Corrected text about storage; "Recent" now shows the newest accounts; error messages stay longer.
- Rust source and database format unchanged.

## Checks
Passed: TypeScript check; headless Chromium run with React 18 and a **simulated** backend (create vault, add, edit, back up, delete, Arabic), no console errors.
Not run: Vite build, Rust build and tests, the real Tauri app, restore.

## Before release
Apple's licence does not allow SF fonts in a Windows app. Replace the two files in `src/assets/fonts` and check `src/brand.css`.
