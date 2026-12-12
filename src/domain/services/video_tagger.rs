use crate::domain::llm_server::{LlmConnection, LlmServerUnreachable};
use crate::domain::preferences::{AiProvider, Preferences};
use crate::domain::services::{
    VideoOwnerFinder, VideoOwnerFinderApi, VideoUpdater, VideoUpdaterApi,
};
use crate::domain::video::{UNAVAILABLE_SERVER_WAIT, Video, VideoOwner, VideoStepOutcome};
use crate::domain::video_tags::{
    OFFERED_TOPICS, SourceMoods, TaggingCall, TaggingQuestion, TopicVocabulary, VideoTags,
};
use crate::infrastructure::repositories::llm_server_repository::LlmServerRepository;
use crate::infrastructure::repositories::sqlite_preferences_repository::PreferencesRepository;
use crate::infrastructure::repositories::sqlite_video_metadata_repository::VideoMetadataRepository;
use crate::infrastructure::repositories::sqlite_video_repository::VideoRepository;
use crate::infrastructure::repositories::sqlite_video_summary_repository::VideoSummaryRepository;
use crate::infrastructure::repositories::sqlite_video_tags_repository::VideoTagsRepository;
use crate::infrastructure::shared::error_report;
use crate::infrastructure::shared::system_clock::Clock;
use anyhow::{Context, anyhow};
use std::sync::Arc;
use std::time::Instant;
use tracing::{error, info, warn};

/// Why the model isn't asked about a video.
enum Skip {
    NotWanted(&'static str),
    /// The provider can't be connected to or hasn't the model: wait for it,
    /// no attempt spent.
    Unavailable(anyhow::Error),
    /// A failed attempt.
    Failed(anyhow::Error),
    /// Reading or storing failed.
    Error(anyhow::Error),
}

impl Skip {
    fn from_server_error(error: anyhow::Error) -> Self {
        if error.is::<LlmServerUnreachable>() {
            Self::Unavailable(error)
        } else {
            Self::Failed(error)
        }
    }
}

impl From<anyhow::Error> for Skip {
    fn from(error: anyhow::Error) -> Self {
        Self::Error(error)
    }
}

/// What one tagging needs.
struct TaggingJob {
    connection: LlmConnection,
    call: TaggingCall,
    owner: VideoOwner,
}

/// Tags a video with its mood and topics — see the `video-tagging`
/// capability. Runs from the `tag_video` task.
#[derive(Clone)]
pub struct VideoTagger {
    video_owner_finder: Arc<VideoOwnerFinder>,
    preferences_repository: Arc<dyn PreferencesRepository>,
    video_metadata_repository: Arc<dyn VideoMetadataRepository>,
    video_summary_repository: Arc<dyn VideoSummaryRepository>,
    video_tags_repository: Arc<dyn VideoTagsRepository>,
    llm_server_repository: Arc<dyn LlmServerRepository>,
    clock: Arc<dyn Clock>,
    video_updater: VideoUpdater,
}

impl VideoTagger {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        video_repository: Arc<dyn VideoRepository>,
        video_owner_finder: Arc<VideoOwnerFinder>,
        preferences_repository: Arc<dyn PreferencesRepository>,
        video_metadata_repository: Arc<dyn VideoMetadataRepository>,
        video_summary_repository: Arc<dyn VideoSummaryRepository>,
        video_tags_repository: Arc<dyn VideoTagsRepository>,
        llm_server_repository: Arc<dyn LlmServerRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            video_updater: VideoUpdater::new(video_repository),
            video_owner_finder,
            preferences_repository,
            video_metadata_repository,
            video_summary_repository,
            video_tags_repository,
            llm_server_repository,
            clock,
        }
    }
}

pub trait VideoTaggerApi: Send + Sync {
    /// Asks the model for the video's mood and topics and stores them. An
    /// unusable answer, a refusal, a stop at the output limit, a server
    /// fault or a failed server check is a failed attempt; an unavailable
    /// provider re-queues the tagging in 6 h, the video untouched.
    fn tag(&self, video: &Video) -> anyhow::Result<VideoStepOutcome>;
}

impl VideoTaggerApi for VideoTagger {
    fn tag(&self, video: &Video) -> anyhow::Result<VideoStepOutcome> {
        match self.prepare(video).and_then(|job| self.ask(video, &job)) {
            Ok(()) => Ok(VideoStepOutcome::Settled),
            Err(Skip::NotWanted(reason)) => {
                info!(video_id = %video.id, reason, "skipped video tagging");
                Ok(VideoStepOutcome::Settled)
            }
            Err(Skip::Unavailable(reason)) => Ok(self.wait_for_server(video, reason)),
            Err(Skip::Failed(reason)) => self.record_failure(video, reason),
            Err(Skip::Error(error)) => Err(error),
        }
    }
}

