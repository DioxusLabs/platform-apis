use serde::{ser::Serializer, Serialize};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Host(#[from] platform_host::Error),
    #[cfg(target_os = "android")]
    #[error(transparent)]
    Jni(#[from] jni::errors::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// An error reported by the platform location service.
    #[error("{0}")]
    Platform(String),
    #[error("geolocation is not supported on this platform")]
    UnsupportedPlatform,
    #[error("timed out waiting for a position fix")]
    Timeout,
}

impl Serialize for Error {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.to_string().as_ref())
    }
}
