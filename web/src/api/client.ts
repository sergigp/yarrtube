import type {
  Announcement,
  AppVersion,
  CategoryList,
  CategoryMembers,
  CategoryVideo,
  CreatedCategory,
  NewCategory,
  ChannelListItem,
  ChannelPreview,
  CreatedChannel,
  DirectoryListing,
  HomeVideos,
  VideoSearchResults,
  PlaylistListItem,
  PlaylistPreview,
  AnthropicServer,
  OllamaServer,
  PlexStatus,
  PlexSyncKind,
  Preferences,
  PreferencesPatch,
  RecordProgressResponse,
  Task,
  Video,
  VideoCategories,
  VideoProgress,
  HomeSpot,
  HomeVisit,
  HomeMetrics,
  PlayOrigin,
} from './types'
import { parseAnnouncements } from '@/lib/announcements'

interface RequestOptions {
  method?: 'GET' | 'POST' | 'PATCH' | 'PUT' | 'DELETE'
  body?: unknown
  /** Names the request in the fallback error message; defaults to the path. */
  label?: string
}

/**
 * Sends a request under `/api`; rejects with the server's error message when
 * it gives one. Returns the raw `Response`, leaving body parsing to the
 * typed wrappers below (DELETE and action endpoints respond with no body).
 */
async function send(path: string, { method = 'GET', body, label }: RequestOptions = {}): Promise<Response> {
  const response = await fetch(`/api${path}`, {
    method,
    ...(body !== undefined && {
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(body),
    }),
  })
  if (!response.ok) {
    const errorBody = (await response.json().catch(() => null)) as { error?: string } | null
    throw new Error(
      errorBody?.error ?? `request to ${label ?? path} failed with status ${response.status}`,
    )
  }
  return response
}

async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const response = await send(path, options)
  return response.json() as Promise<T>
}

export function fetchPlaylists(): Promise<PlaylistListItem[]> {
  return request('/playlists')
}

export function fetchVideos(playlistId: string): Promise<Video[]> {
  return request(`/playlists/${encodeURIComponent(playlistId)}/videos`)
}

export function fetchHomeVideos(): Promise<HomeVideos> {
  return request('/videos/home')
}

/** Downloaded videos whose title contains `text` (at least 2 characters once trimmed). */
export function searchVideos(text: string): Promise<VideoSearchResults> {
  return request(`/videos/search?q=${encodeURIComponent(text)}`)
}

export function fetchTasks(): Promise<Task[]> {
  return request('/tasks')
}

/** The version the running daemon was built for (`dev` for local builds). */
export function fetchVersion(): Promise<AppVersion> {
  return request('/version')
}

export function fetchPreferences(): Promise<Preferences> {
  return request('/preferences')
}

export function fetchPlexStatus(): Promise<PlexStatus> {
  return request('/plex')
}

/** Makes the `kind` Plex sync due now. */
export async function requestPlexSync(kind: PlexSyncKind): Promise<void> {
  await send(`/plex/syncs/${kind}`, { method: 'POST', label: `Plex ${kind} sync` })
}

/** Changes only the preferences in `patch`; resolves with every preference. */
export function patchPreferences(patch: PreferencesPatch): Promise<Preferences> {
  return request('/preferences', { method: 'PATCH', body: patch })
}

/** Checks the Ollama server at `url` (saved or not) and lists its models. */
export function fetchOllama(url: string): Promise<OllamaServer> {
  return request(`/llm/ollama?url=${encodeURIComponent(url)}`)
}

/** Checks Anthropic with the daemon's key and lists the models it can use. */
export function fetchAnthropic(): Promise<AnthropicServer> {
  return request('/llm/anthropic')
}

/**
 * Lists the immediate subdirectories of `path`, relative to the configured
 * videos root; an empty or omitted `path` lists the root itself. `root` in
 * the response is the absolute videos root the add dialog's destination
 * preview is built from.
 */
export function fetchDirectories(path?: string): Promise<DirectoryListing> {
  const query = path ? `?path=${encodeURIComponent(path)}` : ''
  return request(`/directories${query}`)
}

export function videoMediaUrl(playlistPath: string, filename: string): string {
  const encodedPath = playlistPath.split('/').map(encodeURIComponent).join('/')
  const encodedFilename = filename.split('/').map(encodeURIComponent).join('/')
  return `/media/${encodedPath}/${encodedFilename}`
}

