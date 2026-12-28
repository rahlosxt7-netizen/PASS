use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::errors::{AppError, AppResult};
use crate::validation::{validate_category, validate_name};
use crate::vault::now_iso;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Company {
    pub id: String,
    pub name: String,
    pub category: String,
    pub logo_ref: String,
    pub is_custom: bool,
    pub created_at: String,
    pub updated_at: String,
}

fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase()
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Company> {
    Ok(Company {
        id: row.get("id")?,
        name: row.get("name")?,
        category: row.get("category")?,
        logo_ref: row.get("logo_ref")?,
        is_custom: row.get::<_, i64>("is_custom")? != 0,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

pub fn create(conn: &Connection, name: &str, category: &str, logo_ref: &str, is_custom: bool) -> AppResult<Company> {
    let name = validate_name(name, "Company name", 120)?;
    let category = validate_category(category)?;
    let norm = normalize_name(&name);
    if let Some(existing) = find_by_norm(conn, &norm)? {
        return Err(AppError::Conflict(format!("Company '{}' already exists", existing.name)));
    }
    let now = now_iso();
    let company = Company {
        id: Uuid::new_v4().to_string(),
        name,
        category,
        logo_ref: logo_ref.trim().to_string(),
        is_custom,
        created_at: now.clone(),
        updated_at: now,
    };
    conn.execute(
        "INSERT INTO companies(id,name,name_norm,category,logo_ref,is_custom,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![company.id, company.name, norm, company.category, company.logo_ref, company.is_custom as i64, company.created_at, company.updated_at],
    )?;
    Ok(company)
}

pub fn find_or_create(conn: &Connection, name: &str, category: &str) -> AppResult<Company> {
    let name = validate_name(name, "Company name", 120)?;
    let category = validate_category(category)?;
    let norm = normalize_name(&name);
    if let Some(existing) = find_by_norm(conn, &norm)? {
        // Keep existing company; do not duplicate. Update category only if it was empty (unlikely).
        return Ok(existing);
    }
    let now = now_iso();
    let company = Company {
        id: Uuid::new_v4().to_string(),
        name,
        category,
        logo_ref: String::new(),
        is_custom: true,
        created_at: now.clone(),
        updated_at: now,
    };
    conn.execute(
        "INSERT INTO companies(id,name,name_norm,category,logo_ref,is_custom,created_at,updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![company.id, company.name, norm, company.category, company.logo_ref, company.is_custom as i64, company.created_at, company.updated_at],
    )?;
    Ok(company)
}

pub fn find_by_norm(conn: &Connection, norm: &str) -> AppResult<Option<Company>> {
    let mut stmt = conn.prepare("SELECT * FROM companies WHERE name_norm = ?1")?;
    let row = stmt.query_row(params![norm], map_row).optional()?;
    Ok(row)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Company> {
    let mut stmt = conn.prepare("SELECT * FROM companies WHERE id = ?1")?;
    let row = stmt.query_row(params![id], map_row).optional()?;
    row.ok_or_else(|| AppError::NotFound("company not found".into()))
}

pub fn list(conn: &Connection) -> AppResult<Vec<Company>> {
    let mut stmt = conn.prepare("SELECT * FROM companies ORDER BY name COLLATE NOCASE ASC")?;
    let rows = stmt.query_map([], map_row)?;
    let mut out = Vec::new();
    for r in rows { out.push(r?); }
    Ok(out)
}

pub fn update(conn: &Connection, id: &str, name: &str, category: &str, logo_ref: &str, is_custom: bool) -> AppResult<Company> {
    let existing = get(conn, id)?;
    let name = validate_name(name, "Company name", 120)?;
    let category = validate_category(category)?;
    let norm = normalize_name(&name);
    if let Some(other) = find_by_norm(conn, &norm)? {
        if other.id != id {
            return Err(AppError::Conflict(format!("Company '{}' already exists", other.name)));
        }
    }
    let now = now_iso();
    conn.execute(
        "UPDATE companies SET name=?1,name_norm=?2,category=?3,logo_ref=?4,is_custom=?5,updated_at=?6 WHERE id=?7",
        params![name, norm, category, logo_ref.trim(), is_custom as i64, now, id],
    )?;
    Ok(Company { id: existing.id, name, category, logo_ref: logo_ref.trim().to_string(), is_custom, created_at: existing.created_at, updated_at: now })
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let n = conn.execute("DELETE FROM companies WHERE id = ?1", params![id])?;
    if n == 0 { return Err(AppError::NotFound("company not found".into())); }
    Ok(())
}
