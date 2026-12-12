use crate::domain::shared::Quality;
use crate::domain::video::{
    ChaptersProbe, DownloadAttempt, DownloadFailure, DownloadedVideo, FetchedThumbnail,
    QualityProbe, ThumbnailFetch, VideoChapter,
};
use crate::domain::video_transcript::{
    CaptionProbe, CaptionSource, CaptionTrack, CaptionTracks, FetchedSubtitles,
};
use anyhow::{Result, anyhow};
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::info;

/// One video discovered by `list_channel_videos`, in the order `yt-dlp`
/// printed it (newest first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelVideoEntry {
    pub youtube_id: String,
    pub title: String,
}

/// Names every staged file after the video's YouTube id, so the media and
/// its thumbnail share one stem whatever the title.
const STAGED_OUTPUT_TEMPLATE: &str = "%(id)s.%(ext)s";

/// Where `probe_captions` writes the video's info JSON in the staging dir.
const INFO_JSON_FILENAME: &str = "info.json";

/// What a download prints once the file is in its final place: a single
/// JSON object (`%(.{..})j`, yt-dlp's dictionary-of-fields output template)
/// read into `PrintedVideo`. yt-dlp leaves a field out of the object when
/// the video has no value for it. `filename` is relative to the staging dir
/// (the working directory).
const DOWNLOAD_PRINT: &str =
    "after_move:%(.{filename,height,duration,timestamp,upload_date,chapters})j";

/// What a chapters probe prints, downloading nothing.
const CHAPTERS_PRINT: &str = "%(.{chapters,timestamp,upload_date})j";

/// What a quality probe prints, downloading nothing: the height the format
/// selector picked.
const QUALITY_PRINT: &str = "%(.{height,timestamp,upload_date})j";

/// What a thumbnail-only fetch prints. `after_video` is the only print scope
/// that still fires with `--skip-download` once the thumbnail is written
/// and converted (`post_process`/`after_move` never do, since no video is
/// downloaded), and `thumbnails.-1.filepath` is the exact converted file
/// on disk. A dictionary key may be a dotted path: yt-dlp keeps the path as
/// the key, and leaves it out when no thumbnail was written.
const THUMBNAIL_PRINT: &str = "after_video:%(.{timestamp,upload_date,thumbnails.-1.filepath})j";

/// Maps a playlist's `quality` tier to the `yt-dlp` args that select its
/// resolution cap while softly preferring mp4/h264/aac (falling back to the
/// best available stream instead of hard-failing when no such stream
/// exists) — see design.md's "yt-dlp selector shape per tier" decision.
///
/// The video slot is `bv` (video-only), never `bv*` (any stream with
/// video): the `-S` sort ranks the audio codec before resolution, so under
/// `bv*` the one muxed stream carrying AAC audio (YouTube's 360p format
/// `18`) outranks every silent HD stream and wins the slot. Muxed streams
/// stay reachable through the `b` fallback.
///
/// `--merge-output-format mp4` only takes effect when yt-dlp actually merges
/// separate video/audio streams; when the `b` fallback in the selector picks
/// a single already-muxed stream instead (e.g. because YouTube didn't offer
/// separate h264/aac DASH tracks for that video), no merge happens and the
/// file would otherwise keep its source container (webm/mkv), which browser
/// `<video>` players reject. `--remux-video mp4` repackages the container
/// into mp4 whenever it isn't already, independent of whether a merge
/// happened, so every download consistently lands as `.mp4`.
pub fn args_for_quality(quality: Quality) -> Vec<String> {
    format_selection_args(quality)
        .into_iter()
        .chain(["--merge-output-format", "mp4", "--remux-video", "mp4"].map(String::from))
        .collect()
}

/// Runs `<ytdlp_path> <args> <video_url>` inside `staging_dir` (created
/// first), outside any show directory, so partial files never reach the
/// library. This is a pure process-invocation layer with no YouTube API or
/// XML knowledge. Asks `yt-dlp` to print, once the file is in place, one
/// JSON object with the saved filename, height, duration, publish
/// timestamp, upload date and chapters (`DOWNLOAD_PRINT`), in quiet mode so
/// it is the only output on stdout.
///
/// Keeps warnings on (no `--no-warnings`), unlike the thumbnail, diagnose
/// and listing invocations, so `yt-dlp`'s SABR-only streaming warning
/// reaches the captured stderr, where `sabr_reason` detects it.
///
/// Returns `Ok(DownloadAttempt::Succeeded(..))` on a successful download,
/// `Ok(DownloadAttempt::Failed { failure })` for a clean `yt-dlp` failure
/// (non-zero exit), carrying whatever `yt-dlp` wrote to its stderr. Returns
/// `Err` only for a systemic problem: no binary at `ytdlp_path`, a failure
/// creating the staging dir, or a successful exit that didn't print a
/// filename. Discarding the staging dir is the caller's job.
pub fn download_video(
    ytdlp_path: &Path,
    video_url: &str,
    quality: Quality,
    staging_dir: &Path,
) -> Result<DownloadAttempt> {
    ensure_output_dir(staging_dir)?;
    let command = YtDlpCommand::new(ytdlp_path, DOWNLOAD_DEADLINE)
        .args(args_for_quality(quality))
        .args([
            "-o",
            STAGED_OUTPUT_TEMPLATE,
            "--concurrent-fragments",
            "4",
            "--embed-thumbnail",
            "--write-thumbnail",
            "--convert-thumbnails",
            "jpg",
            // Chapter markers in the mp4, for Plex, Kodi and Jellyfin.
            "--embed-chapters",
            "--quiet",
            "--print",
            DOWNLOAD_PRINT,
        ])
        .arg(video_url)
        .in_dir(staging_dir);
    info!(command = %command.describe(), directory = ?staging_dir, "running yt-dlp download");
    match command.run(&format!("for {video_url}"))? {
        RunOutcome::Success(output) => {
            downloaded_video(&output, video_url, staging_dir).map(DownloadAttempt::Succeeded)
        }
        RunOutcome::CleanFailure { stderr_raw } => Ok(DownloadAttempt::Failed {
            failure: DownloadFailure::new(
                reason_excluding_warnings(&stderr_raw).unwrap_or_default(),
            ),
            sabr_notice: sabr_reason(&stderr_raw),
        }),
    }
}

/// Reads the video's chapters and publish time (`CHAPTERS_PRINT`),
/// downloading nothing; `vec![]` when the video has none. `Err` on any
/// failure, clean or systemic, including printed chapters that can't be
/// read.
pub fn fetch_chapters(ytdlp_path: &Path, video_url: &str) -> Result<ChaptersProbe> {
    let command = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .args([
            "--skip-download",
            "--quiet",
            "--no-warnings",
            "--print",
            CHAPTERS_PRINT,
        ])
        .arg(video_url);
    match command.run(&format!("to fetch the chapters of {video_url}"))? {
        RunOutcome::Success(output) => printed_video(&output.stdout)
            .and_then(|printed| {
                Some(ChaptersProbe {
                    chapters: printed.chapters()?,
                    published_at: printed.published_at(),
                })
            })
            .ok_or_else(|| anyhow!("yt-dlp printed unreadable chapters for {video_url}")),
        RunOutcome::CleanFailure { stderr_raw } => Err(probe_failure(
            "fetch the chapters of",
            video_url,
            &stderr_raw,
        )),
    }
}

/// Runs `yt-dlp --skip-download --write-thumbnail --convert-thumbnails jpg`
/// for `video_url` inside `staging_dir` (created first), sibling to
/// `download_video`, printing the written thumbnail's path and the publish
/// time (`THUMBNAIL_PRINT`).
///
/// Returns `Ok(ThumbnailFetch::Fetched(..))` when a thumbnail was written,
/// `Ok(ThumbnailFetch::Unavailable { .. })` for a clean `yt-dlp` exit with
/// no thumbnail available (either a non-zero exit, carrying its
/// warning-free stderr as `reason`, or a successful exit that printed no
/// usable filename) — stderr is captured, never inherited, so none of it
/// reaches the daemon's own output — this is expected and routine, not an
/// error. Returns `Err` only for a systemic problem: no binary at
/// `ytdlp_path`, or a failure creating the staging dir. Discarding the
/// staging dir is the caller's job.
pub fn fetch_thumbnail(
    ytdlp_path: &Path,
    video_url: &str,
    staging_dir: &Path,
) -> Result<ThumbnailFetch> {
    ensure_output_dir(staging_dir)?;
    let command = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .args([
            "-o",
            STAGED_OUTPUT_TEMPLATE,
            "--skip-download",
            "--write-thumbnail",
            "--convert-thumbnails",
            "jpg",
            "--quiet",
            "--no-warnings",
            "--print",
            THUMBNAIL_PRINT,
        ])
        .arg(video_url)
        .in_dir(staging_dir);
    Ok(
        match command.run(&format!("thumbnail fetch for {video_url}"))? {
            RunOutcome::Success(output) => fetched_thumbnail(&output.stdout, staging_dir),
            RunOutcome::CleanFailure { stderr_raw } => ThumbnailFetch::Unavailable {
                reason: reason_excluding_warnings(&stderr_raw),
            },
        },
    )
}

/// The height `quality`'s format selector picks for the video now, and its
/// publish time (`QUALITY_PRINT`), downloading nothing. Keeps warnings on
/// (no `--no-warnings`) so the SABR-only streaming signal reaches stderr
/// and marks the probe degraded. `Err` on any failure, clean or systemic.
pub fn probe_quality(ytdlp_path: &Path, video_url: &str, quality: Quality) -> Result<QualityProbe> {
    let command = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .args(format_selection_args(quality))
        .args(["--skip-download", "--quiet", "--print", QUALITY_PRINT])
        .arg(video_url);
    match command.run(&format!("to probe the quality of {video_url}"))? {
        RunOutcome::Success(output) => {
            let printed = printed_video(&output.stdout).unwrap_or_default();
            Ok(QualityProbe {
                height: printed.height,
                published_at: printed.published_at(),
                degraded: sabr_reason(&String::from_utf8_lossy(&output.stderr)).is_some(),
            })
        }
        RunOutcome::CleanFailure { stderr_raw } => Err(probe_failure(
            "probe the quality of",
            video_url,
            &stderr_raw,
        )),
    }
}

/// `-J --skip-download --write-subs` without `--no-warnings`: subtitle
/// warnings only appear when subtitles are requested, and `-J` writes no
/// files. Err on any failure (clean or systemic), so the caller leaves the
/// video Missing.
pub fn probe_captions(
    ytdlp_path: &Path,
    video_url: &str,
    staging_dir: &Path,
) -> Result<CaptionProbe> {
    ensure_output_dir(staging_dir)?;
    let command = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .args(["-J", "--skip-download", "--write-subs"])
        .arg(video_url)
        .in_dir(staging_dir);
    match command.run(&format!("caption probe for {video_url}"))? {
        RunOutcome::Success(output) => caption_probe(&output, video_url, staging_dir),
        RunOutcome::CleanFailure { stderr_raw } => Err(anyhow!(
            "yt-dlp failed to probe captions for {video_url}: {}",
            failure_reason(&stderr_raw)
        )),
    }
}

/// `--load-info-json --skip-download --write-subs|--write-auto-subs
/// --sub-langs <key> --sub-format vtt --convert-subs srt`.
pub fn fetch_subtitles(
    ytdlp_path: &Path,
    probe: &CaptionProbe,
    track: &CaptionTrack,
    staging_dir: &Path,
) -> Result<FetchedSubtitles> {
    let write_flag = match track.source {
        CaptionSource::Manual => "--write-subs",
        CaptionSource::Automatic => "--write-auto-subs",
    };
    let command = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .arg("--load-info-json")
        .arg(&probe.info_json)
        .args([
            "-o",
            STAGED_OUTPUT_TEMPLATE,
            "--skip-download",
            write_flag,
            "--sub-langs",
            &track.key,
            "--sub-format",
            "vtt",
            "--convert-subs",
            "srt",
            "--quiet",
            "--no-warnings",
        ])
        .in_dir(staging_dir);
    if let RunOutcome::CleanFailure { stderr_raw } =
        command.run(&format!("subtitle download for {}", track.key))?
    {
        return Err(anyhow!(
            "yt-dlp failed to download the {} subtitles: {}",
            track.key,
            failure_reason(&stderr_raw)
        ));
    }
    staged_subtitles(staging_dir, &track.key)
}

