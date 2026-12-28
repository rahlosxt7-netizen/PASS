# Integration Request for the Original UI Developer

Per the zero-UI-changes contract, the following issues were **documented only** and were **not** fixed by the backend engineer. No visual structure, CSS, labels, icons, i18n strings, colors, animations, or layout were modified.

## 1. Misleading prototype text on the Lock screen (`src/i18n.ts`)
- `master`/`preview`: `"Interface preview. Any text unlocks it."` (and Arabic counterpart)
- `unlock`: `"Unlock"`

**Why a frontend change is needed:** The vault now performs real Master Password verification, and first run initializes the vault. The current copy tells users any password works and hides first-run initialization semantics. Changing these strings is a text/copy decision owned by the UI designer.

**Requested change:** Provide approved strings for (a) first-run "Create master password" and (b) subsequent "Unlock" with no "any text unlocks it" claim.

## 2. Misleading Add Account / session copy (`src/i18n.ts`)
- `save`: `"Add for this session"`
- `session`: `"Nothing is stored. Added accounts disappear when the app closes."`

**Why a frontend change is needed:** Accounts are now persisted encrypted in SQLite. The existing copy contradicts the implemented behavior.

**Requested change:** Approved strings describing encrypted local storage.

## 3. Lock dialog body (`src/i18n.ts`)
- `lockBody`: `"Accounts added now stay until you close the app."`

**Why a frontend change is needed:** Locking now zeroizes the encryption key and clears decrypted data; it does not delete accounts.

## 4. Missing UI controls for required backend capabilities
The frozen UI has no controls for:
- Editing or deleting an account (context menu only has Open, Copy username, Copy password, Favorite).
- Company management (category is selected on the Add Account form only).
- Encrypted backup creation, backup listing, and restore.
- Auto-lock inactivity timeout and automatic backup configuration.
- First-run Master Password confirmation / strength guidance.
- Displaying backend error details beyond the transient toast.

**Why a frontend change is needed:** Adding controls would alter page composition and navigation appearance, which is prohibited for this role.

**Requested change:** Approve new UI controls and copy; backend commands are already implemented and documented in `ARCHITECTURE.md`.

## 5. Non-confidential metadata
Company names, account names, usernames, account numbers, and timestamps are stored in plaintext to support the existing search/filter/list screens.

**Why a frontend change is needed:** Hiding these columns would require redesigning the list/detail screens. If metadata confidentiality is required, request an updated UI specification.
