use crate::domain::services::{VideoTagger, VideoTaggerApi};
use crate::domain::task::{Task, TaskOutcome};
use crate::domain::video::VideoId;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::shared::task_handler::{TaskHandler, unexpected_task};
use std::sync::Arc;

/// Tags one video with its mood and topics, scheduled by the video sync and
/// the tag backfill (see the `video-tagging` capability).
pub struct TagVideoTask {
    video_repository: Arc<dyn VideoRepository>,
    video_tagger: Arc<VideoTagger>,
}

impl TagVideoTask {
    pub fn new(video_repository: Arc<dyn VideoRepository>, video_tagger: Arc<VideoTagger>) -> Self {
        Self {
            video_repository,
            video_tagger,
        }
    }
}

impl TaskHandler for TagVideoTask {
    fn handle(&self, task: &Task) -> anyhow::Result<TaskOutcome> {
        let Task::TagVideo { video_id } = task else {
            return Err(unexpected_task(task));
        };
        let video_id = VideoId::new(video_id.clone())?;
        let Some(video) = self.video_repository.find(&video_id)? else {
            return Ok(TaskOutcome::Done);
        };
        self.video_tagger.tag(&video).map(TaskOutcome::from)
    }
}

#[cfg(test)]
mod tests;
