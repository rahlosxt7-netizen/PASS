# PASS maintenance handoff — 28 December 2026

## Source changes included
- Lock vault immediately when the main window is closed to tray; the lock event clears account data and transient selection in React.
- Track pointer, keyboard, wheel, and touch activity, throttled to one backend call per five seconds.
- Calculate auto-lock deadlines from the last activity timestamp; re-arm after all company, backup, restore, unlock, and account operations.
- Enforce at least eight Unicode characters for new Master Passwords in Rust while preserving unlock compatibility for existing vaults.
- Bound Argon2id parameters loaded from backups to 8–128 MiB, 1–10 iterations, 1–4 lanes, and 32-byte output.
- Add regression coverage for weak/oversized KDF parameters, short Master Password initialization, and auto-lock remaining time.
- Remove Apple SF font binaries and use Segoe UI Variable / Segoe UI / Arabic system fallbacks.
- Add `.gitignore`, Windows GitHub Actions workflow, and updated security/build/test docs.

## Visual scope
No JSX layout, screen structure, spacing, colors, icons, navigation, or animation changes were made. Typography family selection changed only.

## Verification limitations
- `npm ci` did not complete because the environment could not retrieve all npm packages within its execution window. Running `npm run build` consequently reports missing React/Tauri packages; this is an environment/dependency-install failure, not a successful build.
- Cargo/Rust are not installed in this environment, so Rust tests and compilation were not run.
- Windows Tauri runtime, tray mouse interaction, installer, and font rendering still require Windows verification.
- The GitHub integration currently returns no installed repositories for the connected account, so this archive has not been pushed to the public repository.

## Use
Replace the project source with this archive, run `npm ci`, then `npm run build`, `cargo test --manifest-path src-tauri/Cargo.toml`, and `npm run tauri build` on Windows. GitHub Actions is configured to run frontend and Rust checks on push/PR.