/** The WebVTT subtitles of the stored video `videoId`. */
export function videoSubtitlesUrl(videoId: string): string {
  return `/api/videos/${encodeURIComponent(videoId)}/subtitles.vtt`
}

export function avatarMediaUrl(filename: string): string {
  return `/avatars/${encodeURIComponent(filename)}`
}

export interface CreatePlaylistRequest {
  playlist: string
  path: string
  quality: string
  exclude_from_home: boolean
  reconcile_interval_minutes: number
  summaries_enabled: boolean
  categorization_enabled: boolean
}

export function createPlaylist(body: CreatePlaylistRequest): Promise<PlaylistListItem> {
  return request('/playlists', { method: 'POST', body, label: '/playlists' })
}

/**
 * Looks a playlist ID or URL up on YouTube without tracking it; rejects with
 * the server's error message.
 */
export function previewPlaylist(playlist: string): Promise<PlaylistPreview> {
  return request(`/playlists/preview?playlist=${encodeURIComponent(playlist)}`)
}

export function previewChannel(channel: string): Promise<ChannelPreview> {
  return request(`/channels/preview?channel=${encodeURIComponent(channel)}`)
}

/** Only the settings to change; an absent one keeps its stored value. */
export interface UpdatePlaylistRequest {
  exclude_from_home?: boolean
  hide_unwatched_count?: boolean
  reconcile_interval_minutes?: number
  summaries_enabled?: boolean
  categorization_enabled?: boolean
  keep_removed_videos?: boolean
}

/**
 * Changes whether a playlist's videos are left out of the home view, whether
 * its unwatched count is hidden and/or its reconcile interval.
 */
export function updatePlaylist(id: string, body: UpdatePlaylistRequest): Promise<PlaylistListItem> {
  return request(`/playlists/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body,
    label: `update playlist ${id}`,
  })
}

/** Moves a playlist's show folder to `path`, relative to the videos root. */
export function movePlaylist(id: string, path: string): Promise<PlaylistListItem> {
  return request(`/playlists/${encodeURIComponent(id)}/move`, {
    method: 'POST',
    body: { path },
    label: `move playlist ${id}`,
  })
}

export async function deletePlaylist(id: string): Promise<void> {
  await send(`/playlists/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    label: `delete playlist ${id}`,
  })
}

export async function reconcilePlaylist(id: string): Promise<void> {
  await send(`/playlists/${encodeURIComponent(id)}/reconcile`, {
    method: 'POST',
    label: `reconcile playlist ${id}`,
  })
}

/**
 * Restores a playlist's discarded videos: it forgets the ones it remembers,
 * its stored ones are pending again, and it syncs once.
 */
export async function restoreDiscardedPlaylistVideos(id: string): Promise<void> {
  await send(`/playlists/${encodeURIComponent(id)}/discarded/restore`, {
    method: 'POST',
    label: `restore discarded videos of playlist ${id}`,
  })
}

export function fetchChannels(): Promise<ChannelListItem[]> {
  return request('/channels')
}

export function fetchChannelVideos(handle: string): Promise<Video[]> {
  return request(`/channels/${encodeURIComponent(handle)}/videos`)
}

export async function reconcileChannel(handle: string): Promise<void> {
  await send(`/channels/${encodeURIComponent(handle)}/reconcile`, {
    method: 'POST',
    label: `reconcile channel ${handle}`,
  })
}

/**
 * Restores a channel's discarded videos: it forgets the ones it remembers,
 * its stored ones are pending again, and it syncs once.
 */
export async function restoreDiscardedChannelVideos(handle: string): Promise<void> {
  await send(`/channels/${encodeURIComponent(handle)}/discarded/restore`, {
    method: 'POST',
    label: `restore discarded videos of channel ${handle}`,
  })
}

export interface CreateChannelRequest {
  channel: string
  quality: string
  video_limit: number
  path: string
  reconcile_interval_minutes: number
  summaries_enabled: boolean
  categorization_enabled: boolean
}

export function createChannel(body: CreateChannelRequest): Promise<CreatedChannel> {
  return request('/channels', { method: 'POST', body, label: '/channels' })
}

