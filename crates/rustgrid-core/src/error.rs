use thiserror::Error;

/// The message is the raw driver text; the UI layer supplies the localized category label, so no
/// hard-coded English prefix leaks into the interface.
#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    DriverNotFound(String),

    #[error("{0}")]
    Connection(String),

    #[error("{0}")]
    Authentication(String),

    /// The server requires credentials the connection did not carry. Drivers return this instead
    /// of authoring a UI hint; the app resolves it to the localized `error.authentication_required`
    /// key so the guidance follows the interface language.
    #[error("authentication required")]
    AuthenticationRequired,

    /// An SSH tunnel server presented a host key that is unknown or differs from the trusted one.
    /// Nothing was sent to it. The app asks the user; a process without a UI reports the failure.
    #[error("{0}")]
    SshHostKey(Box<crate::SshHostKeyIssue>),

    #[error("{0}")]
    Query(String),

    #[error("{0}")]
    Config(String),

    #[error("{0}")]
    Other(Box<dyn std::error::Error + Send + Sync + 'static>),
}

impl Error {
    pub fn other(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Other(Box::new(error))
    }
}

pub type Result<T> = std::result::Result<T, Error>;
