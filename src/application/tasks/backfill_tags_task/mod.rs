use crate::domain::services::{TagBackfiller, TagBackfillerApi};
use crate::domain::task::{Task, TaskOutcome};
use crate::infrastructure::shared::task_handler::{TaskHandler, unexpected_task};

/// Queues the tagging of the videos still to tag (see the `video-tagging`
/// capability).
pub struct BackfillTagsTask {
    tag_backfiller: TagBackfiller,
}

impl BackfillTagsTask {
    pub fn new(tag_backfiller: TagBackfiller) -> Self {
        Self { tag_backfiller }
    }
}

impl TaskHandler for BackfillTagsTask {
    fn handle(&self, task: &Task) -> anyhow::Result<TaskOutcome> {
        let Task::BackfillTags = task else {
            return Err(unexpected_task(task));
        };
        self.tag_backfiller.backfill()?;
        Ok(TaskOutcome::Done)
    }
}

#[cfg(test)]
mod tests;
