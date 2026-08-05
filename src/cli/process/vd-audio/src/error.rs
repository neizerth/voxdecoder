//! Error types for vd-audio.

use std::fmt;

#[derive(Debug)]
pub enum AudioError {
    Usage(String),
    RuntimeUnreachable(String),
    JobFailed(String),
    NoMediaFiles(String),
    Ambiguous(String),
    Other(String),
}

impl AudioError {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Usage(_) => 2,
            Self::RuntimeUnreachable(_) => 4,
            Self::JobFailed(_) => 1,
            Self::NoMediaFiles(_) => 3,
            Self::Ambiguous(_) => 2,
            Self::Other(_) => 1,
        }
    }
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) => write!(f, "{}", msg),
            Self::RuntimeUnreachable(msg) => write!(f, "{}", msg),
            Self::JobFailed(msg) => write!(f, "{}", msg),
            Self::NoMediaFiles(msg) => write!(f, "{}", msg),
            Self::Ambiguous(msg) => write!(f, "{}", msg),
            Self::Other(msg) => write!(f, "{}", msg),
        }
    }
}

impl From<String> for AudioError {
    fn from(msg: String) -> Self {
        Self::Other(msg)
    }
}

impl From<&str> for AudioError {
    fn from(msg: &str) -> Self {
        Self::Other(msg.to_string())
    }
}