/** Only the settings to change; an absent one keeps its stored value. */
export interface UpdateChannelRequest {
  quality?: string
  video_limit?: number
  reconcile_interval_minutes?: number
  summaries_enabled?: boolean
  categorization_enabled?: boolean
}

/** Changes a channel's quality, video limit and/or reconcile interval. */
export function updateChannel(handle: string, body: UpdateChannelRequest): Promise<CreatedChannel> {
  return request(`/channels/${encodeURIComponent(handle)}`, {
    method: 'PATCH',
    body,
    label: `update channel ${handle}`,
  })
}

/** Moves a channel's show folder to `path`, relative to the videos root. */
export function moveChannel(handle: string, path: string): Promise<CreatedChannel> {
  return request(`/channels/${encodeURIComponent(handle)}/move`, {
    method: 'POST',
    body: { path },
    label: `move channel ${handle}`,
  })
}

export async function deleteChannel(id: string): Promise<void> {
  await send(`/channels/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    label: `delete channel ${id}`,
  })
}

export async function markChannelWatched(handle: string): Promise<void> {
  await send(`/channels/${encodeURIComponent(handle)}/watched`, {
    method: 'POST',
    label: `mark channel ${handle} watched`,
  })
}

export async function markPlaylistWatched(id: string): Promise<void> {
  await send(`/playlists/${encodeURIComponent(id)}/watched`, {
    method: 'POST',
    label: `mark playlist ${id} watched`,
  })
}

export async function markVideoWatched(videoId: string): Promise<void> {
  await send(`/videos/${encodeURIComponent(videoId)}/watched`, {
    method: 'POST',
    label: `mark video ${videoId} watched`,
  })
}

export function recordVideoProgress(
  videoId: string,
  progress: VideoProgress,
): Promise<RecordProgressResponse> {
  return request(`/videos/${encodeURIComponent(videoId)}/progress`, {
    method: 'POST',
    body: progress,
    label: `record progress of video ${videoId}`,
  })
}

/**
 * Records progress with `navigator.sendBeacon`, which the browser still
 * delivers while the page is being closed or hidden.
 */
export function beaconVideoProgress(videoId: string, progress: VideoProgress): void {
  const body = new Blob([JSON.stringify(progress)], { type: 'application/json' })
  navigator.sendBeacon(`/api/videos/${encodeURIComponent(videoId)}/progress`, body)
}

export function listCategories(): Promise<CategoryList> {
  return request('/categories')
}

/** Without a color, the daemon picks the least used palette color. */
export function createCategory(
  category: Pick<NewCategory, 'name'> & Partial<NewCategory>,
): Promise<CreatedCategory> {
  return request('/categories', { method: 'POST', body: category, label: '/categories' })
}

/** Renames, recolors and/or sets the AI prompt; absent fields are kept. */
export async function updateCategory(
  id: string,
  update: { name?: string; color?: string; ai_prompt?: string },
): Promise<void> {
  await send(`/categories/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body: update,
    label: `update category ${id}`,
  })
}

