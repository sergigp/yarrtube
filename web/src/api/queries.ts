import { useCallback } from 'react'
import {
  hashKey,
  useQuery,
  useQueryClient,
  type QueryClient,
  type QueryFunctionContext,
  type QueryKey,
  type UseQueryResult,
} from '@tanstack/react-query'
import {
  fetchAnnouncements,
  fetchPlexStatus,
  requestPlexSync,
  fetchChannels,
  fetchChannelVideos,
  fetchHomeVideos,
  fetchAnthropic,
  fetchOllama,
  searchVideos,
  fetchPlaylists,
  fetchPreferences,
  fetchTasks,
  fetchVersion,
  fetchVideos,
  getVideoCategories,
  listCategories,
  listCategoryVideos,
  markCategoryWatched,
  markVideoWatched,
  previewChannel,
  previewPlaylist,
  patchPreferences,
  updateChannel,
  updatePlaylist,
  setVideoCategory,
  deleteVideoAiVerdicts,
  retryVideo,
  discardVideo,
  favoriteVideo,
  unfavoriteVideo,
  fetchFavoriteVideos,
  restoreDiscardedChannelVideos,
  restoreDiscardedPlaylistVideos,
  type UpdateChannelRequest,
  type UpdatePlaylistRequest,
  getHomeMetrics,
} from './client'
import type {
  Announcement,
  AppVersion,
  CategoryList,
  CategoryVideo,
  ChannelListItem,
  ChannelPreview,
  HomeVideos,
  AnthropicServer,
  OllamaServer,
  VideoSearchResults,
  PlaylistListItem,
  PlaylistPreview,
  PlexStatus,
  PlexSyncKind,
  Preferences,
  PreferencesPatch,
  Task,
  Video,
  VideoCategories,
  HomeMetrics,
} from './types'
import { anyWorkInProgress } from '@/lib/libraryPolling'
import {
  aiEnabled,
  categoriesShown,
  categorizationAvailable,
  summariesAvailable,
} from '@/lib/preferences'

// The sidebar lists change rarely and are refetched right after the user's
// own actions; views showing live download progress poll quickly.
const LIBRARY_INTERVAL_MS = 60_000
const LIVE_INTERVAL_MS = 3_000
// The Plex syncs run every few minutes; this catches a requested one finishing.
const PLEX_STATUS_INTERVAL_MS = 5_000
// Slower than the live views: each list reads every video and queued task.
const BUSY_SOURCES_INTERVAL_MS = 5_000

/**
 * The channel and playlist lists poll faster while a source has work in
 * progress, so its "Move…" enables within seconds of it settling.
 */
function sourcesInterval(items: { work_in_progress: boolean }[] | undefined): number {
  return anyWorkInProgress(items) ? BUSY_SOURCES_INTERVAL_MS : LIBRARY_INTERVAL_MS
}

const METRICS_WEEKS = 8

export const queryKeys = {
  channels: ['channels'] as const,
  playlists: ['playlists'] as const,
  categories: ['categories'] as const,
  categoryVideos: (id: string) => ['categories', id, 'videos'] as const,
  channelVideos: (handle: string) => ['channels', handle, 'videos'] as const,
  playlistVideos: (id: string) => ['playlists', id, 'videos'] as const,
  recentVideos: ['videos', 'recent'] as const,
  tasks: ['tasks'] as const,
  announcements: ['announcements'] as const,
  version: ['version'] as const,
  preferences: ['preferences'] as const,
  plexStatus: ['plex'] as const,
  homeMetrics: ['home-metrics'] as const,
  ollama: (url: string) => ['ollama', url] as const,
  anthropic: ['anthropic'] as const,
  // Outside the `['playlists']` and `['channels']` prefixes so refetching the
  // library leaves them be.
  playlistPreview: (value: string) => ['playlist-preview', value] as const,
  channelPreview: (value: string) => ['channel-preview', value] as const,
  videoSearch: (text: string) => ['video-search', text] as const,
  videoCategories: (videoId: string) => ['videos', videoId, 'categories'] as const,
  favoriteVideos: ['favorites'] as const,
}

