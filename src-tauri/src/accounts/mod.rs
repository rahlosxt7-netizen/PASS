use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::companies;
use crate::crypto;
use crate::errors::{AppError, AppResult};
use crate::validation::{validate_name, validate_optional, validate_password};
use crate::vault::now_iso;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountView {
    pub id: String,
    pub company_id: String,
    pub company: String,
    pub name: String,
    pub user: String,
    pub password: String,
    pub number: String,
    pub category: String,
    pub notes: String,
    pub fav: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateAccountInput {
    pub company: String,
    pub name: String,
    pub user: String,
    pub password: String,
    pub number: String,
    pub category: String,
    pub notes: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateAccountInput {
    pub id: String,
    pub company: String,
    pub name: String,
    pub user: String,
    pub password: String,
    pub number: String,
    pub category: String,
    pub notes: String,
}

struct AccountRow {
    id: String,
    company_id: String,
    company_name: String,
    category: String,
    name: String,
    username: String,
    password_ciphertext: String,
    password_nonce: String,
    account_number: String,
    notes_ciphertext: String,
    notes_nonce: String,
    is_favorite: bool,
    created_at: String,
    updated_at: String,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AccountRow> {
    Ok(AccountRow {
        id: row.get("id")?,
        company_id: row.get("company_id")?,
        company_name: row.get("company_name")?,
        category: row.get("category")?,
        name: row.get("name")?,
        username: row.get("username")?,
        password_ciphertext: row.get("password_ciphertext")?,
        password_nonce: row.get("password_nonce")?,
        account_number: row.get("account_number")?,
        notes_ciphertext: row.get("notes_ciphertext")?,
        notes_nonce: row.get("notes_nonce")?,
        is_favorite: row.get::<_, i64>("is_favorite")? != 0,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

const SELECT_SQL: &str = "SELECT a.id, a.company_id, c.name as company_name, c.category, a.name, a.username,
    a.password_ciphertext, a.password_nonce, a.account_number, a.notes_ciphertext, a.notes_nonce,
    a.is_favorite, a.created_at, a.updated_at
    FROM accounts a JOIN companies c ON c.id = a.company_id";

fn decrypt_row(row: AccountRow, key: &[u8; 32]) -> AppResult<AccountView> {
    let pw_aad = format!("account:{}:password", row.id);
    let notes_aad = format!("account:{}:notes", row.id);
    let password = crypto::decrypt_secret(key, &row.password_ciphertext, &row.password_nonce, pw_aad.as_bytes())?;
    let notes = if row.notes_ciphertext.is_empty() {
        String::new()
    } else {
        crypto::decrypt_secret(key, &row.notes_ciphertext, &row.notes_nonce, notes_aad.as_bytes())?
    };
    Ok(AccountView {
        id: row.id,
        company_id: row.company_id,
        company: row.company_name,
        name: row.name,
        user: row.username,
        password,
        number: row.account_number,
        category: row.category,
        notes,
        fav: row.is_favorite,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub fn create(conn: &Connection, key: &[u8; 32], input: CreateAccountInput) -> AppResult<AccountView> {
    let name = validate_name(&input.name, "Account name", 160)?;
    let user = validate_optional(&input.user, 320, "Username")?;
    let password = validate_password(&input.password)?;
    let number = validate_optional(&input.number, 120, "Account number")?;
    let notes = validate_optional(&input.notes, 8000, "Notes")?;

    let company = companies::find_or_create(conn, &input.company, &input.category)?;
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let pw_aad = format!("account:{}:password", id);
    let notes_aad = format!("account:{}:notes", id);
    let (pw_ct, pw_nonce) = crypto::encrypt_secret(key, &password, pw_aad.as_bytes())?;
    let (notes_ct, notes_nonce) = if notes.is_empty() {
        (String::new(), String::new())
    } else {
        crypto::encrypt_secret(key, &notes, notes_aad.as_bytes())?
    };

    conn.execute(
        "INSERT INTO accounts(id,company_id,name,username,password_ciphertext,password_nonce,account_number,notes_ciphertext,notes_nonce,is_favorite,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,0,?10,?11)",
        params![id, company.id, name, user, pw_ct, pw_nonce, number, notes_ct, notes_nonce, now, now],
    )?;

    Ok(AccountView {
        id,
        company_id: company.id,
        company: company.name,
        name,
        user,
        password,
        number,
        category: company.category,
        notes,
        fav: false,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn get(conn: &Connection, key: &[u8; 32], id: &str) -> AppResult<AccountView> {
    let sql = format!("{} WHERE a.id = ?1", SELECT_SQL);
    let mut stmt = conn.prepare(&sql)?;
    let row = stmt.query_row(params![id], map_row).optional()?;
    let row = row.ok_or_else(|| AppError::NotFound("account not found".into()))?;
    decrypt_row(row, key)
}

pub fn list(conn: &Connection, key: &[u8; 32]) -> AppResult<Vec<AccountView>> {
    let sql = format!("{} ORDER BY a.updated_at DESC, a.name COLLATE NOCASE ASC", SELECT_SQL);
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], map_row)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(decrypt_row(row?, key)?);
    }
    Ok(out)
}

pub fn update(conn: &Connection, key: &[u8; 32], input: UpdateAccountInput) -> AppResult<AccountView> {
    let existing = get(conn, key, &input.id)?;
    let name = validate_name(&input.name, "Account name", 160)?;
    let user = validate_optional(&input.user, 320, "Username")?;
    let password = validate_password(&input.password)?;
    let number = validate_optional(&input.number, 120, "Account number")?;
    let notes = validate_optional(&input.notes, 8000, "Notes")?;
    let company = companies::find_or_create(conn, &input.company, &input.category)?;

    let now = now_iso();
    let pw_aad = format!("account:{}:password", input.id);
    let notes_aad = format!("account:{}:notes", input.id);
    let (pw_ct, pw_nonce) = crypto::encrypt_secret(key, &password, pw_aad.as_bytes())?;
    let (notes_ct, notes_nonce) = if notes.is_empty() {
        (String::new(), String::new())
    } else {
        crypto::encrypt_secret(key, &notes, notes_aad.as_bytes())?
    };

    conn.execute(
        "UPDATE accounts SET company_id=?1,name=?2,username=?3,password_ciphertext=?4,password_nonce=?5,account_number=?6,notes_ciphertext=?7,notes_nonce=?8,updated_at=?9 WHERE id=?10",
        params![company.id, name, user, pw_ct, pw_nonce, number, notes_ct, notes_nonce, now, input.id],
    )?;

    Ok(AccountView {
        id: input.id,
        company_id: company.id,
        company: company.name,
        name,
        user,
        password,
        number,
        category: company.category,
        notes,
        fav: existing.fav,
        created_at: existing.created_at,
        updated_at: now,
    })
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let n = conn.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
    if n == 0 { return Err(AppError::NotFound("account not found".into())); }
    Ok(())
}

pub fn set_favorite(conn: &Connection, key: &[u8; 32], id: &str, fav: bool) -> AppResult<AccountView> {
    let now = now_iso();
    let n = conn.execute("UPDATE accounts SET is_favorite=?1, updated_at=?2 WHERE id=?3", params![fav as i64, now, id])?;
    if n == 0 { return Err(AppError::NotFound("account not found".into())); }
    get(conn, key, id)
}

pub fn search(conn: &Connection, key: &[u8; 32], query: &str) -> AppResult<Vec<AccountView>> {
    let q = format!("%{}%", query.trim().to_lowercase());
    let sql = format!("{} WHERE lower(a.name) LIKE ?1 OR lower(a.username) LIKE ?1 OR lower(c.name) LIKE ?1 OR lower(a.account_number) LIKE ?1 ORDER BY a.updated_at DESC", SELECT_SQL);
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![q], map_row)?;
    let mut out = Vec::new();
    for row in rows { out.push(decrypt_row(row?, key)?); }
    Ok(out)
}