/// Runs a simulate-only `yt-dlp` probe for `video_url`, adding the
/// alternate player clients to the default ones, to reveal the *precise* reason a download
/// failed — `yt-dlp`'s default clients collapse many distinct permanent
/// blocks into a bare "Video unavailable". The probe never downloads (it only
/// reveals the reason; a blocked video stays blocked), so it is safe and
/// cheap. The default clients are kept because the alternate ones offer no
/// format on their own, which would read as a failure of a playable video.
///
/// Returns `Ok(Some(reason))` with the reason `yt-dlp` printed to stderr
/// (its `ERROR: [<extractor>] <id>:` prefix stripped), `Ok(None)` when no
/// precise reason can be determined (the probe exited cleanly with no error,
/// or printed only a bare "Video unavailable" with no further detail).
/// Returns `Err` only for a systemic problem: no binary at `ytdlp_path`, or a
/// spawn failure — the caller swallows that and treats the reason as
/// undetermined.
pub fn diagnose(ytdlp_path: &Path, video_url: &str) -> Result<Option<String>> {
    let output = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .args([
            "--simulate",
            "--no-warnings",
            "--extractor-args",
            "youtube:player_client=default,android,ios,web_safari",
        ])
        .arg(video_url)
        .output(&format!("diagnostic probe for {video_url}"))?;
    Ok(extract_reason(&output.stderr))
}

/// Lists a channel's `limit` most recent uploads via
/// `yt-dlp --flat-playlist --print-json -I 1:<limit>` against `channel_url`,
/// parsing one JSON object per stdout line. Empty output means "no videos"
/// (`Ok(vec![])`). Returns `Err` when `yt-dlp` exits non-zero (carrying its
/// warning-free stderr as the reason, so a failed listing is never mistaken
/// for an empty channel), when there's no binary at `ytdlp_path`, or for
/// output that doesn't parse as one JSON object per line. stderr is
/// captured, never inherited, so none of it reaches the daemon's own output.
pub fn list_channel_videos(
    ytdlp_path: &Path,
    channel_url: &str,
    limit: u32,
) -> Result<Vec<ChannelVideoEntry>> {
    let command = YtDlpCommand::new(ytdlp_path, PROBE_DEADLINE)
        .args([
            "--flat-playlist",
            "--print-json",
            "-I",
            &format!("1:{limit}"),
            "--quiet",
            "--no-warnings",
        ])
        .arg(channel_url);
    match command.run(&format!("for {channel_url}"))? {
        RunOutcome::Success(output) => channel_video_entries(&output.stdout),
        RunOutcome::CleanFailure { stderr_raw } => Err(anyhow!(
            "yt-dlp failed to list channel videos for {channel_url}: {}",
            failure_reason(&stderr_raw)
        )),
    }
}

/// Run-time limit of a media download.
const DOWNLOAD_DEADLINE: Duration = Duration::from_secs(4 * 60 * 60);
/// Run-time limit of every other invocation (listings, probes, fetches).
const PROBE_DEADLINE: Duration = Duration::from_secs(15 * 60);
/// Passed as `--socket-timeout` to every invocation.
const SOCKET_TIMEOUT_SECONDS: &str = "30";

/// One `yt-dlp` invocation: the binary, its args in order, the working
/// directory it runs in (the caller's when unset) and how long it may run.
/// stdout and stderr are always captured, never inherited, so none of it
/// reaches the daemon's own output.
struct YtDlpCommand<'a> {
    ytdlp_path: &'a Path,
    args: Vec<OsString>,
    working_dir: Option<&'a Path>,
    deadline: Duration,
}

impl<'a> YtDlpCommand<'a> {
    /// Starts the arg list with `--socket-timeout SOCKET_TIMEOUT_SECONDS`,
    /// so no call site can leave it out.
    fn new(ytdlp_path: &'a Path, deadline: Duration) -> Self {
        Self {
            ytdlp_path,
            args: ["--socket-timeout", SOCKET_TIMEOUT_SECONDS]
                .map(OsString::from)
                .to_vec(),
            working_dir: None,
            deadline,
        }
    }

    fn arg(self, arg: impl AsRef<OsStr>) -> Self {
        self.args([arg])
    }

    fn args<I, S>(self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self {
            args: self
                .args
                .into_iter()
                .chain(args.into_iter().map(|arg| arg.as_ref().to_os_string()))
                .collect(),
            ..self
        }
    }

    fn in_dir(self, working_dir: &'a Path) -> Self {
        Self {
            working_dir: Some(working_dir),
            ..self
        }
    }

    /// Runs the command, telling a successful exit from a clean failure
    /// (non-zero exit). `Err` only for a systemic problem: no binary at the
    /// path, or a spawn failure, described as `Failed to run yt-dlp
    /// <purpose>: <error>`, or the deadline passing, described as `yt-dlp
    /// timed out after <deadline> (<purpose>)`.
    fn run(&self, purpose: &str) -> Result<RunOutcome> {
        let output = self.output(purpose)?;
        Ok(if output.status.success() {
            RunOutcome::Success(output)
        } else {
            RunOutcome::CleanFailure {
                stderr_raw: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        })
    }

    /// Runs the command and returns its output whatever its exit status,
    /// retrying on a transient busy error. Spawns `yt-dlp` in its own process
    /// group, drains stdout and stderr on two threads and waits up to the
    /// deadline; past it, kills the whole group. `Err` as `run`.
    fn output(&self, purpose: &str) -> Result<Output> {
        let mut command = Command::new(self.ytdlp_path);
        command
            .args(&self.args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        if let Some(working_dir) = self.working_dir {
            command.current_dir(working_dir);
        }
        let mut child = spawn_retrying_busy(&mut command).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => anyhow!(not_found_message(self.ytdlp_path)),
            _ => anyhow!("Failed to run yt-dlp {purpose}: {e}"),
        })?;
        let stdout = child.stdout.take().map(drain);
        let stderr = child.stderr.take().map(drain);
        let status = wait_with_deadline(child, self.deadline)
            .map_err(|e| anyhow!("Failed to run yt-dlp {purpose}: {e}"))?;
        let stdout = joined(stdout);
        let stderr = joined(stderr);
        let Some(status) = status else {
            return Err(anyhow!(
                "yt-dlp timed out after {} ({purpose})",
                deadline_text(self.deadline)
            ));
        };
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }

    /// The command line, for logging.
    fn describe(&self) -> String {
        std::iter::once(self.ytdlp_path.as_os_str())
            .chain(self.args.iter().map(OsString::as_os_str))
            .map(OsStr::to_string_lossy)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The outcome of running a fully-configured `yt-dlp` invocation:
/// `Success` carries the process's output for the caller to parse,
/// `CleanFailure` a non-zero exit carrying `yt-dlp`'s full (lossy, untrimmed)
/// stderr for the caller to interpret — the download caller both derives its
/// recorded failure reason from it (warnings filtered out) and scans it for
/// the SABR signal.
enum RunOutcome {
    Success(Output),
    CleanFailure { stderr_raw: String },
}

/// The JSON object one of the `*_PRINT` templates prints. yt-dlp leaves out
/// every field the video has no value for, so each is optional; a field
/// whose value has an unexpected shape is read as unknown rather than
/// failing the whole object (see `lenient`).
#[derive(Deserialize, Default)]
struct PrintedVideo {
    #[serde(default, deserialize_with = "lenient")]
    filename: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    height: Option<u32>,
    /// Seconds, possibly fractional for some extractors.
    #[serde(default, deserialize_with = "lenient")]
    duration: Option<f64>,
    /// Unix seconds.
    #[serde(default, deserialize_with = "lenient")]
    timestamp: Option<i64>,
    /// `YYYYMMDD`.
    #[serde(default, deserialize_with = "lenient")]
    upload_date: Option<String>,
    /// Kept raw: chapters that can't be read leave the video's chapters
    /// unchecked, which is not the same as having none.
    #[serde(default)]
    chapters: Option<serde_json::Value>,
    #[serde(
        default,
        rename = "thumbnails.-1.filepath",
        deserialize_with = "lenient"
    )]
    thumbnail_filepath: Option<String>,
}

impl PrintedVideo {
    /// Whole seconds, a fractional duration truncated.
    fn duration_seconds(&self) -> Option<i64> {
        self.duration.map(|seconds| seconds as i64)
    }

    /// The publish timestamp, else midnight UTC of the upload date.
    fn published_at(&self) -> Option<DateTime<Utc>> {
        self.timestamp
            .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
            .or_else(|| self.upload_date.as_deref().and_then(parse_upload_date))
    }

    /// The chapters, times floored to whole seconds: `Some(vec![])` when
    /// yt-dlp printed none, `None` when they can't be read.
    fn chapters(&self) -> Option<Vec<VideoChapter>> {
        let Some(chapters) = &self.chapters else {
            return Some(vec![]);
        };
        Vec::<PrintedChapter>::deserialize(chapters)
            .ok()
            .map(|chapters| {
                chapters
                    .into_iter()
                    .map(|chapter| VideoChapter {
                        start_seconds: chapter.start_time as i64,
                        end_seconds: chapter.end_time as i64,
                        title: chapter.title,
                    })
                    .collect()
            })
    }
}

/// One of `PrintedVideo::chapters`, times in (possibly fractional) seconds.
#[derive(Deserialize)]
struct PrintedChapter {
    start_time: f64,
    end_time: f64,
    title: String,
}

/// The fields of yt-dlp's info JSON a caption probe reads. Track lists are
/// keyed by yt-dlp's `--sub-langs` key, sorted; absent or `null` when the
/// video has none.
#[derive(Deserialize)]
struct CaptionInfo {
    language: Option<String>,
    timestamp: Option<i64>,
    upload_date: Option<String>,
    subtitles: Option<std::collections::BTreeMap<String, serde_json::Value>>,
    automatic_captions: Option<std::collections::BTreeMap<String, serde_json::Value>>,
}

#[derive(Deserialize)]
struct FlatPlaylistEntry {
    id: String,
    title: String,
    live_status: Option<String>,
}

impl FlatPlaylistEntry {
    /// False for an upcoming premiere or stream, one that is live now, or one
    /// that ended but isn't processed yet: none of them can be downloaded.
    fn is_watchable(&self) -> bool {
        !matches!(
            self.live_status.as_deref(),
            Some("is_upcoming" | "is_live" | "post_live")
        )
    }
}

/// A successful download's result, from its printed object and stderr.
/// `Err` when it printed no filename.
fn downloaded_video(
    output: &Output,
    video_url: &str,
    staging_dir: &Path,
) -> Result<DownloadedVideo> {
    let printed = printed_video(&output.stdout).unwrap_or_default();
    let filename = printed
        .filename
        .as_deref()
        .map(str::trim)
        .filter(|filename| !filename.is_empty())
        .ok_or_else(|| {
            anyhow!(
                "yt-dlp exited successfully but did not print an output filename for {video_url}"
            )
        })?;
    let media_path = staging_dir.join(filename);
    Ok(DownloadedVideo {
        thumbnail_path: staged_thumbnail(&media_path),
        media_path,
        duration_seconds: printed.duration_seconds(),
        published_at: printed.published_at(),
        sabr_notice: sabr_reason(&String::from_utf8_lossy(&output.stderr)),
        chapters: printed.chapters(),
        height: printed.height,
    })
}

/// A successful thumbnail fetch's result: the printed thumbnail's file in
/// `staging_dir`, or unavailable when none was printed.
fn fetched_thumbnail(stdout: &[u8], staging_dir: &Path) -> ThumbnailFetch {
    let printed = printed_video(stdout).unwrap_or_default();
    let filename = printed
        .thumbnail_filepath
        .as_deref()
        .map(str::trim)
        .filter(|filepath| !filepath.is_empty())
        .and_then(|filepath| Path::new(filepath).file_name());
    match filename {
        Some(filename) => ThumbnailFetch::Fetched(FetchedThumbnail {
            path: staging_dir.join(filename),
            published_at: printed.published_at(),
        }),
        None => ThumbnailFetch::Unavailable { reason: None },
    }
}

