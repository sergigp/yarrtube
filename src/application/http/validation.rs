use super::error::ApiError;
use crate::domain::category::CategoryId;
use crate::domain::home_visit::{HomeRow, HomeSpot, HomeVisitId, RowPosition};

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

/// The home card at `row` (of category `category_id`, for the category row)
/// and `position` in visit `visit_id`, from a request's raw fields.
pub fn home_spot_of(
    visit_id: HomeVisitId,
    row: Option<String>,
    position: Option<i64>,
    category_id: Option<String>,
) -> Result<HomeSpot, ApiError> {
    let category_id = category_id.map(CategoryId::new).transpose()?;
    let row = HomeRow::new(&required(row, MISSING_ROW)?, category_id)?;
    let position = RowPosition::new(required(position, MISSING_ROW_POSITION)?)?;
    Ok(HomeSpot {
        visit_id,
        row,
        position,
    })
}
