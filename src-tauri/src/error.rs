use thiserror::Error;

/// Structured, user-friendly errors. Every variant serializes to a plain
/// string across the IPC boundary so the frontend can show it directly.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("File error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Database error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Catalog error: {0}")]
    Catalog(String),

    #[error("Torrent error: {0}")]
    Torrent(String),

    #[error("Game not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Could not launch game: {0}")]
    Launch(String),

    #[error("Not enough disk space: need {needed} bytes, only {available} bytes free")]
    DiskSpace { needed: u64, available: u64 },

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
