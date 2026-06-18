use thiserror::Error;

// Centralized error handling enum for the entire IDM project
#[derive(Debug, Error)]
pub enum IdmError {
    #[error("Error: Invalid or unsupported URL format.")]
    InvalidUrl,

    #[error("Error: Missing value for parameter '{0}'.")]
    MissingArgument(String),

    #[error("Error: Invalid argument. {0}")]
    InvalidArgument(String),

    #[error("State file is corrupted or unreadable: {0}")]
    StateError(#[from] postcard::Error),

    #[error("System I/O Error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Failed to allocate disk space: {0}")]
    AllocationError(String),

    #[error("Network Error: {0}")]
    NetworkError(#[from] reqwest::Error),

    #[error("Worker thread crashed or task was cancelled: {0}")]
    TaskJoinError(#[from] tokio::task::JoinError),
}
