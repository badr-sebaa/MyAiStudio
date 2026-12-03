use serde::{Serialize, Serializer};

/// Erreur applicative unique, sérialisée en simple message pour l'interface.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Msg(String),
    #[error("Base de données : {0}")]
    Db(#[from] rusqlite::Error),
    #[error("Réseau : {0}")]
    Http(#[from] reqwest::Error),
    #[error("Fichier : {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON invalide : {0}")]
    Json(#[from] serde_json::Error),
    #[error("Tauri : {0}")]
    Tauri(#[from] tauri::Error),
    #[error("Opération annulée")]
    Cancelled,
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl From<String> for AppError {
    fn from(s: String) -> Self {
        AppError::Msg(s)
    }
}

impl From<&str> for AppError {
    fn from(s: &str) -> Self {
        AppError::Msg(s.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// `bail!("message {}", x)` : retourne immédiatement une erreur `AppError::Msg`.
#[macro_export]
macro_rules! bail {
    ($($t:tt)*) => {
        return Err($crate::error::AppError::Msg(format!($($t)*)))
    };
}
