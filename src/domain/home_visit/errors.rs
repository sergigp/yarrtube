use super::home_visit_id::HomeVisitId;
use crate::domain::video::VideoId;
use std::fmt;

#[derive(Debug)]
pub enum OpenHomeVisitError {
    Repository(anyhow::Error),
}

impl fmt::Display for OpenHomeVisitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repository(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for OpenHomeVisitError {}

#[derive(Debug)]
pub enum RecordImpressionError {
    VisitNotFound(HomeVisitId),
    VideoNotFound(VideoId),
    Repository(anyhow::Error),
}

impl fmt::Display for RecordImpressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VisitNotFound(id) => write!(f, "home visit {} not found", id.value()),
            Self::VideoNotFound(id) => write!(f, "video {id} not found"),
            Self::Repository(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for RecordImpressionError {}
