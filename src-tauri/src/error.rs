use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::io::ErrorKind;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Transfer(String),
    #[error("{}", crate::i18n::pick("Dibatalkan", "Cancelled"))]
    Cancelled,
}

impl AppError {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn transfer(message: impl Into<String>) -> Self {
        Self::Transfer(message.into())
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::Io(err) => match err.kind() {
                ErrorKind::PermissionDenied => "permission",
                ErrorKind::NotFound => "notFound",
                ErrorKind::AlreadyExists => "exists",
                _ => "io",
            },
            Self::Tauri(_) => "internal",
            Self::Invalid(_) => "invalid",
            Self::Transfer(_) => "transfer",
            Self::Cancelled => "cancelled",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("kind", self.kind())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

pub type AppResult<T> = Result<T, AppError>;