/** Shortest trimmed text the daemon searches video titles for. */
export const VIDEO_SEARCH_MIN_LENGTH = 2

export function useChannels(): UseQueryResult<ChannelListItem[], Error> {
  return useQuery({
    queryKey: queryKeys.channels,
    queryFn: fetchChannels,
    refetchInterval: (query) => sourcesInterval(query.state.data),
  })
}

export function usePlaylists(): UseQueryResult<PlaylistListItem[], Error> {
  return useQuery({
    queryKey: queryKeys.playlists,
    queryFn: fetchPlaylists,
    refetchInterval: (query) => sourcesInterval(query.state.data),
  })
}

/** Every category; with `enabled: false`, only what another caller already fetched. */
export function useCategories({ enabled = true } = {}): UseQueryResult<CategoryList, Error> {
  return useQuery({
    queryKey: queryKeys.categories,
    queryFn: listCategories,
    refetchInterval: LIBRARY_INTERVAL_MS,
    enabled,
  })
}

export function useCategoryVideos(id: string): UseQueryResult<CategoryVideo[], Error> {
  return useQuery({
    queryKey: queryKeys.categoryVideos(id),
    queryFn: () => listCategoryVideos(id),
    refetchInterval: LIVE_INTERVAL_MS,
  })
}

/** A video copy's categories with where each comes from; idle until `enabled`. */
export function useVideoCategories(
  videoId: string,
  enabled: boolean,
): UseQueryResult<VideoCategories, Error> {
  return useQuery({
    queryKey: queryKeys.videoCategories(videoId),
    queryFn: () => getVideoCategories(videoId),
    enabled,
  })
}

/**
 * Looks the entered playlist ID or URL up on YouTube. Keyed by the value, so
 * a response never shows for input the field no longer holds.
 */
export function usePlaylistPreview(value: string): UseQueryResult<PlaylistPreview, Error> {
  return useQuery({
    queryKey: queryKeys.playlistPreview(value),
    queryFn: () => previewPlaylist(value),
    enabled: Boolean(value),
    retry: false,
    staleTime: Infinity,
  })
}

/**
 * Looks the entered channel handle or URL up on YouTube. Keyed by the value,
 * so a response never shows for input the field no longer holds.
 */
export function useChannelPreview(value: string): UseQueryResult<ChannelPreview, Error> {
  return useQuery({
    queryKey: queryKeys.channelPreview(value),
    queryFn: () => previewChannel(value),
    enabled: Boolean(value),
    retry: false,
    staleTime: Infinity,
  })
}

export function useChannelVideos(handle: string): UseQueryResult<Video[], Error> {
  return useQuery({
    queryKey: queryKeys.channelVideos(handle),
    queryFn: liveVideos(() => fetchChannelVideos(handle)),
    refetchInterval: LIVE_INTERVAL_MS,
  })
}

export function usePlaylistVideos(id: string): UseQueryResult<Video[], Error> {
  return useQuery({
    queryKey: queryKeys.playlistVideos(id),
    queryFn: liveVideos(() => fetchVideos(id)),
    refetchInterval: LIVE_INTERVAL_MS,
  })
}

export function useRecentVideos(): UseQueryResult<HomeVideos, Error> {
  return useQuery({
    queryKey: queryKeys.recentVideos,
    queryFn: fetchHomeVideos,
    refetchInterval: LIVE_INTERVAL_MS,
  })
}

/**
 * Searches downloaded video titles for `text`, the caller's debounced input.
 * Idle below `VIDEO_SEARCH_MIN_LENGTH` trimmed characters.
 */
export function useVideoSearch(text: string): UseQueryResult<VideoSearchResults, Error> {
  const trimmed = text.trim()
  return useQuery({
    queryKey: queryKeys.videoSearch(trimmed),
    queryFn: () => searchVideos(trimmed),
    enabled: trimmed.length >= VIDEO_SEARCH_MIN_LENGTH,
    retry: false,
    staleTime: 30_000,
  })
}