/// A successful caption probe's result: its info JSON, written to
/// `staging_dir` for `fetch_subtitles` and parsed, plus its caption
/// warnings.
fn caption_probe(output: &Output, video_url: &str, staging_dir: &Path) -> Result<CaptionProbe> {
    let info_json = staging_dir.join(INFO_JSON_FILENAME);
    std::fs::write(&info_json, &output.stdout)
        .map_err(|e| anyhow!("Failed to write the info JSON to {info_json:?}: {e}"))?;
    let info: CaptionInfo = serde_json::from_slice(&output.stdout)
        .map_err(|e| anyhow!("failed to parse yt-dlp info JSON for {video_url}: {e}"))?;
    Ok(CaptionProbe {
        published_at: info
            .timestamp
            .and_then(|seconds| DateTime::from_timestamp(seconds, 0))
            .or_else(|| info.upload_date.as_deref().and_then(parse_upload_date)),
        tracks: CaptionTracks {
            original_language: info.language,
            manual: info.subtitles.unwrap_or_default().into_keys().collect(),
            automatic: info
                .automatic_captions
                .unwrap_or_default()
                .into_keys()
                .collect(),
        },
        info_json,
        warnings: caption_warning_lines(&String::from_utf8_lossy(&output.stderr)),
    })
}

/// The staged `.srt` of the track requested by its `--sub-langs` key and
/// its contents. `Err` when yt-dlp wrote none.
fn staged_subtitles(staging_dir: &Path, key: &str) -> Result<FetchedSubtitles> {
    let path = staged_srt(staging_dir, key)?
        .ok_or_else(|| anyhow!("yt-dlp wrote no SubRip file for the {key} subtitles"))?;
    let srt = std::fs::read_to_string(&path)
        .map_err(|e| anyhow!("Failed to read the staged subtitles {path:?}: {e}"))?;
    Ok(FetchedSubtitles { path, srt })
}

/// The channel's watchable videos, from one JSON object per stdout line.
fn channel_video_entries(stdout: &[u8]) -> Result<Vec<ChannelVideoEntry>> {
    let stdout = String::from_utf8_lossy(stdout);
    let entries = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str::<FlatPlaylistEntry>(line)
                .map_err(|e| anyhow!("failed to parse yt-dlp channel video listing line: {e}"))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(entries
        .into_iter()
        .filter(FlatPlaylistEntry::is_watchable)
        .map(|entry| ChannelVideoEntry {
            youtube_id: entry.id,
            title: entry.title,
        })
        .collect())
}

/// The object a `*_PRINT` template printed: the last non-empty stdout line,
/// `None` when there is none or it isn't a JSON object.
fn printed_video(stdout: &[u8]) -> Option<PrintedVideo> {
    String::from_utf8_lossy(stdout)
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .and_then(|line| serde_json::from_str(line).ok())
}

/// Reads a field as `T`, or as unknown (`None`) when its value doesn't fit.
fn lenient<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    Ok(serde_json::from_value(serde_json::Value::deserialize(deserializer)?).ok())
}

/// The error for a probe's clean failure: `yt-dlp failed to <action>
/// <video_url>: <warning-free stderr>`.
fn probe_failure(action: &str, video_url: &str, stderr: &str) -> anyhow::Error {
    anyhow!(
        "yt-dlp failed to {action} {video_url}: {}",
        reason_excluding_warnings(stderr).unwrap_or_else(|| "no reason given".to_string())
    )
}

/// Spawns `cmd`, retrying briefly on a transient "text file busy" error. The
/// `yt-dlp` binary can be mid-replacement by a concurrent `update-ytdlp` run
/// (which swaps it in via an atomic rename, but the exec of the old inode
/// can still transiently race the kernel's write-lock teardown), and the
/// same race shows up in tests that write a fake binary and exec it right
/// away.
fn spawn_retrying_busy(cmd: &mut Command) -> io::Result<Child> {
    const MAX_ATTEMPTS: u32 = 5;
    const RETRY_DELAY: Duration = Duration::from_millis(20);

    let mut attempt = 0;
    loop {
        attempt += 1;
        match cmd.spawn() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && attempt < MAX_ATTEMPTS => {
                thread::sleep(RETRY_DELAY);
            }
            result => return result,
        }
    }
}

/// The child's exit status, or `None` if it outlived `deadline`. Either way
/// its whole process group is killed before returning, so no process it
/// started outlives the call or holds its pipes open, and the child itself
/// is reaped.
fn wait_with_deadline(mut child: Child, deadline: Duration) -> io::Result<Option<ExitStatus>> {
    let group = child.id() as libc::pid_t;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait()));
    let exited = match receiver.recv_timeout(deadline) {
        Ok(status) => Some(status),
        Err(RecvTimeoutError::Timeout) => None,
        Err(RecvTimeoutError::Disconnected) => {
            return Err(io::Error::other("yt-dlp waiter thread died"));
        }
    };
    // SAFETY: `killpg` only sends a signal. `group` is the child's own
    // process group (`process_group(0)`): the group outlives the child while
    // any member it left is alive, so its id can't be reused until then. An
    // empty group's id is only reused after the pid space wraps, which the
    // microseconds since the reap rule out.
    unsafe { libc::killpg(group, libc::SIGKILL) };
    match exited {
        Some(status) => status.map(Some),
        None => receiver.recv().map_err(io::Error::other)?.map(|_| None),
    }
}

/// Reads a pipe to its end on its own thread.
fn drain(mut pipe: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        // A read error ends the drain with what was read so far.
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    })
}

/// What a drain thread read; empty when there was no pipe.
fn joined(handle: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

/// `4 hours`, `15 minutes`, `1 second`: whole units, for the timeout error.
fn deadline_text(deadline: Duration) -> String {
    let seconds = deadline.as_secs();
    let (count, unit) = [(3600, "hour"), (60, "minute")]
        .into_iter()
        .find(|(size, _)| seconds >= *size && seconds.is_multiple_of(*size))
        .map_or((seconds, "second"), |(size, unit)| (seconds / size, unit));
    format!("{count} {unit}{}", if count == 1 { "" } else { "s" })
}

/// Extracts the human-readable failure reason from a diagnostic probe's
/// stderr. `yt-dlp` writes `ERROR: [<extractor>] <id>: <reason>`; this returns
/// `<reason>`, or `None` when there is no error line or the only reason is a
/// bare "Video unavailable" with no further detail (too generic to act on).
fn extract_reason(stderr: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(stderr);
    let reason = text
        .lines()
        .filter_map(error_line_reason)
        .map(str::trim)
        .find(|reason| !reason.is_empty())?;
    (!is_bare_video_unavailable(reason)).then(|| reason.to_string())
}

/// The reason text of a single `ERROR:` stderr line, with the
/// `ERROR: [<extractor>] <id>: ` prefix stripped; `None` for a non-error line.
fn error_line_reason(line: &str) -> Option<&str> {
    let after_error = line.trim().strip_prefix("ERROR:")?.trim_start();
    Some(strip_extractor_prefix(after_error))
}

/// Strips a leading `[<extractor>] <id>: ` prefix, leaving the reason; any
/// text not in that shape is returned unchanged.
fn strip_extractor_prefix(text: &str) -> &str {
    text.strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
        .and_then(|(_, after)| after.split_once(": "))
        .map_or(text, |(_, reason)| reason)
}

fn is_bare_video_unavailable(reason: &str) -> bool {
    reason
        .trim_end_matches('.')
        .trim()
        .eq_ignore_ascii_case("video unavailable")
}

/// The recorded failure reason for a clean `yt-dlp` failure: `stderr` with
/// every `WARNING:` block removed — the `WARNING:` line itself and any
/// indented continuation lines `yt-dlp` wraps it onto — so warnings it now
/// prints (the download invocation no longer passes `--no-warnings`) never
/// pollute the reason or the permanent-unavailability classification that
/// reads it. A warning carrying a Python traceback (e.g. `Writing cache to
/// '...' failed: Traceback ...`) is dropped whole, its unindented exception
/// line included, so a harmless cache write failure is never reported as the
/// reason. Non-warning text, including an unprefixed error line, is kept.
/// Trimmed, and `None` when nothing meaningful remains.
fn reason_excluding_warnings(stderr: &str) -> Option<String> {
    let mut block = WarningBlock::None;
    let text = stderr
        .lines()
        .filter(|line| {
            let (next, keep) = block.next(line);
            block = next;
            keep
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
    (!text.is_empty()).then_some(text)
}

const TRACEBACK_HEADER: &str = "Traceback (most recent call last):";

/// Where a stderr line sits relative to a `WARNING:` block, for
/// `reason_excluding_warnings`.
#[derive(Clone, Copy)]
enum WarningBlock {
    /// Not in a warning: the line is kept.
    None,
    /// In a plain warning: indented lines are its wrapped continuation.
    Plain,
    /// In a warning's traceback: indented frames up to the unindented
    /// exception line that ends it.
    Traceback,
    /// Right after a traceback's exception line: blank lines and Python's
    /// chained-exception separators still belong to the warning.
    AfterTraceback,
}

impl WarningBlock {
    /// The state after `line`, and whether `line` is kept.
    fn next(self, line: &str) -> (Self, bool) {
        let trimmed = line.trim();
        if trimmed.starts_with("WARNING:") {
            let block = if trimmed.ends_with(TRACEBACK_HEADER) {
                Self::Traceback
            } else {
                Self::Plain
            };
            return (block, false);
        }
        let indented = line.starts_with([' ', '\t']);
        match self {
            Self::Plain if indented => (Self::Plain, false),
            Self::Traceback if indented || trimmed.is_empty() || trimmed == TRACEBACK_HEADER => {
                (Self::Traceback, false)
            }
            Self::Traceback => (Self::AfterTraceback, false),
            Self::AfterTraceback if trimmed.is_empty() => (Self::AfterTraceback, false),
            Self::AfterTraceback
                if trimmed == TRACEBACK_HEADER || is_chained_exception_separator(trimmed) =>
            {
                (Self::Traceback, false)
            }
            _ => (Self::None, true),
        }
    }
}

/// The line Python prints between the tracebacks of chained exceptions.
fn is_chained_exception_separator(line: &str) -> bool {
    line.starts_with("During handling of the above exception")
        || line.starts_with("The above exception was the direct cause")
}

fn not_found_message(ytdlp_path: &Path) -> String {
    format!(
        "`yt-dlp` was not found at {}. Install yt-dlp there or run update-ytdlp before running yarrtube.",
        ytdlp_path.display()
    )
}

fn failure_reason(stderr: &str) -> String {
    reason_excluding_warnings(stderr).unwrap_or_else(|| "no error reported".to_string())
}

/// Detects YouTube's SABR-only streaming experiment in a `yt-dlp` run's
/// stderr. `yt-dlp` announces it on a `WARNING:` line mentioning SABR (the
/// better formats skipped as "missing a URL"); keying on the case-insensitive
/// token `sabr` is specific enough not to false-positive and robust to minor
/// wording changes. Returns the trimmed matching line(s) joined, or `None`
/// when no such line is present.
fn sabr_reason(stderr: &str) -> Option<String> {
    let text = stderr
        .lines()
        .filter(|line| line.to_lowercase().contains("sabr"))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n");
    (!text.is_empty()).then_some(text)
}

/// `WARNING:` lines of a caption probe's stderr, without their
/// indentation and minus the harmless ones.
fn caption_warning_lines(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("WARNING:"))
        .filter(|line| !is_harmless_probe_warning(line))
        .map(str::to_string)
        .collect()
}

/// A cache write failure (`Writing cache to '...' failed`) or a
/// `formats have been skipped` notice (SABR): never about captions.
fn is_harmless_probe_warning(line: &str) -> bool {
    (line.starts_with("WARNING: Writing cache to ") && line.contains(" failed"))
        || line.contains("formats have been skipped")
}

fn ensure_output_dir(output_path: &Path) -> Result<()> {
    std::fs::create_dir_all(output_path)
        .map_err(|e| anyhow!("Failed to create output directory {output_path:?}: {e}"))
}

/// The `<media stem>.jpg` `--write-thumbnail --convert-thumbnails jpg` left
/// next to the staged media, when it is there.
fn staged_thumbnail(media_path: &Path) -> Option<PathBuf> {
    Some(media_path.with_extension("jpg")).filter(|thumbnail| thumbnail.is_file())
}

/// The `<id>.<key>.srt` `--convert-subs srt` left in `staging_dir` for the
/// track requested by its `--sub-langs` key, when it is there: yt-dlp names
/// a subtitle file after the output template's stem plus the key, and any
/// other track's file left in the staging dir is ignored.
fn staged_srt(staging_dir: &Path, key: &str) -> Result<Option<PathBuf>> {
    let suffix = format!(".{key}.srt");
    let entries = std::fs::read_dir(staging_dir)
        .map_err(|e| anyhow!("Failed to list the staging dir {staging_dir:?}: {e}"))?;
    Ok(entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(&suffix))
        }))
}