impl VideoTagger {
    /// What the tagging needs, unless the video shouldn't be tagged now.
    fn prepare(&self, video: &Video) -> Result<TaggingJob, Skip> {
        let preferences = self.preferences_repository.find()?.unwrap_or_default();
        if !preferences.tagging_available() {
            return Err(Skip::NotWanted("AI tagging is off"));
        }
        let Some(owner) = self.video_owner_finder.find(video)? else {
            return Err(Skip::NotWanted("the video has no channel or playlist"));
        };
        if !owner.shown_on_home {
            return Err(Skip::NotWanted("its playlist is excluded from home"));
        }
        let published_at = self
            .video_metadata_repository
            .find(&video.id)?
            .map(|metadata| metadata.published_at);
        let now = self.clock.now();
        if !video.needs_tagging(published_at, now) || !video.tagging.is_due(now) {
            return Err(Skip::NotWanted("the video doesn't need tagging"));
        }
        let connection = preferences.connection().context("no Ollama URL is saved")?;
        let call = Self::call(&preferences);
        self.check_server(&connection, &call)?;
        Ok(TaggingJob {
            connection,
            call,
            owner,
        })
    }

    fn call(preferences: &Preferences) -> TaggingCall {
        match preferences.ai_provider {
            AiProvider::Ollama => TaggingCall::ollama(&preferences.tagging),
            AiProvider::Anthropic => TaggingCall::anthropic(&preferences.anthropic),
        }
    }

    fn check_server(&self, connection: &LlmConnection, call: &TaggingCall) -> Result<(), Skip> {
        self.llm_server_repository
            .find(connection)
            .map_err(Skip::from_server_error)?
            .model(&call.model)
            .map(drop)
            .with_context(|| connection.missing_model(&call.model))
            .map_err(Skip::Unavailable)
    }

    fn ask(&self, video: &Video, job: &TaggingJob) -> Result<(), Skip> {
        let question = self.question(video, &job.owner)?;
        let started = Instant::now();
        let reply = self
            .llm_server_repository
            .chat(&job.connection, &question.chat(&job.call))
            .map_err(Skip::from_server_error)?;
        if let Some(refusal) = &reply.refusal {
            return Err(Skip::Failed(anyhow!("the model refused: {refusal}")));
        }
        if reply.stopped_at_limit {
            return Err(Skip::Failed(anyhow!(
                "the model stopped at the output limit"
            )));
        }
        let answer = question
            .answer(&reply.content)
            .ok_or_else(|| Skip::Failed(anyhow!("the model's answer is unusable")))?;
        let now = self.clock.now();
        let tags = VideoTags::answered(video.id.clone(), answer, &job.call.model, now);
        self.video_tags_repository.save(&tags)?;
        self.video_updater
            .update(&video.id, |video| Some(video.mark_tagged(now)))?;
        info!(
            video_id = %video.id,
            model = %tags.model,
            input_tokens = reply.input_tokens,
            output_tokens = reply.output_tokens,
            mood = tags.mood.map_or("unsure", |mood| mood.as_str()),
            topics = %tags.topics.iter().map(|topic| topic.as_str()).collect::<Vec<_>>().join(","),
            seconds = started.elapsed().as_secs(),
            "tagged video"
        );
        Ok(())
    }

    fn question(&self, video: &Video, owner: &VideoOwner) -> anyhow::Result<TaggingQuestion> {
        let moods = SourceMoods::of(&self.video_tags_repository.list_for_source(&owner.source)?);
        let vocabulary =
            TopicVocabulary::most_used(&self.video_tags_repository.list()?, OFFERED_TOPICS);
        let metadata = self.video_metadata_repository.find(&video.id)?;
        let summary = self.video_summary_repository.find(&video.id)?;
        Ok(TaggingQuestion::new(
            video,
            &owner.source_name,
            metadata.as_ref(),
            summary.as_ref().map(|summary| &summary.text),
            moods,
            vocabulary,
        ))
    }

    fn wait_for_server(&self, video: &Video, reason: anyhow::Error) -> VideoStepOutcome {
        warn!(video_id = %video.id, %reason, "the AI provider is unavailable, waiting to tag video");
        VideoStepOutcome::RetryAt {
            at: self.clock.now() + UNAVAILABLE_SERVER_WAIT,
            reason: error_report::cause_chain(&reason),
        }
    }

    fn record_failure(
        &self,
        video: &Video,
        reason: anyhow::Error,
    ) -> anyhow::Result<VideoStepOutcome> {
        let now = self.clock.now();
        let reason = error_report::cause_chain(&reason);
        error!(video_id = %video.id, %reason, "couldn't tag video");
        let updated = self
            .video_updater
            .update(&video.id, |video| Some(video.record_tagging_failure(now)))?;
        Ok(VideoStepOutcome::retry_at_or_settled(
            updated.and_then(|video| video.tagging.next_attempt_at()),
            reason,
        ))
    }
}