export function useTasks(): UseQueryResult<Task[], Error> {
  return useQuery({
    queryKey: queryKeys.tasks,
    queryFn: fetchTasks,
    refetchInterval: LIVE_INTERVAL_MS,
  })
}

/** Fetched once per page load: announcements change rarely and a stale one is harmless. */
export function useAnnouncements(): UseQueryResult<Announcement[], Error> {
  return useQuery({
    queryKey: queryKeys.announcements,
    queryFn: fetchAnnouncements,
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    retry: false,
  })
}

/** Fetched once per page load: the running version only changes on a restart. */
export function useVersion(): UseQueryResult<AppVersion, Error> {
  return useQuery({
    queryKey: queryKeys.version,
    queryFn: fetchVersion,
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    retry: false,
  })
}

export function usePreferences(): UseQueryResult<Preferences, Error> {
  return useQuery({
    queryKey: queryKeys.preferences,
    queryFn: fetchPreferences,
  })
}

/** The Plex integration's status, refreshed while it is shown. */
export function usePlexStatus(): UseQueryResult<PlexStatus, Error> {
  return useQuery({
    queryKey: queryKeys.plexStatus,
    queryFn: fetchPlexStatus,
    refetchInterval: PLEX_STATUS_INTERVAL_MS,
  })
}

/** The home hit rate and its supporting measures over the last 8 weeks. */
export function useHomeMetrics(): UseQueryResult<HomeMetrics, Error> {
  return useQuery({ queryKey: queryKeys.homeMetrics, queryFn: () => getHomeMetrics(METRICS_WEEKS) })
}

/** Returns a function that makes a Plex sync due now. */
export function useRequestPlexSync(): (kind: PlexSyncKind) => Promise<void> {
  const queryClient = useQueryClient()
  return useCallback(
    async (kind: PlexSyncKind) => {
      await requestPlexSync(kind)
      await queryClient.invalidateQueries({ queryKey: queryKeys.plexStatus })
    },
    [queryClient],
  )
}

/**
 * The Ollama server at `url` (none while `url` is null), checked once: a
 * failed check isn't retried, the user tests the connection again instead.
 */
export function useOllama(url: string | null): UseQueryResult<OllamaServer, Error> {
  return useQuery({
    queryKey: queryKeys.ollama(url ?? ''),
    queryFn: () => fetchOllama(url ?? ''),
    enabled: url !== null,
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    retry: false,
  })
}

/**
 * Returns a function that checks the Ollama server at `url` now, keeping the
 * answer as that URL's `useOllama` data.
 */
export function useCheckOllama(): (url: string) => Promise<OllamaServer> {
  const queryClient = useQueryClient()
  return useCallback(
    async (url: string) => {
      const server = await fetchOllama(url)
      queryClient.setQueryData(queryKeys.ollama(url), server)
      return server
    },
    [queryClient],
  )
}

/** Whether category UI shows, as decided by `categoriesShown`. */
export function useCategoriesShown(): boolean {
  const { data, isError } = usePreferences()
  return categoriesShown(data, isError)
}

/** Whether AI is on, per the preferences. */
export function useAiEnabled(): boolean {
  return aiEnabled(usePreferences().data)
}

/** Whether sources can have their videos summarized, per the preferences. */
export function useSummariesAvailable(): boolean {
  return summariesAvailable(usePreferences().data)
}

/** Whether sources can have their videos categorized, per the preferences. */
export function useCategorizationAvailable(): boolean {
  return categorizationAvailable(usePreferences().data)
}

/**
 * Returns a function that saves the preferences in `patch`, then shows the
 * saved ones everywhere and refetches the home videos, whose sections follow
 * them, and the library with its video lists, whose summaries do. Resolves
 * with every preference as saved.
 */
