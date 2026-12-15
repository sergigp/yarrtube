import { afterEach, describe, expect, it, vi } from 'vitest'
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Route, Routes } from 'react-router-dom'
import { ChannelDetail } from './ChannelDetail'
import type { VideoQuality } from '@/api/types'
import { queryKeys } from '@/api/queries'
import {
  aChannel,
  aVideo,
  heldUntilReleased,
  aPreferences,
  mockApi,
  renderWithProviders,
  spyOnPlay,
  type Routes as ApiRoutes,
} from '@/test/helpers'
import { channelPath } from '@/lib/sourcePath'
import { CODELYTV_CHANNEL_ID, CONFETTI_DURATION_MS } from '@/lib/confetti'
import { preferReducedMotion } from '@/test/viewport'

function renderChannel(routes: ApiRoutes, route: string) {
  const fetchMock = mockApi({
    'GET /api/preferences': aPreferences({ categories_enabled: false }),
    ...routes,
  })
  const { queryClient } = renderWithProviders(
    <Routes>
      <Route path="/channels/:id" element={<ChannelDetail />} />
      <Route path="/" element={<p>home page</p>} />
    </Routes>,
    { route },
  )
  return { fetchMock, queryClient }
}

/** The JSON bodies the page sent with `method` to `path`, in order. */
function sentBodies(fetchMock: ReturnType<typeof mockApi>, method: string, path: string) {
  return fetchMock.mock.calls
    .filter(([url, init]) => url === path && (init as RequestInit | undefined)?.method === method)
    .map(([, init]) => JSON.parse(((init as RequestInit).body as string | undefined) ?? 'null'))
}

/** The channel page of two videos, accepting plays and progress. */
function renderPlayback() {
  return renderChannel(
    {
      'GET /api/channels': [aChannel({ id: 'chan' })],
      'GET /api/channels/chan/videos': [
        aVideo({ id: 'first', title: 'First Video' }),
        aVideo({ id: 'second', title: 'Second Video' }),
      ],
      'POST /api/videos/first/plays': { id: 1 },
      'POST /api/videos/second/plays': { id: 2 },
      'POST /api/videos/first/progress': { watched: false },
      'POST /api/videos/second/progress': { watched: false },
    },
    '/channels/chan',
  )
}

/** Starts playing whatever the player holds. */
async function startPlayback(): Promise<HTMLVideoElement> {
  const video = await waitFor(() => {
    const element = document.querySelector('video')
    expect(element).not.toBeNull()
    return element as HTMLVideoElement
  })
  act(() => {
    video.dispatchEvent(new Event('play'))
  })
  return video
}

