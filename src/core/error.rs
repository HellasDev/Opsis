use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    PermissionDenied,
    NotFound,
    Unavailable,
    TimedOut,
    InvalidData,
    Io,
    Internal,
}

#[derive(Debug, thiserror::Error)]
#[error("{operation}: {message}")]
pub struct PlatformError {
    pub kind: ErrorKind,
    pub operation: &'static str,
    pub message: String,
    pub retryable: bool,
    #[source]
    pub source: Option<Box<dyn Error + Send + Sync>>,
}

impl PlatformError {
    pub fn new(kind: ErrorKind, operation: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            operation,
            message: message.into(),
            retryable: matches!(
                kind,
                ErrorKind::Unavailable | ErrorKind::TimedOut | ErrorKind::Io
            ),
            source: None,
        }
    }

    pub fn unavailable(operation: &'static str, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Unavailable, operation, message)
    }

    pub fn permission_denied(operation: &'static str, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::PermissionDenied, operation, message)
    }

    pub fn invalid_data(operation: &'static str, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidData, operation, message)
    }

    pub fn internal(operation: &'static str, message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Internal, operation, message)
    }

    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }
}
