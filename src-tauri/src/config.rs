#[derive(Clone, serde::Serialize)]
pub struct AppConfig {
    pub name: &'static str,
    pub version: &'static str,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self { name: "PASS", version: env!("CARGO_PKG_VERSION") }
    }
}
