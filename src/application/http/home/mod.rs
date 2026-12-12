pub mod dto;

use super::blocking::run_blocking;
use super::error::ApiError;
use super::validation::{MISSING_VIDEO_ID, home_spot_of, required};
use crate::domain::home_metrics::{MetricsWeeks, ReadHomeMetricsError};
use crate::domain::home_visit::{HomeVisitId, OpenHomeVisitError, RecordImpressionError};
use crate::domain::services::{
    HomeMetricsReader, HomeMetricsReaderApi, HomeVisitRecorder, HomeVisitRecorderApi,
};
use crate::domain::video::VideoId;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use dto::{HomeMetricsQuery, HomeMetricsResponse, HomeVisitResponse, RecordImpressionRequest};

const DEFAULT_WEEKS: &str = "8";

pub async fn start_home_visit(
    State(home_visit_recorder): State<HomeVisitRecorder>,
) -> Result<Json<HomeVisitResponse>, ApiError> {
    let visit = run_blocking(move || home_visit_recorder.open())
        .await?
        .map_err(|error| match error {
            e @ OpenHomeVisitError::Repository(_) => ApiError::internal(e),
        })?;
    Ok(Json(HomeVisitResponse::from(visit)))
}

pub async fn record_home_impression(
    State(home_visit_recorder): State<HomeVisitRecorder>,
    Path(id): Path<i64>,
    Json(request): Json<RecordImpressionRequest>,
) -> Result<StatusCode, ApiError> {
    let visit_id = HomeVisitId::new(id)?;
    let video_id = VideoId::new(required(request.video_id, MISSING_VIDEO_ID)?)?;
    let spot = home_spot_of(visit_id, request.row, request.position, request.category_id)?;

    run_blocking(move || home_visit_recorder.record_impression(&video_id, spot))
        .await?
        .map_err(|error| match error {
            e @ (RecordImpressionError::VisitNotFound(_)
            | RecordImpressionError::VideoNotFound(_)) => ApiError::new(StatusCode::NOT_FOUND, e),
            e @ RecordImpressionError::Repository(_) => ApiError::internal(e),
        })?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn home_metrics(
    State(home_metrics_reader): State<HomeMetricsReader>,
    Query(query): Query<HomeMetricsQuery>,
) -> Result<Json<HomeMetricsResponse>, ApiError> {
    let weeks = MetricsWeeks::new(query.weeks.as_deref().unwrap_or(DEFAULT_WEEKS))?;
    let metrics = run_blocking(move || home_metrics_reader.read(weeks))
        .await?
        .map_err(|error| match error {
            e @ (ReadHomeMetricsError::Videos(_) | ReadHomeMetricsError::Repository(_)) => {
                ApiError::internal(e)
            }
        })?;
    Ok(Json(HomeMetricsResponse::from(metrics)))
}

#[cfg(test)]
mod tests;
