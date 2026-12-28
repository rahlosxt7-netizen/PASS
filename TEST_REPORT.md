# PASS — Test Report

## Automated checks for the current revision

The Windows GitHub Actions workflow runs:
- `npm ci`
- `npm run build` (TypeScript check and Vite production build)
- `cargo fmt --all -- --check`
- `cargo test --manifest-path src-tauri/Cargo.toml`
- `cargo build --release --manifest-path src-tauri/Cargo.toml`

The workflow must complete successfully before this revision is treated as build-verified.

## Manual Windows checks still required

- Run the packaged Tauri app with WebView2.
- Verify first-run setup, unlock, lock, and wrong-password handling.
- Verify that activity on every screen refreshes the inactivity timer.
- Verify idle auto-lock and that a stale timer cannot disarm the scheduler.
- Close the window and confirm the vault locks before the app remains in the tray.
- Test tray Open, Lock, and Exit using real Explorer tray interaction.
- Test encrypted backup creation and restore.
- Verify Arabic RTL, English, Glass, Dark, and Light.
- Install the NSIS package on a clean Windows account.

## Important

A passing compile/test workflow is not a security audit and does not prove the absence of vulnerabilities. See `SECURITY.md` for the threat model and known limitations.
