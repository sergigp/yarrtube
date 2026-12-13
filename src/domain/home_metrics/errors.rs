use crate::domain::video::ListVideosError;
use std::fmt;

#[derive(Debug)]
pub enum ReadHomeMetricsError {
    Videos(ListVideosError),
    Repository(anyhow::Error),
}

impl fmt::Display for ReadHomeMetricsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Videos(e) => write!(f, "{e}"),
            Self::Repository(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ReadHomeMetricsError {}