export function useSavePreferences(): (patch: PreferencesPatch) => Promise<Preferences> {
  const queryClient = useQueryClient()
  return useCallback(
    async (patch: PreferencesPatch) => {
      const saved = await patchPreferences(patch)
      queryClient.setQueryData(queryKeys.preferences, saved)
      // Refetched even while they aren't shown, so going back to one doesn't
      // first show sections or summaries from before the change.
      await Promise.all(
        [
          queryKeys.recentVideos,
          queryKeys.channels,
          queryKeys.playlists,
          queryKeys.categories,
        ].map((queryKey) => queryClient.invalidateQueries({ queryKey, refetchType: 'all' })),
      )
      return saved
    },
    [queryClient],
  )
}

/**
 * Returns a function that saves the theme, then shows the saved preferences
 * everywhere. Unlike `useSavePreferences`, home videos aren't refetched: the
 * theme doesn't change them.
 */
export function useSaveTheme(): (theme: Preferences['theme']) => Promise<void> {
  const queryClient = useQueryClient()
  return useCallback(
    async (theme: Preferences['theme']) => {
      const saved = await patchPreferences({ theme })
      queryClient.setQueryData(queryKeys.preferences, saved)
    },
    [queryClient],
  )
}

/**
 * Returns a function that refetches the channel, playlist and category lists
 * (and, by prefix, their video lists) after an action that changed them.
 */
export function useInvalidateLibrary(): () => Promise<unknown> {
  const queryClient = useQueryClient()
  return useCallback(
    () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.channels }),
        queryClient.invalidateQueries({ queryKey: queryKeys.playlists }),
        queryClient.invalidateQueries({ queryKey: queryKeys.categories }),
      ]),
    [queryClient],
  )
}

/** Returns a function that refetches the task list, e.g. after a sync run on demand. */
export function useInvalidateTasks(): () => Promise<unknown> {
  const queryClient = useQueryClient()
  return useCallback(
    () => queryClient.invalidateQueries({ queryKey: queryKeys.tasks }),
    [queryClient],
  )
}

/**
 * Returns a function that wraps an async action so the channel and playlist
 * lists refetch once it succeeds.
 */
export function useLibraryAction() {
  const invalidateLibrary = useInvalidateLibrary()
  return useCallback(
    <Args extends unknown[]>(action: (...args: Args) => Promise<unknown>) =>
      async (...args: Args) => {
        await action(...args)
        invalidateLibrary()
      },
    [invalidateLibrary],
  )
}

/**
 * Returns a function that marks a video watched, then refetches the channel
 * and playlist lists (and their video lists) and the home videos.
 */
export function useMarkVideoWatched(): (videoId: string) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (videoId: string) => {
      await markVideoWatched(videoId)
      await invalidateLibraryAndHome()
    },
    [invalidateLibraryAndHome],
  )
}

/**
 * Returns a function that marks every downloaded video of a category watched,
 * then refetches the library (category videos included) and the home videos.
 */
export function useMarkCategoryWatched(): (id: string) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (id: string) => {
      await markCategoryWatched(id)
      await invalidateLibraryAndHome()
    },
    [invalidateLibraryAndHome],
  )
}

/**
 * Returns a function that sets whether a playlist is excluded from home, then
 * refetches the channel and playlist lists and the home videos.
 */
export function useSetPlaylistExcludedFromHome(): (id: string, excluded: boolean) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (id: string, excluded: boolean) => {
      await updatePlaylist(id, { exclude_from_home: excluded })
      await invalidateLibraryAndHome()
    },
    [invalidateLibraryAndHome],
  )
}

/** Sets whether a playlist's unwatched count is hidden, then refetches the library. */
export function useSetPlaylistUnwatchedCountHidden(): (id: string, hidden: boolean) => Promise<void> {
  const invalidateLibrary = useInvalidateLibrary()
  return useCallback(
    async (id: string, hidden: boolean) => {
      await updatePlaylist(id, { hide_unwatched_count: hidden })
      await invalidateLibrary()
    },
    [invalidateLibrary],
  )
}

/**
 * Returns a function that changes a channel's settings, then refetches the
 * channel and playlist lists.
 */
export function useUpdateChannelSettings(): (
  handle: string,
  changes: UpdateChannelRequest,
) => Promise<void> {
  const invalidateLibrary = useInvalidateLibrary()
  return useCallback(
    async (handle: string, changes: UpdateChannelRequest) => {
      await updateChannel(handle, changes)
      await invalidateLibrary()
    },
    [invalidateLibrary],
  )
}