describe('ChannelDetail', () => {
  it('records a play from the channel page when playback starts', async () => {
    const { fetchMock } = renderPlayback()

    await startPlayback()

    expect(sentBodies(fetchMock, 'POST', '/api/videos/first/plays')).toEqual([{ origin: 'channel' }])
  })

  it('records a play from the queue when another video is picked', async () => {
    const { fetchMock } = renderPlayback()
    const user = userEvent.setup()
    await startPlayback()

    await user.click(screen.getByRole('button', { name: /^(?!Actions for).*Second Video/ }))
    await startPlayback()

    await waitFor(() =>
      expect(sentBodies(fetchMock, 'POST', '/api/videos/second/plays')).toEqual([
        { origin: 'queue' },
      ]),
    )
  })

  it('records one play across pause and resume', async () => {
    const { fetchMock } = renderPlayback()

    const video = await startPlayback()
    act(() => {
      video.dispatchEvent(new Event('pause'))
      video.dispatchEvent(new Event('play'))
    })

    expect(sentBodies(fetchMock, 'POST', '/api/videos/first/plays')).toHaveLength(1)
  })

  it('shows the channel header with a video summary', async () => {
    const channel = aChannel({ id: 'chan', name: 'The Channel', unwatched_count: 1 })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [aVideo(), aVideo()],
      },
      '/channels/chan',
    )

    expect(await screen.findByRole('heading', { name: 'The Channel' })).toBeInTheDocument()
    expect(await screen.findByText('Channel · 2 videos · 1 unwatched')).toBeInTheDocument()
  })

  it('plays next the newest downloaded video, skipping one still downloading', async () => {
    renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan' })],
        'GET /api/channels/chan/videos': [
          aVideo({
            id: 'downloading',
            published_at: '2026-03-01T00:00:00Z',
            status: 'IN_PROGRESS',
            filename: null,
          }),
          aVideo({ id: 'ready', published_at: '2026-02-01T00:00:00Z' }),
        ],
      },
      '/channels/chan?video=downloading',
    )

    expect(await screen.findByRole('link', { name: /^Play next/ })).toHaveAttribute(
      'href',
      '/channels/chan?video=ready',
    )
  })

  it('plays next the newest video not watched yet, unless it is already playing', async () => {
    renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan' })],
        'GET /api/channels/chan/videos': [
          aVideo({ id: 'newest', published_at: '2026-03-01T00:00:00Z', watched: true }),
          aVideo({ id: 'newer', title: 'Newer', published_at: '2026-02-01T00:00:00Z' }),
          aVideo({ id: 'old', published_at: '2026-01-01T00:00:00Z' }),
        ],
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    const playNext = await screen.findByRole('link', { name: /^Play next/ })
    expect(playNext).toHaveAttribute('href', '/channels/chan?video=newer')
    await user.click(playNext)

    expect(await screen.findByRole('heading', { name: 'Newer' })).toBeInTheDocument()
    expect(screen.queryByRole('link', { name: /^Play next/ })).not.toBeInTheDocument()
  })

  it.each([
    ['a non-Latin handle', '@НаучныйСон'],
    ['a handle holding a literal %', '@%D0%9D'],
  ])('opens a channel with %s from its link', async (_, id) => {
    const channel = aChannel({ id, name: 'Научный Сон' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        [`GET /api/channels/${encodeURIComponent(id)}/videos`]: [aVideo()],
      },
      channelPath(id),
    )

    expect(await screen.findByRole('heading', { name: 'Научный Сон' })).toBeInTheDocument()
    expect(screen.queryByText('Channel not found.')).not.toBeInTheDocument()
  })

  it('plays the first video by default without autoplay', async () => {
    const play = spyOnPlay()
    const channel = aChannel({ id: 'chan' })
    const first = aVideo({ title: 'First Video', filename: 'first.mp4' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [first, aVideo({ title: 'Second Video' })],
      },
      '/channels/chan',
    )

    await screen.findByRole('heading', { name: 'First Video' })
    const video = document.querySelector('video')
    expect(video).not.toBeNull()
    expect(video?.getAttribute('src')).toBe(`/media/${channel.path}/first.mp4`)
    expect(play).not.toHaveBeenCalled()
  })

  it('autoplays a deep-linked video', async () => {
    const play = spyOnPlay()
    const channel = aChannel({ id: 'chan' })
    const linked = aVideo({ id: 'linked', title: 'Linked Video', filename: 'linked.mp4' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [aVideo({ title: 'First Video' }), linked],
      },
      '/channels/chan?video=linked',
    )

    await screen.findByRole('heading', { name: 'Linked Video' })
    const video = document.querySelector('video')
    expect(video?.getAttribute('src')).toBe(`/media/${channel.path}/linked.mp4`)
    await waitFor(() => expect(play.mock.contexts).toContain(video))
  })

  it('switches the player when a video is picked from the list', async () => {
    const channel = aChannel({ id: 'chan' })
    const second = aVideo({ title: 'Second Video', filename: 'second.mp4' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [aVideo({ title: 'First Video' }), second],
      },
      '/channels/chan',
    )

    await userEvent
      .setup()
      .click(await screen.findByRole('button', { name: '2:00 Second Video' }))

    await waitFor(() =>
      expect(document.querySelector('video')?.getAttribute('src')).toBe(
        `/media/${channel.path}/second.mp4`,
      ),
    )
  })

  it("opening a row's menu does not change the selected video", async () => {
    const channel = aChannel({ id: 'chan' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [
          aVideo({ title: 'First Video' }),
          aVideo({ title: 'Second Video' }),
        ],
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'Actions for Second Video' }))

    expect(await screen.findByRole('menuitem', { name: 'Mark as watched' })).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'First Video' })).toBeInTheDocument()
  })

  it('marking a row watched shows its tick', async () => {
    const channel = aChannel({ id: 'chan' })
    const first = aVideo({ title: 'First Video' })
    const second = aVideo({ id: 'second', title: 'Second Video' })
    let marked = false
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': () => [first, { ...second, watched: marked }],
        'POST /api/videos/second/watched': () => {
          marked = true
          return null
        },
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'Actions for Second Video' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Mark as watched' }))

    // The row's tick comes first in its select button's accessible name.
    expect(
      await screen.findByRole('button', { name: /^Watched.*Second Video$/ }),
    ).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'First Video' })).toBeInTheDocument()
  })

  it('shows progress and time left on an in-progress row', async () => {
    const channel = aChannel({ id: 'chan' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [
          aVideo({ title: 'Fresh Video', duration_seconds: 120 }),
          aVideo({ title: 'Started Video', position_seconds: 120, duration_seconds: 600 }),
        ],
      },
      '/channels/chan',
    )

    // Each row's select button, not its "Actions for …" menu button.
    const started = await screen.findByRole('button', { name: /^(?!Actions for).*Started Video$/ })
    expect(within(started).getByRole('progressbar', { name: 'Watch progress' })).toHaveAttribute(
      'aria-valuenow',
      '20',
    )
    expect(within(started).getByText('8m left')).toBeInTheDocument()
    const fresh = screen.getByRole('button', { name: /^(?!Actions for).*Fresh Video$/ })
    expect(within(fresh).queryByRole('progressbar')).not.toBeInTheDocument()
    expect(within(fresh).getByText('2:00')).toBeInTheDocument()
  })

  it('shows the menu on every row, the selected one included', async () => {
    const channel = aChannel({ id: 'chan' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [
          aVideo({ title: 'First Video' }),
          aVideo({ title: 'Second Video' }),
        ],
      },
      '/channels/chan',
    )

    const list = await screen.findByRole('list')
    expect(within(list).getByRole('button', { name: 'Actions for First Video' })).toBeInTheDocument()
    expect(within(list).getByRole('button', { name: 'Actions for Second Video' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Mark watched' })).toBeInTheDocument()
  })

  it('explains when the selected video is not downloaded yet', async () => {
    const channel = aChannel({ id: 'chan' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [
          aVideo({ title: 'Pending Video', status: 'PENDING', filename: null }),
        ],
      },
      '/channels/chan',
    )

    expect(await screen.findByText('This video has not been downloaded yet.')).toBeInTheDocument()
    expect(document.querySelector('video')).toBeNull()
  })

  it('reports an unknown channel', async () => {
    renderChannel(
      {
        'GET /api/channels': [],
        'GET /api/channels/missing/videos': [],
      },
      '/channels/missing',
    )

    expect(await screen.findByText('Channel not found.')).toBeInTheDocument()
  })

  it('deletes the channel after confirmation and navigates home', async () => {
    const channel = aChannel({ id: 'chan', name: 'The Channel' })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': [],
        'DELETE /api/channels/chan': null,
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Delete' }))
    const dialog = await screen.findByRole('dialog')
    expect(within(dialog).getByText('Delete "The Channel"?')).toBeInTheDocument()
    await user.click(within(dialog).getByRole('button', { name: 'Delete' }))

    expect(await screen.findByText('home page')).toBeInTheDocument()
  })

  it("doesn't ask for its videos while it's being deleted", async () => {
    const videos = vi.fn(() => [])
    const remove = heldUntilReleased()
    const { queryClient } = renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan', name: 'The Channel' })],
        'GET /api/channels/chan/videos': videos,
        'DELETE /api/channels/chan': remove.route,
      },
      '/channels/chan',
    )
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Delete' }))
    await user.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Delete' }))
    await waitFor(() => expect(remove.route).toHaveBeenCalledOnce())

    // A poll lands while the delete is in flight.
    await queryClient.refetchQueries({ queryKey: queryKeys.channelVideos('chan') })
    remove.release()

    expect(await screen.findByText('home page')).toBeInTheDocument()
    expect(videos).toHaveBeenCalledOnce()
  })

  it("restores the channel's discarded videos after confirming", async () => {
    const channel = aChannel({ id: 'chan', name: 'The Channel' })
    let stored: ReturnType<typeof aVideo>[] = []
    const restore = vi.fn(() => {
      stored = [aVideo({ title: 'Restored Video', status: 'PENDING', filename: null })]
      return null
    })
    renderChannel(
      {
        'GET /api/channels': [channel],
        'GET /api/channels/chan/videos': () => stored,
        'POST /api/channels/chan/discarded/restore': restore,
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Restore discarded videos' }))
    const dialog = await screen.findByRole('dialog', {
      name: 'Restore discarded videos of "The Channel"?',
    })
    expect(dialog).toHaveTextContent(
      "Discarded videos still in this playlist, or among this channel's most recent uploads, will be downloaded again.",
    )
    await user.click(within(dialog).getByRole('button', { name: 'Restore' }))

    expect(restore).toHaveBeenCalledOnce()
    expect(
      await screen.findByRole('button', { name: /^(?!Actions).*Restored Video/ }),
    ).toBeInTheDocument()
  })

  it('tells the user when restoring fails', async () => {
    const alert = vi.spyOn(window, 'alert').mockImplementation(() => {})
    renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan', name: 'The Channel' })],
        'GET /api/channels/chan/videos': [],
        'POST /api/channels/chan/discarded/restore': { status: 500, error: 'database is locked' },
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Restore discarded videos' }))
    const dialog = await screen.findByRole('dialog', {
      name: 'Restore discarded videos of "The Channel"?',
    })
    await user.click(within(dialog).getByRole('button', { name: 'Restore' }))

    await waitFor(() =>
      expect(alert).toHaveBeenCalledWith(
        'Failed to restore the discarded videos of "The Channel": database is locked',
      ),
    )
    expect(dialog).not.toBeInTheDocument()
  })

  it('a channel page header menu offers no unwatched count item', async () => {
    renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan', name: 'The Channel', unwatched_count: 2 })],
        'GET /api/channels/chan/videos': [],
      },
      '/channels/chan',
    )

    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))

    expect(
      (await screen.findAllByRole('menuitem')).map((item) => item.textContent),
    ).toEqual([
      'Sync',
      'Open channel on YouTube',
      'Mark all watched',
      'Edit settings',
      'Restore discarded videos',
      'Delete',
    ])
  })

  it('offers Clear AI categories for a channel with categorization on and summaries off', async () => {
    renderChannel(
      {
        'GET /api/preferences': aPreferences({
          ai_enabled: true,
          summaries_enabled: true,
          categorization_enabled: true,
        }),
        'GET /api/channels': [
          aChannel({
            id: 'chan',
            name: 'The Channel',
            summaries_enabled: false,
            categorization_enabled: true,
          }),
        ],
        'GET /api/channels/chan/videos': [],
      },
      '/channels/chan',
    )

    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))

    expect(await screen.findByRole('menuitem', { name: 'Clear AI categories' })).toBeInTheDocument()
    expect(
      screen.queryByRole('menuitem', { name: 'Re-run AI categorization' }),
    ).not.toBeInTheDocument()
  })

  it('marks the channel watched from its page header menu', async () => {
    const first = aVideo({ title: 'First Video' })
    const second = aVideo({ title: 'Second Video' })
    let marked = false
    renderChannel(
      {
        'GET /api/channels': () => [
          aChannel({ id: 'chan', name: 'The Channel', unwatched_count: marked ? 0 : 2 }),
        ],
        'GET /api/channels/chan/videos': () => [
          { ...first, watched: marked },
          { ...second, watched: marked },
        ],
        'POST /api/channels/chan/watched': () => {
          marked = true
          return null
        },
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    expect(await screen.findByText('Channel · 2 videos · 2 unwatched')).toBeInTheDocument()
    await user.click(screen.getByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Mark all watched' }))
    await user.click(
      within(await screen.findByRole('dialog')).getByRole('button', { name: 'Mark watched' }),
    )

    expect(await screen.findByText('Channel · 2 videos')).toBeInTheDocument()
    expect(
      await screen.findByRole('button', { name: /^Watched.*Second Video$/ }),
    ).toBeInTheDocument()
  })

  it("edits the channel's settings from its page header menu", async () => {
    let quality: VideoQuality = 'high'
    const { fetchMock } = renderChannel(
      {
        'GET /api/channels': () => [
          aChannel({ id: 'chan', name: 'The Channel', quality, video_limit: 5 }),
        ],
        'GET /api/channels/chan/videos': [aVideo()],
        'PATCH /api/channels/chan': () => {
          quality = 'low'
          return aChannel({ id: 'chan', quality: 'low', video_limit: 5 })
        },
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Edit settings' }))
    const dialog = await screen.findByRole('dialog', { name: 'Edit The Channel settings' })
    await user.click(within(dialog).getByRole('combobox', { name: /Video quality/ }))
    await user.click(await screen.findByRole('option', { name: 'Low' }))
    await user.click(within(dialog).getByRole('button', { name: 'Save' }))

    await waitFor(() => expect(dialog).not.toBeInTheDocument())
    expect(sentBodies(fetchMock, 'PATCH', '/api/channels/chan')).toEqual([{ quality: 'low' }])
    expect(sentBodies(fetchMock, 'POST', '/api/channels/chan/reconcile')).toEqual([])

    await user.click(screen.getByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Edit settings' }))
    expect(
      within(await screen.findByRole('dialog', { name: 'Edit The Channel settings' })).getByRole('combobox', {
        name: /Video quality/,
      }),
    ).toHaveTextContent('Low')
  })

  it('syncs the channel after its video limit changes', async () => {
    const { fetchMock } = renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan', name: 'The Channel', video_limit: 5 })],
        'GET /api/channels/chan/videos': [aVideo()],
        'PATCH /api/channels/chan': aChannel({ id: 'chan', video_limit: 20 }),
        'POST /api/channels/chan/reconcile': null,
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Edit settings' }))
    const dialog = await screen.findByRole('dialog', { name: 'Edit The Channel settings' })
    const limit = within(dialog).getByLabelText('Video limit')
    await user.clear(limit)
    await user.type(limit, '20')
    await user.click(within(dialog).getByRole('button', { name: 'Save' }))

    await waitFor(() =>
      expect(sentBodies(fetchMock, 'POST', '/api/channels/chan/reconcile')).toHaveLength(1),
    )
    expect(sentBodies(fetchMock, 'PATCH', '/api/channels/chan')).toEqual([{ video_limit: 20 }])
    expect(dialog).not.toBeInTheDocument()
  })

  it('alerts when the sync after saving fails', async () => {
    const alert = vi.spyOn(window, 'alert').mockImplementation(() => {})
    const { fetchMock } = renderChannel(
      {
        'GET /api/channels': [aChannel({ id: 'chan', name: 'The Channel', video_limit: 5 })],
        'GET /api/channels/chan/videos': [aVideo()],
        'PATCH /api/channels/chan': aChannel({ id: 'chan', video_limit: 20 }),
        'POST /api/channels/chan/reconcile': { status: 502, error: 'yt-dlp failed' },
      },
      '/channels/chan',
    )
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'More actions for The Channel' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Edit settings' }))
    const dialog = await screen.findByRole('dialog', { name: 'Edit The Channel settings' })
    const limit = within(dialog).getByLabelText('Video limit')
    await user.clear(limit)
    await user.type(limit, '20')
    await user.click(within(dialog).getByRole('button', { name: 'Save' }))

    await waitFor(() =>
      expect(alert).toHaveBeenCalledWith(
        'Saved the settings of "The Channel", but failed to sync it: yt-dlp failed',
      ),
    )
    expect(sentBodies(fetchMock, 'PATCH', '/api/channels/chan')).toEqual([{ video_limit: 20 }])
    expect(dialog).not.toBeInTheDocument()
  })

  it('keeps the player when refreshing the channel list fails after it loaded', async () => {
    const channel = aChannel({ id: 'chan', name: 'The Channel' })
    let channelLoads = 0
    const { queryClient } = renderChannel(
      {
        'GET /api/channels': () => {
          channelLoads += 1
          return channelLoads === 1 ? [channel] : { status: 500, error: 'database is locked' }
        },
        'GET /api/channels/chan/videos': [aVideo({ title: 'First Video', filename: 'first.mp4' })],
      },
      '/channels/chan',
    )
    await screen.findByRole('heading', { name: 'First Video' })
    const player = document.querySelector('video')

    await queryClient.refetchQueries({ queryKey: ['channels'], exact: true })

    await waitFor(() => expect(channelLoads).toBe(2))
    expect(screen.queryByText(/Failed to load channel/)).not.toBeInTheDocument()
    expect(document.querySelector('video')).toBe(player)
  })
})

describe('ChannelDetail confetti', () => {
  const codelytv = () => aChannel({ id: '@codely', name: 'Codely', youtube_channel_id: CODELYTV_CHANNEL_ID })

  function renderCodelytv() {
    return renderChannel(
      { 'GET /api/channels': [codelytv()], 'GET /api/channels/@codely/videos': [] },
      '/channels/@codely',
    )
  }

  it('plays confetti when the CodelyTV channel page opens', async () => {
    renderCodelytv()

    expect(await screen.findByRole('heading', { name: 'Codely' })).toBeInTheDocument()
    const confetti = screen.getByLabelText('Confetti')
    expect(confetti).toHaveAttribute('aria-hidden', 'true')
    expect(screen.queryByRole('img', { name: 'Confetti' })).not.toBeInTheDocument()
  })

  it("shows no confetti on another channel's page", async () => {
    renderChannel(
      {
        'GET /api/channels': [
          aChannel({ id: '@codelytv', name: 'CodelyTV', youtube_channel_id: 'UCsomeoneelse000000000' }),
        ],
        'GET /api/channels/@codelytv/videos': [],
      },
      '/channels/@codelytv',
    )

    expect(await screen.findByRole('heading', { name: 'CodelyTV' })).toBeInTheDocument()
    expect(screen.queryByLabelText('Confetti')).not.toBeInTheDocument()
  })

  describe('with reduced motion preferred', () => {
    preferReducedMotion()

    it('shows no confetti if reduced motion is preferred', async () => {
      renderCodelytv()

      expect(await screen.findByRole('heading', { name: 'Codely' })).toBeInTheDocument()
      expect(screen.queryByLabelText('Confetti')).not.toBeInTheDocument()
    })
  })

  describe('over time', () => {
    afterEach(() => {
      vi.useRealTimers()
    })

    it('ends the confetti by itself', async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true })
      renderCodelytv()
      expect(await screen.findByLabelText('Confetti')).toBeInTheDocument()

      act(() => {
        vi.advanceTimersByTime(CONFETTI_DURATION_MS)
      })

      expect(screen.queryByLabelText('Confetti')).not.toBeInTheDocument()
      expect(screen.getByRole('heading', { name: 'Codely' })).toBeInTheDocument()
    })

    it('keeps the confetti on until it has played', async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true })
      renderCodelytv()
      expect(await screen.findByLabelText('Confetti')).toBeInTheDocument()

      act(() => {
        vi.advanceTimersByTime(CONFETTI_DURATION_MS - 100)
      })

      expect(screen.getByLabelText('Confetti')).toBeInTheDocument()
    })
  })
})
