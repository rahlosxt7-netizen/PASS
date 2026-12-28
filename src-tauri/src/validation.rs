use crate::errors::{AppError, AppResult};

pub const ALLOWED_CATEGORIES: &[&str] = &["work", "personal", "finance", "social"];

pub fn validate_name(value: &str, field: &str, max_len: usize) -> AppResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!("{field} is required")));
    }
    if trimmed.chars().count() > max_len {
        return Err(AppError::Validation(format!("{field} is too long (max {max_len})")));
    }
    Ok(trimmed.to_string())
}

pub fn validate_optional(value: &str, max_len: usize, field: &str) -> AppResult<String> {
    let trimmed = value.trim();
    if trimmed.chars().count() > max_len {
        return Err(AppError::Validation(format!("{field} is too long (max {max_len})")));
    }
    Ok(trimmed.to_string())
}

pub fn validate_category(value: &str) -> AppResult<String> {
    let v = value.trim().to_lowercase();
    if !ALLOWED_CATEGORIES.contains(&v.as_str()) {
        return Err(AppError::Validation(format!("Invalid category: {value}")));
    }
    Ok(v)
}

pub fn validate_password(value: &str) -> AppResult<String> {
    if value.is_empty() {
        return Err(AppError::Validation("Password is required".into()));
    }
    if value.chars().count() > 4096 {
        return Err(AppError::Validation("Password is too long".into()));
    }
    Ok(value.to_string())
}