/**
 * Returns a function that changes a playlist's settings, then refetches the
 * channel and playlist lists.
 */
export function useUpdatePlaylistSettings(): (
  id: string,
  changes: UpdatePlaylistRequest,
) => Promise<void> {
  const invalidateLibrary = useInvalidateLibrary()
  return useCallback(
    async (id: string, changes: UpdatePlaylistRequest) => {
      await updatePlaylist(id, changes)
      await invalidateLibrary()
    },
    [invalidateLibrary],
  )
}

/**
 * Returns a function that sets a video copy's category by hand, showing the
 * categories it responds with, then refetches the library and the home videos.
 */
export function useSetVideoCategory(): (
  videoId: string,
  categoryId: string,
  belongs: boolean,
) => Promise<void> {
  const queryClient = useQueryClient()
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (videoId: string, categoryId: string, belongs: boolean) => {
      const categories = await setVideoCategory(videoId, categoryId, belongs)
      queryClient.setQueryData(queryKeys.videoCategories(videoId), categories)
      await invalidateLibraryAndHome()
    },
    [queryClient, invalidateLibraryAndHome],
  )
}

/**
 * Returns a function that deletes a video copy's AI verdicts, then refetches
 * its categories, the library and the home videos.
 */
export function useRerunVideoAi(): (videoId: string) => Promise<void> {
  const queryClient = useQueryClient()
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (videoId: string) => {
      await deleteVideoAiVerdicts(videoId)
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: queryKeys.videoCategories(videoId) }),
        invalidateLibraryAndHome(),
      ])
    },
    [queryClient, invalidateLibraryAndHome],
  )
}

/**
 * Returns a function that retries a video's retrying and failed steps, then
 * refetches the library (its video lists included) and the home videos.
 */
export function useRetryVideo(): (videoId: string) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (videoId: string) => {
      await retryVideo(videoId)
      await invalidateLibraryAndHome()
    },
    [invalidateLibraryAndHome],
  )
}

/**
 * Returns a function that discards a video, then refetches the library (its
 * video lists included), the home videos and the tasks.
 */
export function useDiscardVideo(): (videoId: string) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  const invalidateTasks = useInvalidateTasks()
  return useCallback(
    async (videoId: string) => {
      await discardVideo(videoId)
      await Promise.all([invalidateLibraryAndHome(), invalidateTasks()])
    },
    [invalidateLibraryAndHome, invalidateTasks],
  )
}

export function useFavoriteVideos(): UseQueryResult<CategoryVideo[], Error> {
  return useQuery({
    queryKey: queryKeys.favoriteVideos,
    queryFn: fetchFavoriteVideos,
    refetchInterval: LIVE_INTERVAL_MS,
  })
}

/**
 * Returns a function that favorites (`favorite`) or unfavorites a video, then
 * refetches the library (its video lists included), the home videos and the
 * favorites.
 */
export function useSetVideoFavorite(): (videoId: string, favorite: boolean) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  const queryClient = useQueryClient()
  return useCallback(
    async (videoId: string, favorite: boolean) => {
      await (favorite ? favoriteVideo(videoId) : unfavoriteVideo(videoId))
      await Promise.all([
        invalidateLibraryAndHome(),
        queryClient.invalidateQueries({ queryKey: queryKeys.favoriteVideos }),
      ])
    },
    [invalidateLibraryAndHome, queryClient],
  )
}

/** A channel or playlist whose discarded videos are restored. */
export interface DiscardedVideosSource {
  kind: 'channel' | 'playlist'
  id: string
}

/**
 * Returns a function that restores a channel's or playlist's discarded
 * videos, then refetches the library (its video lists included) and the
 * home videos.
 */
