use crate::domain::home_visit::HomeVisitId;
use crate::domain::video::VideoId;
use std::fmt;

#[derive(Debug)]
pub enum RecordPlayError {
    VideoNotFound(VideoId),
    VisitNotFound(HomeVisitId),
    Repository(anyhow::Error),
}

impl fmt::Display for RecordPlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VideoNotFound(id) => write!(f, "video {id} not found"),
            Self::VisitNotFound(id) => write!(f, "home visit {} not found", id.value()),
            Self::Repository(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RecordPlayError {}