/// The `-f`/`-S` format selection a quality tier downloads with: its
/// resolution cap, preferring mp4/h264/aac.
fn format_selection_args(quality: Quality) -> Vec<String> {
    let format = match quality {
        Quality::High => "bv+ba/b",
        Quality::Mid => "bv[height<=720]+ba/b[height<=720]",
        Quality::Low => "bv[height<=480]+ba/b[height<=480]",
    };
    vec![
        "-f".to_string(),
        format.to_string(),
        "-S".to_string(),
        "codec:h264:aac,ext:mp4:m4a".to_string(),
    ]
}

/// Parses `yt-dlp`'s upload date (`YYYYMMDD`) into midnight UTC of that
/// day, the publish time when no timestamp is known.
fn parse_upload_date(line: &str) -> Option<DateTime<Utc>> {
    chrono::NaiveDate::parse_from_str(line.trim(), "%Y%m%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|midnight| midnight.and_utc())
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Tests run in parallel threads within one process, so the PID is the
    /// same for all of them; `SystemTime::now()`'s resolution isn't
    /// guaranteed to be finer than the gap between two threads calling this
    /// concurrently, and a collision here previously caused two tests'
    /// fake `yt-dlp` binaries and fixture files to land in the same
    /// directory and stomp on each other. A process-wide counter guarantees
    /// every call gets a distinct suffix regardless of clock resolution.
    static UNIQUE_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn unique_temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "yarrtube-{name}-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            UNIQUE_DIR_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A fake `yt-dlp` binary (a shell script exiting with `exit_code`) at
    /// its own path, passed explicitly to `download_video` in tests rather
    /// than relying on `PATH`. The script also records the arguments it was
    /// invoked with, retrievable via `captured_args`.
    #[cfg(unix)]
    pub(crate) struct FakeYtDlp {
        _bin_dir: PathBuf,
        pub(crate) path: PathBuf,
        captured_args_path: PathBuf,
    }

    /// Where `FakeYtDlp::sleeping` and `leaving_a_child` write their pids.
    #[cfg(unix)]
    const SLEEPING_PIDS_FILE: &str = "pids";

    /// The filename `with_exit_code` prints on stdout when it succeeds,
    /// standing in for the `filename` of the object a download prints.
    pub(crate) const DEFAULT_PRINTED_FILENAME: &str = "fake-output.mp4";

    #[cfg(unix)]
    impl FakeYtDlp {
        pub(crate) fn with_exit_code(exit_code: i32) -> Self {
            Self::with_exit_code_and_printed_filename(exit_code, DEFAULT_PRINTED_FILENAME)
        }

        pub(crate) fn with_exit_code_and_printed_filename(
            exit_code: i32,
            printed_filename: &str,
        ) -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin_dir = unique_temp_dir("fake-ytdlp-bin");
            let script_path = bin_dir.join("yt-dlp");
            let captured_args_path = bin_dir.join("captured-args");
            let print_stmt = if exit_code == 0 {
                format!("printf '%s\\n' '{}'\n", printed_download(printed_filename))
            } else {
                String::new()
            };
            fs::write(
                &script_path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\n{print_stmt}exit {exit_code}\n",
                    captured_args_path.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();

            Self {
                _bin_dir: bin_dir,
                path: script_path,
                captured_args_path,
            }
        }

        /// A fake `yt-dlp` that exits 0, prints `printed_filename`, and
        /// creates each of `extra_files` (relative to the directory it's
        /// invoked in) — stands in for `yt-dlp` actually writing a video
        /// file and its converted thumbnail sibling to `output_path`.
        pub(crate) fn with_downloaded_files(printed_filename: &str, extra_files: &[&str]) -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin_dir = unique_temp_dir("fake-ytdlp-bin");
            let script_path = bin_dir.join("yt-dlp");
            let captured_args_path = bin_dir.join("captured-args");
            let touch_stmts: String = extra_files
                .iter()
                .map(|f| format!("touch \"{f}\"\n"))
                .collect();
            fs::write(
                &script_path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\n{touch_stmts}printf '%s\\n' '{}'\nexit 0\n",
                    captured_args_path.display(),
                    printed_download(printed_filename)
                ),
            )
            .unwrap();
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();

            Self {
                _bin_dir: bin_dir,
                path: script_path,
                captured_args_path,
            }
        }

        /// A fake `yt-dlp` that exits 0 and prints `stdout` verbatim,
        /// written to a file and `cat`-ed rather than embedded in the
        /// script, so it's immune to shell quoting of its content (e.g. a
        /// `|` character or embedded newlines).
        pub(crate) fn with_stdout(stdout: &str) -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin_dir = unique_temp_dir("fake-ytdlp-bin");
            let script_path = bin_dir.join("yt-dlp");
            let captured_args_path = bin_dir.join("captured-args");
            let stdout_path = bin_dir.join("stdout-content");
            fs::write(&stdout_path, stdout).unwrap();
            fs::write(
                &script_path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\ncat \"{}\"\nexit 0\n",
                    captured_args_path.display(),
                    stdout_path.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();

            Self {
                _bin_dir: bin_dir,
                path: script_path,
                captured_args_path,
            }
        }

        /// A fake `yt-dlp` that exits 0 after writing `contents` to
        /// `file_name` in the directory it's invoked in, copied from a file
        /// so it's immune to shell quoting — stands in for `yt-dlp` writing
        /// a converted subtitle file.
        pub(crate) fn writing_file(file_name: &str, contents: &str) -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin_dir = unique_temp_dir("fake-ytdlp-bin");
            let script_path = bin_dir.join("yt-dlp");
            let captured_args_path = bin_dir.join("captured-args");
            let contents_path = bin_dir.join("file-content");
            fs::write(&contents_path, contents).unwrap();
            fs::write(
                &script_path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\ncp \"{}\" \"{file_name}\"\nexit 0\n",
                    captured_args_path.display(),
                    contents_path.display()
                ),
            )
            .unwrap();
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();

            Self {
                _bin_dir: bin_dir,
                path: script_path,
                captured_args_path,
            }
        }

        /// A fake `yt-dlp` that sleeps for 60 s, standing in for a hung one,
        /// after starting a background `sleep 60` (standing in for its
        /// `ffmpeg` child). Neither sleep holds the pipes, so a kill that
        /// misses them returns at once and leaves them running. Its own pid
        /// and the child's are retrievable via `pids` once it has started.
        pub(crate) fn sleeping() -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin_dir = unique_temp_dir("fake-ytdlp-bin");
            let script_path = bin_dir.join("yt-dlp");
            let captured_args_path = bin_dir.join("captured-args");
            fs::write(
                &script_path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nsleep 60 >/dev/null 2>&1 &\necho $$ $! > \"{}\"\nsleep 60 >/dev/null 2>&1\n",
                    captured_args_path.display(),
                    bin_dir.join(SLEEPING_PIDS_FILE).display()
                ),
            )
            .unwrap();
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();

            Self {
                _bin_dir: bin_dir,
                path: script_path,
                captured_args_path,
            }
        }

        /// A fake `yt-dlp` that exits 0 at once, leaving behind a background
        /// `sleep 60` that still holds its stdout and stderr (standing in for
        /// a child that outlives a crashed `yt-dlp`). The child's pid is
        /// retrievable via `pids`.
        pub(crate) fn leaving_a_child() -> Self {
            use std::os::unix::fs::PermissionsExt;

            let bin_dir = unique_temp_dir("fake-ytdlp-bin");
            let script_path = bin_dir.join("yt-dlp");
            let captured_args_path = bin_dir.join("captured-args");
            fs::write(
                &script_path,
                format!(
                    "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{}\"\nsleep 60 &\necho $! > \"{}\"\nexit 0\n",
                    captured_args_path.display(),
                    bin_dir.join(SLEEPING_PIDS_FILE).display()
                ),
            )
            .unwrap();
            fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).unwrap();

            Self {
                _bin_dir: bin_dir,
                path: script_path,
                captured_args_path,
            }
        }

        /// The pids `sleeping` or `leaving_a_child` wrote: `sleeping`'s own,
        /// then its background child's; `leaving_a_child`'s child's.
        pub(crate) fn pids(&self) -> Vec<i32> {
            fs::read_to_string(self.path.with_file_name(SLEEPING_PIDS_FILE))
                .unwrap_or_default()
                .split_whitespace()
                .map(|pid| pid.parse().unwrap())
                .collect()
        }

        /// The arguments the fake `yt-dlp` was last invoked with, one per line.
        pub(crate) fn captured_args(&self) -> Vec<String> {
            fs::read_to_string(&self.captured_args_path)
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect()
        }
    }

    /// The object a download prints, carrying only `filename`.
    fn printed_download(filename: &str) -> String {
        serde_json::json!({ "filename": filename }).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::video_transcript::CaptionLanguage;

    /// Trimmed `yt-dlp -J` output of real videos, captured to pin down how
    /// it reports caption tracks and languages.
    const UPLOADED_CAPTIONS_INFO_JSON: &str =
        include_str!("ytdlp_fixtures/uploaded_captions.info.json");
    const AUTO_ONLY_SPANISH_INFO_JSON: &str =
        include_str!("ytdlp_fixtures/auto_only_spanish.info.json");

    fn a_probe_in(staging_dir: &Path) -> CaptionProbe {
        CaptionProbe {
            tracks: CaptionTracks::default(),
            published_at: None,
            info_json: staging_dir.join("info.json"),
            warnings: vec![],
        }
    }

    fn caption_track(key: &str, language: &str, source: CaptionSource) -> CaptionTrack {
        CaptionTrack {
            key: key.to_string(),
            language: CaptionLanguage::new(language).unwrap(),
            source,
        }
    }

    /// The stdout line one of the `*_PRINT` templates prints for `object`.
    fn printed(object: serde_json::Value) -> String {
        format!("{object}\n")
    }

    fn unwrap_succeeded(attempt: DownloadAttempt) -> DownloadedVideo {
        match attempt {
            DownloadAttempt::Succeeded(video) => video,
            DownloadAttempt::Failed { failure, .. } => {
                panic!("expected a successful download attempt, got Failed {{ {failure:?} }}")
            }
        }
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_the_printed_filename_on_success() {
        use test_support::{DEFAULT_PRINTED_FILENAME, FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-output");
        let fake = FakeYtDlp::with_exit_code(0);

        let result = download_video(
            &fake.path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert_eq!(
            result,
            DownloadAttempt::Succeeded(DownloadedVideo {
                height: None,
                media_path: output_dir.join(DEFAULT_PRINTED_FILENAME),
                thumbnail_path: None,
                duration_seconds: None,
                published_at: None,
                sabr_notice: None,
                chapters: Some(vec![]),
            })
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_download_into_the_staging_dir_with_the_youtube_id_as_name() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let staging_dir = unique_temp_dir("ytdlp-staging").join("yt1");
        let fake = FakeYtDlp::with_downloaded_files("yt1.mp4", &["yt1.mp4"]);

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(result.media_path, staging_dir.join("yt1.mp4"));
        assert!(staging_dir.join("yt1.mp4").is_file());
        assert!(
            fake.captured_args()
                .windows(2)
                .any(|pair| pair == ["-o", "%(id)s.%(ext)s"])
        );
        std::fs::remove_dir_all(staging_dir.parent().unwrap()).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_the_stderr_text_on_a_clean_failed_exit() {
        use std::os::unix::fs::PermissionsExt;
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-output-stderr");
        let bin_dir = unique_temp_dir("fake-ytdlp-bin-stderr");
        let script_path = bin_dir.join("yt-dlp");
        std::fs::write(
            &script_path,
            "#!/bin/sh\nprintf '%s\\n' 'HTTP Error 403: Forbidden' >&2\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let result = download_video(
            &script_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert_eq!(
            result,
            DownloadAttempt::Failed {
                failure: DownloadFailure::new("HTTP Error 403: Forbidden"),
                sabr_notice: None,
            }
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
        std::fs::remove_dir_all(&bin_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_no_stderr_text_when_yt_dlp_writes_nothing_to_stderr() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-output");
        let fake = FakeYtDlp::with_exit_code(1);

        let result = download_video(
            &fake.path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert_eq!(
            result,
            DownloadAttempt::Failed {
                failure: DownloadFailure::new(""),
                sabr_notice: None,
            }
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_thumbnail_embedding_and_conversion_flags_to_yt_dlp() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-output-thumbnail-flags");
        let fake = FakeYtDlp::with_exit_code(0);

        download_video(
            &fake.path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        let args = fake.captured_args();
        assert!(args.contains(&"--embed-thumbnail".to_string()));
        assert!(args.contains(&"--write-thumbnail".to_string()));
        assert!(args.contains(&"--convert-thumbnails".to_string()));
        assert!(args.contains(&"jpg".to_string()));
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_error_when_a_successful_exit_prints_no_filename() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-output-no-print");
        let fake = FakeYtDlp::with_exit_code_and_printed_filename(0, "");

        let result = download_video(
            &fake.path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        );

        assert!(result.is_err());
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_the_duration_in_whole_seconds() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(
            serde_json::json!({ "duration": 223, "filename": "My Video.mp4" }),
        ));
        let output_dir = test_support::unique_temp_dir("ytdlp-output-duration");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &output_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result,
            DownloadedVideo {
                height: None,
                media_path: output_dir.join("My Video.mp4"),
                thumbnail_path: None,
                duration_seconds: Some(223),
                published_at: None,
                sabr_notice: None,
                chapters: Some(vec![]),
            }
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_the_downloaded_height() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "filename": "yt1.mp4",
            "height": 1080,
            "duration": 223,
            "chapters": [],
        })));
        let staging_dir = test_support::unique_temp_dir("ytdlp-output-height");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result,
            DownloadedVideo {
                height: Some(1080),
                media_path: staging_dir.join("yt1.mp4"),
                thumbnail_path: None,
                duration_seconds: Some(223),
                published_at: None,
                sabr_notice: None,
                chapters: Some(vec![]),
            }
        );
        assert!(fake.captured_args().windows(2).any(|pair| pair
            == [
                "--print",
                "after_move:%(.{filename,height,duration,timestamp,upload_date,chapters})j"
            ]));
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_the_publish_timestamp_printed_by_ytdlp() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "filename": "yt1.mp4",
            "duration": 223,
            "timestamp": 1773568800,
            "upload_date": "20260315",
        })));
        let staging_dir = test_support::unique_temp_dir("ytdlp-output-timestamp");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result,
            DownloadedVideo {
                height: None,
                media_path: staging_dir.join("yt1.mp4"),
                thumbnail_path: None,
                duration_seconds: Some(223),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
                sabr_notice: None,
                chapters: Some(vec![]),
            }
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_parse_the_printed_chapters_of_a_download() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "filename": "yt1.mp4",
            "duration": 223,
            "timestamp": 1773568800,
            "upload_date": "20260315",
            "chapters": [
                { "start_time": 0, "title": "Game 1", "end_time": 1037 },
                { "start_time": 1037, "title": "Game 2", "end_time": 2201 },
            ],
        })));
        let staging_dir = test_support::unique_temp_dir("ytdlp-output-chapters");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result,
            DownloadedVideo {
                height: None,
                media_path: staging_dir.join("yt1.mp4"),
                thumbnail_path: None,
                duration_seconds: Some(223),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
                sabr_notice: None,
                chapters: Some(vec![
                    VideoChapter {
                        start_seconds: 0,
                        end_seconds: 1037,
                        title: "Game 1".to_string(),
                    },
                    VideoChapter {
                        start_seconds: 1037,
                        end_seconds: 2201,
                        title: "Game 2".to_string(),
                    },
                ]),
            }
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_no_chapters_when_yt_dlp_prints_none() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "filename": "yt1.mp4",
            "duration": 223,
            "timestamp": 1773568800,
            "upload_date": "20260315",
            "chapters": null,
        })));
        let staging_dir = test_support::unique_temp_dir("ytdlp-output-no-chapters");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result,
            DownloadedVideo {
                height: None,
                media_path: staging_dir.join("yt1.mp4"),
                thumbnail_path: None,
                duration_seconds: Some(223),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
                sabr_notice: None,
                chapters: Some(vec![]),
            }
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_unreadable_chapters_as_unchecked() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "filename": "yt1.mp4",
            "duration": 223,
            "timestamp": 1773568800,
            "upload_date": "20260315",
            "chapters": "not chapters",
        })));
        let staging_dir = test_support::unique_temp_dir("ytdlp-output-bad-chapters");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result,
            DownloadedVideo {
                height: None,
                media_path: staging_dir.join("yt1.mp4"),
                thumbnail_path: None,
                duration_seconds: Some(223),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
                sabr_notice: None,
                chapters: None,
            }
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_the_embed_chapters_flag_to_yt_dlp() {
        let output_dir = test_support::unique_temp_dir("ytdlp-output-embed-chapters");
        let fake = test_support::FakeYtDlp::with_exit_code(0);

        download_video(
            &fake.path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert!(
            fake.captured_args()
                .contains(&"--embed-chapters".to_string())
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_the_chapters_publish_time() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "chapters": [{ "start_time": 0.0, "title": "Intro", "end_time": 61.5 }],
            "timestamp": 1773568800,
            "upload_date": "20260315",
        })));

        let result = fetch_chapters(&fake.path, "https://example.com/video");

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Ok(ChaptersProbe {
                chapters: vec![VideoChapter {
                    start_seconds: 0,
                    end_seconds: 61,
                    title: "Intro".to_string(),
                }],
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
            })
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_probe_the_height_for_a_quality() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "height": 720,
            "timestamp": 1773568800,
            "upload_date": "20260315",
        })));

        let result = probe_quality(&fake.path, "https://example.com/video", Quality::Mid);

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Ok(QualityProbe {
                degraded: false,
                height: Some(720),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
            })
        );
        assert_eq!(
            fake.captured_args(),
            vec![
                "--socket-timeout",
                "30",
                "-f",
                "bv[height<=720]+ba/b[height<=720]",
                "-S",
                "codec:h264:aac,ext:mp4:m4a",
                "--skip-download",
                "--quiet",
                "--print",
                "%(.{height,timestamp,upload_date})j",
                "https://example.com/video",
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_a_degraded_quality_probe() {
        let ytdlp = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-quality-sabr",
            &printed(serde_json::json!({
                "height": 360,
                "timestamp": 1773568800,
                "upload_date": "20260315",
            })),
            &format!("{SABR_WARNING}\n"),
        );

        let result = probe_quality(&ytdlp, "https://example.com/video", Quality::High);

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Ok(QualityProbe {
                height: Some(360),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
                degraded: true,
            })
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_fail_a_quality_probe_on_a_clean_failure() {
        let fake = test_support::FakeYtDlp::with_exit_code(1);

        let result = probe_quality(&fake.path, "https://example.com/video", Quality::High);

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err(
                "yt-dlp failed to probe the quality of https://example.com/video: no reason given"
                    .to_string()
            )
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_fetch_the_chapters_without_downloading() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "chapters": [
                { "start_time": 0.0, "title": "Intro", "end_time": 61.5 },
                { "start_time": 61.5, "title": "Main", "end_time": 600.9 },
            ],
        })));

        let chapters = fetch_chapters(&fake.path, "https://example.com/video")
            .unwrap()
            .chapters;

        assert_eq!(
            chapters,
            vec![
                VideoChapter {
                    start_seconds: 0,
                    end_seconds: 61,
                    title: "Intro".to_string(),
                },
                VideoChapter {
                    start_seconds: 61,
                    end_seconds: 600,
                    title: "Main".to_string(),
                },
            ]
        );
        assert_eq!(
            fake.captured_args(),
            vec![
                "--socket-timeout",
                "30",
                "--skip-download",
                "--quiet",
                "--no-warnings",
                "--print",
                "%(.{chapters,timestamp,upload_date})j",
                "https://example.com/video",
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_fall_back_to_the_upload_date_when_no_timestamp_is_printed() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "filename": "yt1.mp4",
            "duration": 223,
            "upload_date": "20260315",
        })));
        let staging_dir = test_support::unique_temp_dir("ytdlp-output-upload-date");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(
            result.published_at,
            Some(
                DateTime::parse_from_rfc3339("2026-03-15T00:00:00Z")
                    .unwrap()
                    .to_utc()
            )
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_the_written_thumbnail_path() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-thumbnail-staging");
        let fake = test_support::FakeYtDlp::with_stdout(&printed(serde_json::json!({
            "timestamp": 1773568800,
            "upload_date": "20260315",
            "thumbnails.-1.filepath": staging_dir.join("yt1.jpg"),
        })));

        let result = fetch_thumbnail(&fake.path, "https://example.com/video", &staging_dir);

        assert_eq!(
            result.unwrap(),
            ThumbnailFetch::Fetched(FetchedThumbnail {
                path: staging_dir.join("yt1.jpg"),
                published_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-15T10:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
            })
        );
        assert!(
            fake.captured_args()
                .windows(2)
                .any(|pair| pair == ["-o", "%(id)s.%(ext)s"])
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_parse_caption_tracks_and_language_from_the_info_json() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let fake = test_support::FakeYtDlp::with_stdout(AUTO_ONLY_SPANISH_INFO_JSON);

        let result = probe_captions(&fake.path, "https://example.com/video", &staging_dir);

        assert_eq!(
            result.unwrap(),
            CaptionProbe {
                tracks: CaptionTracks {
                    original_language: Some("es-US".to_string()),
                    manual: vec![],
                    automatic: ["de", "en", "en-orig", "es", "es-orig", "fr", "ja"]
                        .map(str::to_string)
                        .to_vec(),
                },
                published_at: Some(DateTime::from_timestamp(1792267205, 0).unwrap()),
                info_json: staging_dir.join("info.json"),
                warnings: vec![],
            }
        );
        assert_eq!(
            std::fs::read_to_string(staging_dir.join("info.json")).unwrap(),
            AUTO_ONLY_SPANISH_INFO_JSON
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_parse_the_publish_timestamp_from_the_info_json() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let with_timestamp = test_support::FakeYtDlp::with_stdout(UPLOADED_CAPTIONS_INFO_JSON);
        let with_upload_date_only = test_support::FakeYtDlp::with_stdout(
            &UPLOADED_CAPTIONS_INFO_JSON
                .replace("\"timestamp\": 1256453853", "\"timestamp\": null"),
        );

        let published_at = [&with_timestamp, &with_upload_date_only].map(|fake| {
            probe_captions(&fake.path, "https://example.com/video", &staging_dir)
                .unwrap()
                .published_at
        });

        assert_eq!(
            published_at,
            [
                Some(DateTime::from_timestamp(1256453853, 0).unwrap()),
                Some(
                    DateTime::parse_from_rfc3339("2009-10-25T00:00:00Z")
                        .unwrap()
                        .to_utc()
                ),
            ]
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_request_subtitles_and_keep_warnings_when_probing() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let fake = test_support::FakeYtDlp::with_stdout(UPLOADED_CAPTIONS_INFO_JSON);

        probe_captions(&fake.path, "https://example.com/video", &staging_dir).unwrap();

        assert_eq!(
            fake.captured_args(),
            [
                "--socket-timeout",
                "30",
                "-J",
                "--skip-download",
                "--write-subs",
                "https://example.com/video"
            ]
            .map(str::to_string)
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_collect_the_warnings_of_a_probe() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let ytdlp = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-captions-warning",
            UPLOADED_CAPTIONS_INFO_JSON,
            "[youtube] yt1: Downloading webpage\nWARNING: [youtube] yt1: Some subtitles may be missing\n",
        );

        let result = probe_captions(&ytdlp, "https://example.com/video", &staging_dir);

        assert_eq!(
            result.unwrap().warnings,
            vec!["WARNING: [youtube] yt1: Some subtitles may be missing".to_string()]
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_drop_a_cache_write_warning_from_a_probe() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let ytdlp = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-captions-cache-warning",
            UPLOADED_CAPTIONS_INFO_JSON,
            "WARNING: Writing cache to '/home/yarrtube/.cache/yt-dlp/youtube-sigfuncs/0229cd64-main-104.json' failed: Traceback (most recent call last):\n  File \"yt_dlp/cache.py\", line 41, in store\nPermissionError: [Errno 13] Permission denied: '/home/yarrtube'\n",
        );

        let result = probe_captions(&ytdlp, "https://example.com/video", &staging_dir);

        assert_eq!(result.unwrap().warnings, Vec::<String>::new());
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_drop_a_formats_skipped_warning_from_a_probe() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let ytdlp = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-captions-formats-warning",
            UPLOADED_CAPTIONS_INFO_JSON,
            &format!("{SABR_WARNING}\n"),
        );

        let result = probe_captions(&ytdlp, "https://example.com/video", &staging_dir);

        assert_eq!(result.unwrap().warnings, Vec::<String>::new());
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_keep_a_caption_warning_next_to_harmless_ones_in_a_probe() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let ytdlp = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-captions-mixed-warnings",
            UPLOADED_CAPTIONS_INFO_JSON,
            &format!(
                "WARNING: Writing cache to '/home/yarrtube/.cache/yt-dlp/youtube-sigfuncs/a.json' failed: Traceback (most recent call last):\n{SABR_WARNING}\nWARNING: [youtube] yt1: Some subtitles may be missing\n"
            ),
        );

        let result = probe_captions(&ytdlp, "https://example.com/video", &staging_dir);

        assert_eq!(
            result.unwrap().warnings,
            vec!["WARNING: [youtube] yt1: Some subtitles may be missing".to_string()]
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_keep_a_failure_warning_other_than_a_cache_write_in_a_probe() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let ytdlp = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-captions-other-failure-warning",
            UPLOADED_CAPTIONS_INFO_JSON,
            "WARNING: [youtube] yt1: Subtitles download failed: HTTP Error 429: Too Many Requests\n",
        );

        let result = probe_captions(&ytdlp, "https://example.com/video", &staging_dir);

        assert_eq!(
            result.unwrap().warnings,
            vec![
                "WARNING: [youtube] yt1: Subtitles download failed: HTTP Error 429: Too Many Requests"
                    .to_string()
            ]
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_fail_the_probe_on_a_clean_failed_exit() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-captions-staging");
        let ytdlp = fake_ytdlp_writing_stderr(
            "ytdlp-captions-failing",
            "ERROR: [youtube] yt1: HTTP Error 429: Too Many Requests",
            1,
        );

        let result = probe_captions(&ytdlp, "https://example.com/video", &staging_dir);

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err("yt-dlp failed to probe captions for https://example.com/video: ERROR: [youtube] yt1: HTTP Error 429: Too Many Requests".to_string())
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_fail_the_chapters_fetch_on_a_clean_failed_exit() {
        let ytdlp = fake_ytdlp_writing_stderr(
            "ytdlp-chapters-failing",
            "ERROR: [youtube] yt1: Video unavailable",
            1,
        );

        let result = fetch_chapters(&ytdlp, "https://example.com/video");

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err("yt-dlp failed to fetch the chapters of https://example.com/video: ERROR: [youtube] yt1: Video unavailable".to_string())
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_manual_subtitle_flags_for_a_manual_track() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-subtitles-staging");
        let fake = test_support::FakeYtDlp::with_downloaded_files("", &["yt1.en.srt"]);
        let probe = a_probe_in(&staging_dir);

        fetch_subtitles(
            &fake.path,
            &probe,
            &caption_track("en", "en", CaptionSource::Manual),
            &staging_dir,
        )
        .unwrap();

        assert_eq!(
            fake.captured_args(),
            [
                "--socket-timeout",
                "30",
                "--load-info-json",
                &staging_dir.join("info.json").to_string_lossy(),
                "-o",
                "%(id)s.%(ext)s",
                "--skip-download",
                "--write-subs",
                "--sub-langs",
                "en",
                "--sub-format",
                "vtt",
                "--convert-subs",
                "srt",
                "--quiet",
                "--no-warnings",
            ]
            .map(str::to_string)
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_auto_subtitle_flags_for_an_automatic_track() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-subtitles-staging");
        let fake = test_support::FakeYtDlp::with_downloaded_files("", &["yt1.en-orig.srt"]);
        let probe = a_probe_in(&staging_dir);

        fetch_subtitles(
            &fake.path,
            &probe,
            &caption_track("en-orig", "en", CaptionSource::Automatic),
            &staging_dir,
        )
        .unwrap();

        assert_eq!(
            fake.captured_args(),
            [
                "--socket-timeout",
                "30",
                "--load-info-json",
                &staging_dir.join("info.json").to_string_lossy(),
                "-o",
                "%(id)s.%(ext)s",
                "--skip-download",
                "--write-auto-subs",
                "--sub-langs",
                "en-orig",
                "--sub-format",
                "vtt",
                "--convert-subs",
                "srt",
                "--quiet",
                "--no-warnings",
            ]
            .map(str::to_string)
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_the_written_srt_and_its_contents() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-subtitles-staging");
        std::fs::write(staging_dir.join("info.json"), "{}").unwrap();
        let srt = "1\n00:00:00,000 --> 00:00:02,000\nHello there\n";
        let fake = test_support::FakeYtDlp::writing_file("yt1.en.srt", srt);
        let probe = a_probe_in(&staging_dir);

        let result = fetch_subtitles(
            &fake.path,
            &probe,
            &caption_track("en", "en", CaptionSource::Manual),
            &staging_dir,
        );

        assert_eq!(
            result.unwrap(),
            FetchedSubtitles {
                path: staging_dir.join("yt1.en.srt"),
                srt: srt.to_string(),
            }
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_the_srt_of_the_requested_track_if_another_is_staged() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-subtitles-staging");
        std::fs::write(staging_dir.join("info.json"), "{}").unwrap();
        std::fs::write(staging_dir.join("yt1.es.srt"), "stale").unwrap();
        let srt = "1\n00:00:00,000 --> 00:00:02,000\nHello there\n";
        let fake = test_support::FakeYtDlp::writing_file("yt1.en.srt", srt);
        let probe = a_probe_in(&staging_dir);

        let result = fetch_subtitles(
            &fake.path,
            &probe,
            &caption_track("en", "en", CaptionSource::Manual),
            &staging_dir,
        );

        assert_eq!(
            result.unwrap(),
            FetchedSubtitles {
                path: staging_dir.join("yt1.en.srt"),
                srt: srt.to_string(),
            }
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_fail_when_no_srt_was_written() {
        let staging_dir = test_support::unique_temp_dir("ytdlp-subtitles-staging");
        std::fs::write(staging_dir.join("info.json"), "{}").unwrap();
        let fake = test_support::FakeYtDlp::with_exit_code(0);
        let probe = a_probe_in(&staging_dir);

        let result = fetch_subtitles(
            &fake.path,
            &probe,
            &caption_track("en", "en", CaptionSource::Manual),
            &staging_dir,
        );

        assert_eq!(
            result.map_err(|e| e.to_string()),
            Err("yt-dlp wrote no SubRip file for the en subtitles".to_string())
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_the_staged_thumbnail_written_next_to_the_download() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let staging_dir = unique_temp_dir("ytdlp-staged-thumbnail");
        let fake = FakeYtDlp::with_downloaded_files("yt1.mp4", &["yt1.mp4", "yt1.jpg"]);

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &staging_dir,
            )
            .unwrap(),
        );

        assert_eq!(result.thumbnail_path, Some(staging_dir.join("yt1.jpg")));
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_truncate_a_fractional_duration_to_whole_seconds() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(
            serde_json::json!({ "duration": 223.9, "filename": "My Video.mp4" }),
        ));
        let output_dir = test_support::unique_temp_dir("ytdlp-output-duration-fractional");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &output_dir,
            )
            .unwrap(),
        );

        assert_eq!(result.duration_seconds, Some(223));
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_treat_an_unreadable_duration_as_none_without_affecting_the_filename() {
        let fake = test_support::FakeYtDlp::with_stdout(&printed(
            serde_json::json!({ "duration": "NA", "filename": "My Video.mp4" }),
        ));
        let output_dir = test_support::unique_temp_dir("ytdlp-output-duration-na");

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &output_dir,
            )
            .unwrap(),
        );

        assert_eq!(result.duration_seconds, None);
        assert_eq!(result.media_path, output_dir.join("My Video.mp4"));
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_treat_a_missing_duration_as_none() {
        use test_support::{DEFAULT_PRINTED_FILENAME, FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-output-duration-missing");
        let fake = FakeYtDlp::with_exit_code(0);

        let result = unwrap_succeeded(
            download_video(
                &fake.path,
                "https://example.com/video",
                Quality::High,
                &output_dir,
            )
            .unwrap(),
        );

        assert_eq!(result.media_path, output_dir.join(DEFAULT_PRINTED_FILENAME));
        assert_eq!(result.duration_seconds, None);
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    fn it_should_error_when_no_binary_exists_at_the_configured_path() {
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-output-missing-binary");
        let missing_path = output_dir.join("does-not-exist");

        let result = download_video(
            &missing_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        );

        assert!(result.is_err());
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    fn it_should_fail_with_an_install_hint_if_no_binary_exists() {
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-output-missing-binary-message");
        let missing_path = output_dir.join("does-not-exist");

        let result = download_video(
            &missing_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        );

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err(format!(
                "`yt-dlp` was not found at {}. Install yt-dlp there or run update-ytdlp before running yarrtube.",
                missing_path.display()
            ))
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn it_should_fail_to_run_if_the_binary_is_not_executable() {
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-output-non-executable-binary");
        let non_executable_path = output_dir.join("yt-dlp");
        std::fs::write(&non_executable_path, "#!/bin/sh\nexit 0\n").unwrap();

        let result = download_video(
            &non_executable_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        );

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err(
                "Failed to run yt-dlp for https://example.com/video: Permission denied (os error 13)"
                    .to_string()
            )
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn it_should_fail_with_a_timeout_if_yt_dlp_outlives_its_deadline() {
        use test_support::FakeYtDlp;

        let fake = FakeYtDlp::sleeping();
        let started = std::time::Instant::now();

        let result = YtDlpCommand::new(&fake.path, Duration::from_secs(1)).run("for x");

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err("yt-dlp timed out after 1 second (for x)".to_string())
        );
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn it_should_kill_the_children_of_a_timed_out_yt_dlp() {
        use test_support::FakeYtDlp;

        let fake = FakeYtDlp::sleeping();

        let _ = YtDlpCommand::new(&fake.path, Duration::from_secs(1)).run("for x");

        let pids = fake.pids();
        assert_eq!(pids.len(), 2);
        assert_eq!(
            pids.into_iter().map(is_running).collect::<Vec<_>>(),
            vec![false, false]
        );
    }

    #[cfg(unix)]
    #[test]
    fn it_should_return_the_whole_output_of_a_yt_dlp_that_exits_in_time() {
        // Past any pipe buffer, so a sequential read would deadlock.
        let stdout = "o".repeat(1 << 20);
        let stderr = "e".repeat(1 << 20);
        let succeeding = fake_ytdlp_writing_and_exiting("ytdlp-large-ok", &stdout, &stderr, 0);
        let failing = fake_ytdlp_writing_and_exiting("ytdlp-large-fail", &stdout, &stderr, 3);
        let run = |path: &Path| YtDlpCommand::new(path, Duration::from_secs(10)).run("for x");

        let succeeded = run(&succeeding);
        let failed = run(&failing);

        assert_eq!(
            succeeded
                .map(|outcome| match outcome {
                    RunOutcome::Success(output) => Some(output.stdout),
                    RunOutcome::CleanFailure { .. } => None,
                })
                .map_err(|e| e.to_string()),
            Ok(Some(stdout.into_bytes()))
        );
        assert_eq!(
            failed
                .map(|outcome| match outcome {
                    RunOutcome::Success(_) => None,
                    RunOutcome::CleanFailure { stderr_raw } => Some(stderr_raw),
                })
                .map_err(|e| e.to_string()),
            Ok(Some(stderr))
        );
    }

    #[cfg(unix)]
    #[test]
    fn it_should_pass_a_socket_timeout_to_yt_dlp() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let staging_dir = unique_temp_dir("ytdlp-socket-timeout");
        let fake = FakeYtDlp::with_exit_code(0);

        download_video(
            &fake.path,
            "https://example.com/v",
            Quality::High,
            &staging_dir,
        )
        .unwrap();

        assert_eq!(
            fake.captured_args()[..2],
            ["--socket-timeout".to_string(), "30".to_string()]
        );
        std::fs::remove_dir_all(&staging_dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn it_should_kill_the_children_left_by_a_yt_dlp_that_exits_in_time() {
        use test_support::FakeYtDlp;

        let fake = FakeYtDlp::leaving_a_child();
        let started = std::time::Instant::now();

        let result = YtDlpCommand::new(&fake.path, Duration::from_secs(10)).run("for x");

        assert!(matches!(result, Ok(RunOutcome::Success(_))));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(
            fake.pids().into_iter().map(is_running).collect::<Vec<_>>(),
            vec![false]
        );
    }

    #[test]
    fn it_should_describe_a_deadline_in_whole_units() {
        assert_eq!(
            [
                DOWNLOAD_DEADLINE,
                PROBE_DEADLINE,
                Duration::from_secs(1),
                Duration::from_secs(90),
            ]
            .map(deadline_text),
            ["4 hours", "15 minutes", "1 second", "90 seconds"].map(str::to_string)
        );
    }

    /// Whether `pid` is still alive two seconds from now. A zombie is dead:
    /// an orphan killed with its group waits for whoever adopted it to reap
    /// it, which on Linux may never happen during the test. The wait covers
    /// SIGKILL landing asynchronously after `killpg` returns.
    #[cfg(unix)]
    fn is_running(pid: i32) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < deadline {
            let state = Command::new("ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output()
                .unwrap()
                .stdout;
            let state = String::from_utf8_lossy(&state);
            if state.trim().is_empty() || state.trim().starts_with('Z') {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    #[cfg(unix)]
    fn fake_ytdlp_writing_stderr(
        dir_name: &str,
        stderr: &str,
        exit_code: i32,
    ) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let bin_dir = test_support::unique_temp_dir(dir_name);
        let script_path = bin_dir.join("yt-dlp");
        let stderr_path = bin_dir.join("stderr-content");
        std::fs::write(&stderr_path, stderr).unwrap();
        std::fs::write(
            &script_path,
            format!(
                "#!/bin/sh\ncat \"{}\" >&2\nexit {exit_code}\n",
                stderr_path.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        script_path
    }

    /// A fake `yt-dlp` that prints `stdout` to stdout and `stderr` to stderr
    /// (each from a file, so content is immune to shell quoting) and exits 0 —
    /// for driving a successful download whose stderr still carries a warning.
    #[cfg(unix)]
    fn fake_ytdlp_writing_stdout_and_stderr(
        dir_name: &str,
        stdout: &str,
        stderr: &str,
    ) -> std::path::PathBuf {
        fake_ytdlp_writing_and_exiting(dir_name, stdout, stderr, 0)
    }

    /// `fake_ytdlp_writing_stdout_and_stderr`, exiting with `exit_code`.
    #[cfg(unix)]
    fn fake_ytdlp_writing_and_exiting(
        dir_name: &str,
        stdout: &str,
        stderr: &str,
        exit_code: i32,
    ) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;

        let bin_dir = test_support::unique_temp_dir(dir_name);
        let script_path = bin_dir.join("yt-dlp");
        let stdout_path = bin_dir.join("stdout-content");
        let stderr_path = bin_dir.join("stderr-content");
        std::fs::write(&stdout_path, stdout).unwrap();
        std::fs::write(&stderr_path, stderr).unwrap();
        std::fs::write(
            &script_path,
            format!(
                "#!/bin/sh\ncat \"{}\"\ncat \"{}\" >&2\nexit {exit_code}\n",
                stdout_path.display(),
                stderr_path.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755)).unwrap();
        script_path
    }

    const SABR_WARNING: &str = "WARNING: [youtube] abc123: Some ios client https formats have been skipped as they are missing a URL. YouTube may have enabled the SABR-only streaming experiment for the current session. See https://github.com/yt-dlp/yt-dlp/issues/12482 for more details";

    #[test]
    fn it_should_detect_the_sabr_only_streaming_warning_in_stderr() {
        let stderr = format!("{SABR_WARNING}\n[info] abc123: Downloading 1 format(s): 18\n");

        assert_eq!(sabr_reason(&stderr), Some(SABR_WARNING.to_string()));
    }

    #[test]
    fn it_should_not_detect_sabr_in_a_clean_run() {
        assert_eq!(
            sabr_reason("[info] abc123: Downloading 1 format(s): 399+251\n"),
            None
        );
    }

    #[test]
    fn it_should_not_detect_sabr_in_an_unrelated_warning() {
        assert_eq!(
            sabr_reason("WARNING: [youtube] abc123: Falling back to generic n-function search\n"),
            None
        );
    }

    #[test]
    fn it_should_exclude_warning_lines_from_the_recorded_failure_reason() {
        let stderr =
            format!("{SABR_WARNING}\nERROR: [youtube] abc123: This video is not available\n");

        assert_eq!(
            reason_excluding_warnings(&stderr),
            Some("ERROR: [youtube] abc123: This video is not available".to_string())
        );
    }

    #[test]
    fn it_should_report_no_recorded_reason_when_only_warnings_remain() {
        assert_eq!(
            reason_excluding_warnings(&format!("{SABR_WARNING}\n")),
            None
        );
    }

    #[test]
    fn it_should_exclude_an_indented_warning_continuation_line_from_the_recorded_reason() {
        let stderr = "WARNING: [youtube] abc123: this video may be blocked\n    because it is not available in your country\nERROR: [youtube] abc123: This video is not available\n";

        assert_eq!(
            reason_excluding_warnings(stderr),
            Some("ERROR: [youtube] abc123: This video is not available".to_string())
        );
    }

    const CACHE_WRITE_WARNING: &str = "WARNING: Writing cache to '/home/yarrtube/.cache/yt-dlp/youtube-nsig/abc.json' failed: Traceback (most recent call last):\n  File \"yt_dlp/cache.py\", line 41, in store\n    os.makedirs(os.path.dirname(fn), exist_ok=True)\n  File \"<frozen os>\", line 217, in makedirs\nPermissionError: [Errno 13] Permission denied: '/home/yarrtube'\n\n";

    #[test]
    fn it_should_exclude_a_cache_write_warning_traceback_from_the_recorded_reason() {
        let stderr = format!(
            "{CACHE_WRITE_WARNING}{CACHE_WRITE_WARNING}ERROR: Postprocessing: Conversion failed!\n"
        );

        assert_eq!(
            reason_excluding_warnings(&stderr),
            Some("ERROR: Postprocessing: Conversion failed!".to_string())
        );
    }

    #[test]
    fn it_should_exclude_a_chained_traceback_from_the_recorded_reason() {
        let stderr = "WARNING: Writing cache to '/x.json' failed: Traceback (most recent call last):\n  File \"a.py\", line 1, in f\nFileNotFoundError: /x\n\nDuring handling of the above exception, another exception occurred:\n\nTraceback (most recent call last):\n  File \"b.py\", line 2, in g\nPermissionError: [Errno 13] Permission denied: '/home/yarrtube'\n\nERROR: [youtube] abc123: This video is not available\n";

        assert_eq!(
            reason_excluding_warnings(stderr),
            Some("ERROR: [youtube] abc123: This video is not available".to_string())
        );
    }

    #[test]
    fn it_should_keep_an_unindented_line_after_a_plain_warning_in_the_recorded_reason() {
        let stderr = "WARNING: [youtube] abc123: something odd\nPermissionError: [Errno 13] Permission denied: '/videos'\n";

        assert_eq!(
            reason_excluding_warnings(stderr),
            Some("PermissionError: [Errno 13] Permission denied: '/videos'".to_string())
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_not_report_a_cache_write_failure_as_the_reason_of_a_failed_download() {
        let script_path = fake_ytdlp_writing_stderr(
            "ytdlp-download-cache-warning-failure",
            &format!("{CACHE_WRITE_WARNING}ERROR: Postprocessing: Conversion failed!\n"),
            1,
        );
        let output_dir = test_support::unique_temp_dir("ytdlp-download-cache-warning-out");

        let result = download_video(
            &script_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert_eq!(
            result,
            DownloadAttempt::Failed {
                failure: DownloadFailure::new("ERROR: Postprocessing: Conversion failed!"),
                sabr_notice: None,
            }
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_a_sabr_notice_on_a_successful_but_degraded_download() {
        let script_path = fake_ytdlp_writing_stdout_and_stderr(
            "ytdlp-download-sabr-success",
            &printed(serde_json::json!({ "filename": "My Video.mp4" })),
            &format!("{SABR_WARNING}\n"),
        );
        let output_dir = test_support::unique_temp_dir("ytdlp-download-sabr-success-out");

        let result = download_video(
            &script_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert_eq!(
            result,
            DownloadAttempt::Succeeded(DownloadedVideo {
                height: None,
                media_path: output_dir.join("My Video.mp4"),
                thumbnail_path: None,
                duration_seconds: None,
                published_at: None,
                sabr_notice: Some(SABR_WARNING.to_string()),
                chapters: Some(vec![]),
            })
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_report_a_sabr_notice_and_a_warning_free_reason_on_a_failed_download() {
        let script_path = fake_ytdlp_writing_stderr(
            "ytdlp-download-sabr-failure",
            &format!("{SABR_WARNING}\nERROR: [youtube] abc123: This video is not available\n"),
            1,
        );
        let output_dir = test_support::unique_temp_dir("ytdlp-download-sabr-failure-out");

        let result = download_video(
            &script_path,
            "https://example.com/video",
            Quality::High,
            &output_dir,
        )
        .unwrap();

        assert_eq!(
            result,
            DownloadAttempt::Failed {
                failure: DownloadFailure::new(
                    "ERROR: [youtube] abc123: This video is not available"
                ),
                sabr_notice: Some(SABR_WARNING.to_string()),
            }
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_the_precise_reason_a_diagnostic_probe_prints() {
        let script_path = fake_ytdlp_writing_stderr(
            "ytdlp-diagnose-reason",
            "ERROR: [youtube] abc123: Join this channel to get access to members-only content like this video, and other exclusive perks.\n",
            1,
        );

        let result = diagnose(&script_path, "https://example.com/video").unwrap();

        assert_eq!(
            result,
            Some(
                "Join this channel to get access to members-only content like this video, and other exclusive perks."
                    .to_string()
            )
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_none_when_a_diagnostic_probe_finds_only_a_bare_video_unavailable() {
        let script_path = fake_ytdlp_writing_stderr(
            "ytdlp-diagnose-bare",
            "ERROR: [youtube] abc123: Video unavailable\n",
            1,
        );

        let result = diagnose(&script_path, "https://example.com/video").unwrap();

        assert_eq!(result, None);
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_none_when_a_diagnostic_probe_exits_cleanly() {
        let fake = test_support::FakeYtDlp::with_stdout("");

        let result = diagnose(&fake.path, "https://example.com/video").unwrap();

        assert_eq!(result, None);
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_the_simulate_and_alternate_client_flags_to_the_diagnostic_probe() {
        let fake = test_support::FakeYtDlp::with_stdout("");

        diagnose(&fake.path, "https://example.com/video").unwrap();

        assert_eq!(
            fake.captured_args(),
            vec![
                "--socket-timeout".to_string(),
                "30".to_string(),
                "--simulate".to_string(),
                "--no-warnings".to_string(),
                "--extractor-args".to_string(),
                "youtube:player_client=default,android,ios,web_safari".to_string(),
                "https://example.com/video".to_string(),
            ]
        );
    }

    #[test]
    fn it_should_error_when_no_binary_exists_at_the_configured_path_for_a_diagnostic_probe() {
        use test_support::unique_temp_dir;

        let dir = unique_temp_dir("ytdlp-diagnose-missing-binary");
        let missing_path = dir.join("does-not-exist");

        let result = diagnose(&missing_path, "https://example.com/video");

        assert!(result.is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn it_should_fail_with_an_install_hint_if_no_binary_exists_for_a_diagnostic_probe() {
        use test_support::unique_temp_dir;

        let dir = unique_temp_dir("ytdlp-diagnose-missing-binary-message");
        let missing_path = dir.join("does-not-exist");

        let result = diagnose(&missing_path, "https://example.com/video");

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err(format!(
                "`yt-dlp` was not found at {}. Install yt-dlp there or run update-ytdlp before running yarrtube.",
                missing_path.display()
            ))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn it_should_fail_to_run_if_the_binary_is_not_executable_for_a_diagnostic_probe() {
        use test_support::unique_temp_dir;

        let dir = unique_temp_dir("ytdlp-diagnose-non-executable-binary");
        let non_executable_path = dir.join("yt-dlp");
        std::fs::write(&non_executable_path, "#!/bin/sh\nexit 0\n").unwrap();

        let result = diagnose(&non_executable_path, "https://example.com/video");

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err(
                "Failed to run yt-dlp diagnostic probe for https://example.com/video: Permission denied (os error 13)"
                    .to_string()
            )
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_the_printed_thumbnail_filename_on_success() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-thumbnail-output");
        let fake = FakeYtDlp::with_stdout(&printed(
            serde_json::json!({ "thumbnails.-1.filepath": "My Video.jpg" }),
        ));

        let result = fetch_thumbnail(&fake.path, "https://example.com/video", &output_dir).unwrap();

        assert_eq!(
            result,
            ThumbnailFetch::Fetched(FetchedThumbnail {
                path: output_dir.join("My Video.jpg"),
                published_at: None,
            })
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_thumbnail_only_flags_to_yt_dlp() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-thumbnail-flags");
        let fake = FakeYtDlp::with_stdout(&printed(
            serde_json::json!({ "thumbnails.-1.filepath": "My Video.jpg" }),
        ));

        fetch_thumbnail(&fake.path, "https://example.com/video", &output_dir).unwrap();

        let expected = vec![
            "--socket-timeout".to_string(),
            "30".to_string(),
            "-o".to_string(),
            "%(id)s.%(ext)s".to_string(),
            "--skip-download".to_string(),
            "--write-thumbnail".to_string(),
            "--convert-thumbnails".to_string(),
            "jpg".to_string(),
            "--quiet".to_string(),
            "--no-warnings".to_string(),
            "--print".to_string(),
            "after_video:%(.{timestamp,upload_date,thumbnails.-1.filepath})j".to_string(),
            "https://example.com/video".to_string(),
        ];
        assert_eq!(fake.captured_args(), expected);
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_unavailable_without_a_reason_when_yt_dlp_prints_no_thumbnail() {
        use test_support::{FakeYtDlp, unique_temp_dir};

        let output_dir = unique_temp_dir("ytdlp-thumbnail-na");
        let fake = FakeYtDlp::with_stdout(&printed(serde_json::json!({ "timestamp": 1773568800 })));

        let result = fetch_thumbnail(&fake.path, "https://example.com/video", &output_dir).unwrap();

        assert_eq!(result, ThumbnailFetch::Unavailable { reason: None });
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_return_unavailable_with_the_reason_on_a_clean_failed_thumbnail_fetch() {
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-thumbnail-failed-exit");
        let script_path = fake_ytdlp_writing_stderr(
            "ytdlp-thumbnail-failed-exit-bin",
            "WARNING: [youtube] x: some warning\nERROR: [youtube] x: Video unavailable\n",
            1,
        );

        let result =
            fetch_thumbnail(&script_path, "https://example.com/video", &output_dir).unwrap();

        assert_eq!(
            result,
            ThumbnailFetch::Unavailable {
                reason: Some("ERROR: [youtube] x: Video unavailable".to_string()),
            }
        );
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    fn it_should_error_when_no_binary_exists_at_the_configured_path_for_thumbnail_fetch() {
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-thumbnail-missing-binary");
        let missing_path = output_dir.join("does-not-exist");

        let result = fetch_thumbnail(&missing_path, "https://example.com/video", &output_dir);

        assert!(result.is_err());
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    fn it_should_map_high_quality_to_an_uncapped_selector() {
        assert_eq!(
            args_for_quality(Quality::High),
            vec![
                "-f".to_string(),
                "bv+ba/b".to_string(),
                "-S".to_string(),
                "codec:h264:aac,ext:mp4:m4a".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
                "--remux-video".to_string(),
                "mp4".to_string(),
            ]
        );
    }

    #[test]
    fn it_should_map_mid_quality_to_a_720p_capped_selector() {
        assert_eq!(
            args_for_quality(Quality::Mid),
            vec![
                "-f".to_string(),
                "bv[height<=720]+ba/b[height<=720]".to_string(),
                "-S".to_string(),
                "codec:h264:aac,ext:mp4:m4a".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
                "--remux-video".to_string(),
                "mp4".to_string(),
            ]
        );
    }

    #[test]
    fn it_should_map_low_quality_to_a_480p_capped_selector() {
        assert_eq!(
            args_for_quality(Quality::Low),
            vec![
                "-f".to_string(),
                "bv[height<=480]+ba/b[height<=480]".to_string(),
                "-S".to_string(),
                "codec:h264:aac,ext:mp4:m4a".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
                "--remux-video".to_string(),
                "mp4".to_string(),
            ]
        );
    }

    #[test]
    fn it_should_create_the_output_directory_when_it_does_not_exist() {
        let base = test_support::unique_temp_dir("ensure-output-dir");
        let output_dir = base.join("nested");
        assert!(!output_dir.exists());

        ensure_output_dir(&output_dir).unwrap();

        assert!(output_dir.is_dir());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn it_should_parse_one_json_line_per_discovered_video() {
        let stdout =
            "{\"id\": \"vid1\", \"title\": \"One\"}\n{\"id\": \"vid2\", \"title\": \"Two\"}\n";
        let fake = test_support::FakeYtDlp::with_stdout(stdout);

        let videos = list_channel_videos(
            &fake.path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .unwrap();

        assert_eq!(
            videos,
            vec![
                ChannelVideoEntry {
                    youtube_id: "vid1".to_string(),
                    title: "One".to_string()
                },
                ChannelVideoEntry {
                    youtube_id: "vid2".to_string(),
                    title: "Two".to_string()
                },
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_skip_upcoming_entries_when_listing_channel_videos() {
        let stdout = "{\"id\": \"premiere\", \"title\": \"Soon\", \"live_status\": \"is_upcoming\"}\n{\"id\": \"vid1\", \"title\": \"One\", \"live_status\": null}\n{\"id\": \"vid2\", \"title\": \"Two\"}\n";
        let fake = test_support::FakeYtDlp::with_stdout(stdout);

        let videos = list_channel_videos(
            &fake.path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .unwrap();

        assert_eq!(
            videos,
            vec![
                ChannelVideoEntry {
                    youtube_id: "vid1".to_string(),
                    title: "One".to_string()
                },
                ChannelVideoEntry {
                    youtube_id: "vid2".to_string(),
                    title: "Two".to_string()
                },
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_skip_live_and_post_live_entries_when_listing_channel_videos() {
        let stdout = "{\"id\": \"live\", \"title\": \"Live now\", \"live_status\": \"is_live\"}\n{\"id\": \"processing\", \"title\": \"Just ended\", \"live_status\": \"post_live\"}\n{\"id\": \"vid1\", \"title\": \"One\"}\n";
        let fake = test_support::FakeYtDlp::with_stdout(stdout);

        let videos = list_channel_videos(
            &fake.path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .unwrap();

        assert_eq!(
            videos,
            vec![ChannelVideoEntry {
                youtube_id: "vid1".to_string(),
                title: "One".to_string()
            }]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_keep_entries_with_a_finished_or_absent_live_status() {
        let stdout = "{\"id\": \"vod\", \"title\": \"Past stream\", \"live_status\": \"was_live\"}\n{\"id\": \"vid1\", \"title\": \"One\", \"live_status\": \"not_live\"}\n{\"id\": \"vid2\", \"title\": \"Two\"}\n";
        let fake = test_support::FakeYtDlp::with_stdout(stdout);

        let videos = list_channel_videos(
            &fake.path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .unwrap();

        assert_eq!(
            videos,
            vec![
                ChannelVideoEntry {
                    youtube_id: "vod".to_string(),
                    title: "Past stream".to_string()
                },
                ChannelVideoEntry {
                    youtube_id: "vid1".to_string(),
                    title: "One".to_string()
                },
                ChannelVideoEntry {
                    youtube_id: "vid2".to_string(),
                    title: "Two".to_string()
                },
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_pass_the_limit_through_the_index_range_flag() {
        let fake = test_support::FakeYtDlp::with_stdout("");

        list_channel_videos(&fake.path, "https://www.youtube.com/@somechannel/videos", 5).unwrap();

        assert!(fake.captured_args().contains(&"1:5".to_string()));
    }

    #[test]
    #[cfg(unix)]
    fn it_should_error_with_the_reason_when_listing_channel_videos_fails() {
        let script_path = fake_ytdlp_writing_stderr(
            "ytdlp-channel-videos-failed-exit",
            "ERROR: [youtube:tab] @somechannel: This channel does not exist\n",
            1,
        );

        let result = list_channel_videos(
            &script_path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .map_err(|e| e.to_string());

        assert_eq!(
            result,
            Err("yt-dlp failed to list channel videos for https://www.youtube.com/@somechannel/videos: ERROR: [youtube:tab] @somechannel: This channel does not exist".to_string())
        );
    }

    #[test]
    fn it_should_error_when_no_binary_exists_at_the_configured_path_for_channel_video_listing() {
        use test_support::unique_temp_dir;

        let output_dir = unique_temp_dir("ytdlp-channel-videos-missing-binary");
        let missing_path = output_dir.join("does-not-exist");

        let result = list_channel_videos(
            &missing_path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        );

        assert!(result.is_err());
        std::fs::remove_dir_all(&output_dir).unwrap();
    }

    #[test]
    fn it_should_fail_with_an_install_hint_if_no_binary_exists_for_channel_video_listing() {
        use test_support::unique_temp_dir;

        let dir = unique_temp_dir("ytdlp-channel-videos-missing-binary-message");
        let missing_path = dir.join("does-not-exist");

        let result = list_channel_videos(
            &missing_path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        );

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err(format!(
                "`yt-dlp` was not found at {}. Install yt-dlp there or run update-ytdlp before running yarrtube.",
                missing_path.display()
            ))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn it_should_fail_to_run_if_the_binary_is_not_executable_for_channel_video_listing() {
        use test_support::unique_temp_dir;

        let dir = unique_temp_dir("ytdlp-channel-videos-non-executable-binary");
        let non_executable_path = dir.join("yt-dlp");
        std::fs::write(&non_executable_path, "#!/bin/sh\nexit 0\n").unwrap();

        let result = list_channel_videos(
            &non_executable_path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        );

        assert_eq!(
            result.map(|_| ()).map_err(|e| e.to_string()),
            Err(
                "Failed to run yt-dlp for https://www.youtube.com/@somechannel/videos: Permission denied (os error 13)"
                    .to_string()
            )
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Regression test for the JSON-line parsing format (see design.md):
    /// a delimited `"%(title)s | ..."` format would corrupt parsing on a
    /// title containing `|`; JSON output doesn't have that failure mode.
    #[test]
    #[cfg(unix)]
    fn it_should_parse_a_title_containing_a_pipe_character_without_corrupting_adjacent_videos() {
        let stdout = serde_json::json!({"id": "vid1", "title": "Before | After"}).to_string()
            + "\n"
            + &serde_json::json!({"id": "vid2", "title": "Untouched"}).to_string()
            + "\n";
        let fake = test_support::FakeYtDlp::with_stdout(&stdout);

        let videos = list_channel_videos(
            &fake.path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .unwrap();

        assert_eq!(
            videos,
            vec![
                ChannelVideoEntry {
                    youtube_id: "vid1".to_string(),
                    title: "Before | After".to_string()
                },
                ChannelVideoEntry {
                    youtube_id: "vid2".to_string(),
                    title: "Untouched".to_string()
                },
            ]
        );
    }

    #[test]
    #[cfg(unix)]
    fn it_should_parse_a_title_containing_an_embedded_newline() {
        let stdout =
            serde_json::json!({"id": "vid1", "title": "Line one\nLine two"}).to_string() + "\n";
        let fake = test_support::FakeYtDlp::with_stdout(&stdout);

        let videos = list_channel_videos(
            &fake.path,
            "https://www.youtube.com/@somechannel/videos",
            10,
        )
        .unwrap();

        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].title, "Line one\nLine two");
    }
}
