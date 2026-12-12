use super::error::ApiError;

pub const MISSING_VIDEO_ID: &str = "video_id is required";
pub const MISSING_ROW: &str = "row is required";
pub const MISSING_ROW_POSITION: &str = "position is required";
pub const MISSING_ORIGIN: &str = "origin is required";
pub const MISSING_HOME_VISIT: &str = "visit_id is required for a play from the home";
pub const MISSING_QUALITY: &str = "Quality must be one of \"high\", \"mid\", or \"low\" (missing)";
pub const MISSING_SUMMARIES: &str = "Summaries setting must be true or false (missing)";
pub const MISSING_CATEGORIZATION: &str = "Categorization setting must be true or false (missing)";
pub const MISSING_POSITION: &str = "Playback position must not be negative (missing)";
pub const MISSING_SEARCH_TEXT: &str = "Search text must be at least 2 characters (missing)";
pub const MISSING_TASK_IDS: &str = "At least one task id must be given (missing)";
pub const MISSING_WAS_WATCHED: &str = "Whether the video was watched must be stated (missing)";

/// Unwraps a field the request must carry, rejecting the request with a
/// `400 Bad Request` whose message is `missing_message` when it is absent.
pub fn required<T>(value: Option<T>, missing_message: &str) -> Result<T, ApiError> {
    value.ok_or_else(|| ApiError::bad_request(missing_message))
}