export async function deleteCategory(id: string): Promise<void> {
  await send(`/categories/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    label: `delete category ${id}`,
  })
}

/** Replaces the category's members with exactly `members`. */
export async function setCategoryMembers(id: string, members: CategoryMembers): Promise<void> {
  await send(`/categories/${encodeURIComponent(id)}/members`, {
    method: 'PUT',
    body: members,
    label: `set members of category ${id}`,
  })
}

export function listCategoryVideos(id: string): Promise<CategoryVideo[]> {
  return request(`/categories/${encodeURIComponent(id)}/videos`)
}

export async function markCategoryWatched(id: string): Promise<void> {
  await send(`/categories/${encodeURIComponent(id)}/watched`, {
    method: 'POST',
    label: `mark category ${id} watched`,
  })
}

/** A stored video's categories, `videoId` being its `id`, never its YouTube id. */
export function getVideoCategories(videoId: string): Promise<VideoCategories> {
  return request(`/videos/${encodeURIComponent(videoId)}/categories`)
}

/** Sets a video copy's category by hand; responds with its categories as they are now. */
export function setVideoCategory(
  videoId: string,
  categoryId: string,
  belongs: boolean,
): Promise<VideoCategories> {
  return request(
    `/videos/${encodeURIComponent(videoId)}/categories/${encodeURIComponent(categoryId)}`,
    { method: 'PUT', body: { belongs }, label: `set category ${categoryId} of video ${videoId}` },
  )
}

/** Retries a video's retrying and failed steps at once. */
export async function retryVideo(videoId: string): Promise<void> {
  await send(`/videos/${encodeURIComponent(videoId)}/retry`, {
    method: 'POST',
    label: `retry video ${videoId}`,
  })
}

/** Discards a video: not downloaded, its files deleted, until its source restores it. */
export async function discardVideo(videoId: string): Promise<void> {
  await send(`/videos/${encodeURIComponent(videoId)}/discard`, {
    method: 'POST',
    label: `discard video ${videoId}`,
  })
}

/** Favorites a video: every copy of its YouTube video. */
export async function favoriteVideo(videoId: string): Promise<void> {
  await send(`/videos/${encodeURIComponent(videoId)}/favorite`, {
    method: 'PUT',
    label: `favorite video ${videoId}`,
  })
}

/** Unfavorites a video: every copy of its YouTube video. */
export async function unfavoriteVideo(videoId: string): Promise<void> {
  await send(`/videos/${encodeURIComponent(videoId)}/favorite`, {
    method: 'DELETE',
    label: `unfavorite video ${videoId}`,
  })
}

/** The favorite videos, most recently favorited first. */
export function fetchFavoriteVideos(): Promise<CategoryVideo[]> {
  return request('/favorites/videos')
}

/** Brings the pending tasks among `ids` forward so they run now. */
export async function runTasksNow(ids: number[]): Promise<void> {
  await send('/tasks/run-now', {
    method: 'POST',
    body: { ids },
    label: 'run tasks now',
  })
}

/** Deletes a video copy's AI verdicts so the AI is asked again. */
export async function deleteVideoAiVerdicts(videoId: string): Promise<void> {
  await send(`/videos/${encodeURIComponent(videoId)}/ai-verdicts`, {
    method: 'DELETE',
    label: `re-run AI for video ${videoId}`,
  })
}

/** Deletes the AI verdicts of every video of a channel or playlist. */
export async function deleteSourceAiVerdicts(source: {
  kind: 'channel' | 'playlist'
  id: string
}): Promise<void> {
  const collection = source.kind === 'channel' ? 'channels' : 'playlists'
  await send(`/${collection}/${encodeURIComponent(source.id)}/ai-verdicts`, {
    method: 'DELETE',
    label: `delete AI verdicts of ${source.kind} ${source.id}`,
  })
}

/** Deletes a category's AI verdicts so its videos are evaluated again. */
export async function deleteCategoryAiVerdicts(categoryId: string): Promise<void> {
  await send(`/categories/${encodeURIComponent(categoryId)}/ai-verdicts`, {
    method: 'DELETE',
    label: `re-evaluate category ${categoryId}`,
  })
}

/** Published on the public repository's `main`, so it can be edited without a release. */
export const ANNOUNCEMENTS_URL =
  'https://raw.githubusercontent.com/sergigp/yarrtube/main/announcements/announcements.json'

export async function fetchAnnouncements(): Promise<Announcement[]> {
  const response = await fetch(ANNOUNCEMENTS_URL)
  if (!response.ok) {
    throw new Error(`announcements request failed with status ${response.status}`)
  }
  return parseAnnouncements(await response.json())
}

export function getHomeMetrics(weeks: number): Promise<HomeMetrics> {
  return request(`/home/metrics?weeks=${weeks}`)
}

export function startHomeVisit(): Promise<HomeVisit> {
  return request('/home/visits', { method: 'POST', label: 'start a home visit' })
}

export async function recordHomeImpression(
  videoId: string,
  { visit_id, ...spot }: HomeSpot,
): Promise<void> {
  await send(`/home/visits/${visit_id}/impressions`, {
    method: 'POST',
    body: { video_id: videoId, ...spot },
    label: `record impression of video ${videoId}`,
  })
}

export function startVideoPlay(videoId: string, origin: PlayOrigin): Promise<{ id: number }> {
  return request(`/videos/${encodeURIComponent(videoId)}/plays`, {
    method: 'POST',
    body: origin,
    label: `record play of video ${videoId}`,
  })
}