export function useRestoreDiscardedVideos(): (source: DiscardedVideosSource) => Promise<void> {
  const invalidateLibraryAndHome = useInvalidateLibraryAndHome()
  return useCallback(
    async (source: DiscardedVideosSource) => {
      await (source.kind === 'channel'
        ? restoreDiscardedChannelVideos(source.id)
        : restoreDiscardedPlaylistVideos(source.id))
      await invalidateLibraryAndHome()
    },
    [invalidateLibraryAndHome],
  )
}

/** Refetches the channel and playlist lists (and their video lists) and the home videos. */
function useInvalidateLibraryAndHome(): () => Promise<unknown> {
  const queryClient = useQueryClient()
  const invalidateLibrary = useInvalidateLibrary()
  return useCallback(
    () =>
      Promise.all([
        invalidateLibrary(),
        queryClient.invalidateQueries({ queryKey: queryKeys.recentVideos }),
      ]),
    [queryClient, invalidateLibrary],
  )
}

/**
 * Returns a function that deletes a channel or playlist (`remove`), given its
 * video list's key. The list stops polling while the delete is in flight and
 * is dropped once no page shows it, so a page still open on the source never
 * asks the server for it after it's gone. A failed delete leaves it polling.
 */
export function useDeleteSource(): (
  videosKey: QueryKey,
  remove: () => Promise<unknown>,
) => Promise<void> {
  const queryClient = useQueryClient()
  return useCallback(
    async (videosKey: QueryKey, remove: () => Promise<unknown>) => {
      const deleting = videoListsBeingDeleted(queryClient)
      const hash = hashKey(videosKey)
      deleting.add(hash)
      try {
        await queryClient.cancelQueries({ queryKey: videosKey, exact: true })
        await remove()
      } catch (error) {
        deleting.delete(hash)
        throw error
      }
      whenUnobserved(queryClient, videosKey, () => {
        queryClient.removeQueries({ queryKey: videosKey, exact: true })
        deleting.delete(hash)
      })
    },
    [queryClient],
  )
}

// The video lists of the sources being deleted, per client (see
// `useDeleteSource`).
const beingDeleted = new WeakMap<QueryClient, Set<string>>()

function videoListsBeingDeleted(client: QueryClient): Set<string> {
  let hashes = beingDeleted.get(client)
  if (!hashes) {
    hashes = new Set()
    beingDeleted.set(client, hashes)
  }
  return hashes
}

/** A video list's query function: it keeps what it has while its source is being deleted. */
function liveVideos(
  fetch: () => Promise<Video[]>,
): (context: QueryFunctionContext) => Promise<Video[]> {
  return ({ client, queryKey }) =>
    videoListsBeingDeleted(client).has(hashKey(queryKey))
      ? Promise.resolve(client.getQueryData<Video[]>(queryKey) ?? [])
      : fetch()
}

/** Runs `then` once no observer (a mounted page) is subscribed to the query. */
function whenUnobserved(client: QueryClient, queryKey: QueryKey, then: () => void): void {
  const cache = client.getQueryCache()
  const query = cache.find({ queryKey, exact: true })
  if (!query || query.getObserversCount() === 0) {
    then()
    return
  }
  const unsubscribe = cache.subscribe((event) => {
    if (event.query === query && event.type === 'observerRemoved' && query.getObserversCount() === 0) {
      unsubscribe()
      then()
    }
  })
}

/**
 * Anthropic's models (none while `enabled` is false), checked once: a failed
 * check isn't retried, the user tests the connection again instead.
 */
export function useAnthropic(enabled: boolean): UseQueryResult<AnthropicServer, Error> {
  return useQuery({
    queryKey: queryKeys.anthropic,
    queryFn: fetchAnthropic,
    enabled,
    staleTime: Infinity,
    refetchOnWindowFocus: false,
    retry: false,
  })
}

/**
 * Returns a function that checks Anthropic now, keeping the answer as
 * `useAnthropic`'s data.
 */
export function useCheckAnthropic(): () => Promise<AnthropicServer> {
  const queryClient = useQueryClient()
  return useCallback(async () => {
    const server = await fetchAnthropic()
    queryClient.setQueryData(queryKeys.anthropic, server)
    return server
  }, [queryClient])
}
