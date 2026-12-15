import { describe, expect, it } from 'vitest'
import type { NewForYouReason } from '@/api/types'
import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { AppShell } from './App'
import { ANNOUNCEMENTS_URL } from '@/api/client'
import { queryKeys } from '@/api/queries'
import { formatDateTime } from '@/lib/formatDateTime'
import { CODELYTV_CHANNEL_ID } from '@/lib/confetti'
import {
  aCategoryList,
  aChannel,
  aNewForYouVideo,
  aVideo,
  aPreferences,
  aVersion,
  mockApi,
  pendingForever,
  renderWithProviders,
  type Routes,
} from '@/test/helpers'

function renderShell({
  route = '/',
  version = pendingForever(),
  preferences = aPreferences(),
}: { route?: string; version?: Routes[string]; preferences?: Routes[string] } = {}) {
  mockApi({
    'GET /api/channels': [],
    'GET /api/playlists': [],
    'GET /api/categories': aCategoryList(),
    'GET /api/videos/home': pendingForever(),
    'GET /api/tasks': pendingForever(),
    'GET /api/version': version,
    'GET /api/preferences': preferences,
    [`GET ${ANNOUNCEMENTS_URL}`]: [],
  })
  return renderWithProviders(<AppShell />, { route })
}

/** The app on a home whose first "New for you" card is a video of channel "chan". */
function renderLibrary(reason: NewForYouReason = { kind: 'fresh_from_followed' }) {
  const channel = aChannel({ id: 'chan' })
  const card = aNewForYouVideo({
    id: 'v1',
    title: 'Rook Endgames',
    reason,
    source: { kind: 'channel', id: 'chan', name: 'Chan', path: 'chan', avatar_filename: null },
  })
  const fetchMock = mockApi({
    'GET /api/channels': [channel],
    'GET /api/playlists': [],
    'GET /api/categories': aCategoryList(),
    'GET /api/tasks': pendingForever(),
    'GET /api/version': pendingForever(),
    'GET /api/preferences': aPreferences({ categories_enabled: false }),
    [`GET ${ANNOUNCEMENTS_URL}`]: [],
    'GET /api/videos/home': {
      new_for_you: [card],
      listen: [],
      focus: [],
      continue_watching: [],
      categories: [],
      quick_watches: [],
      latest: [],
    },
    'GET /api/videos/search?q=rook': { videos: [card] },
    'GET /api/channels/chan/videos': [aVideo({ id: 'v1', title: 'Rook Endgames' })],
    'POST /api/home/visits': { id: 1, started_at: '2026-01-01T00:00:00Z' },
    'POST /api/videos/v1/plays': { id: 1 },
  })
  renderWithProviders(<AppShell />)
  return fetchMock
}

/** Plays the selected video and expects one play recorded as `origin`. */
async function expectPlay(fetchMock: ReturnType<typeof mockApi>, origin: object) {
  await waitFor(() => {
    document.querySelector('video')?.dispatchEvent(new Event('play'))
    const bodies = fetchMock.mock.calls
      .filter(([url]) => url === '/api/videos/v1/plays')
      .map(([, init]) => JSON.parse((init as RequestInit).body as string))
    expect(bodies).toEqual([origin])
  })
}

describe('AppShell', () => {
  it('records a play from the home card it was opened from', async () => {
    const fetchMock = renderLibrary()
    const user = userEvent.setup()
    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith('/api/home/visits', expect.anything()),
    )
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)))

    await user.click(await screen.findByRole('link', { name: 'Rook Endgames' }))

    await expectPlay(fetchMock, { origin: 'home', visit_id: 1, row: 'new_for_you', position: 0 })
  })

  it('records a play from the wildcard card with the wildcard row', async () => {
    const fetchMock = renderLibrary({ kind: 'wildcard' })
    const user = userEvent.setup()
    await waitFor(() =>
      expect(fetchMock).toHaveBeenCalledWith('/api/home/visits', expect.anything()),
    )
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)))

    await user.click(await screen.findByRole('link', { name: 'Rook Endgames' }))

    await expectPlay(fetchMock, { origin: 'home', visit_id: 1, row: 'wildcard', position: 0 })
  })

  it('records a play from search', async () => {
    const fetchMock = renderLibrary()
    const user = userEvent.setup()

    await user.click(screen.getByRole('button', { name: /search/i }))
    await user.type(screen.getByRole('combobox', { name: 'Search' }), 'rook')
    await user.click(await screen.findByRole('option', { name: /Rook Endgames/ }))

    await expectPlay(fetchMock, { origin: 'search' })
  })

  it('shows the general settings at /preferences', async () => {
    renderShell({ route: '/preferences' })

    expect(await screen.findByRole('heading', { name: 'General' })).toBeInTheDocument()
  })

  it('draws the saved theme once preferences load', async () => {
    renderShell({ preferences: aPreferences({ theme: 'dark' }) })

    await waitFor(() => expect(document.documentElement).toHaveClass('dark'))
    expect(screen.getByRole('button', { name: 'Switch to light theme' })).toBeInTheDocument()
  })

  it('draws the saved light theme over a cached dark one', async () => {
    document.documentElement.classList.add('dark')

    renderShell({ preferences: aPreferences({ theme: 'light' }) })

    await waitFor(() => expect(document.documentElement).not.toHaveClass('dark'))
  })

  it('opens and closes the sidebar from the header toggle', async () => {
    renderShell()
    const user = userEvent.setup()

    await user.click(screen.getByRole('button', { name: 'Open menu' }))
    expect(screen.getByRole('button', { name: 'Close menu' })).toHaveAttribute(
      'aria-expanded',
      'true',
    )

    await user.click(screen.getByRole('button', { name: 'Close menu' }))
    expect(screen.getByRole('button', { name: 'Open menu' })).toHaveAttribute(
      'aria-expanded',
      'false',
    )
  })

  it('goes home and closes the sidebar when the logo is clicked', async () => {
    renderShell({ route: '/tasks' })
    const user = userEvent.setup()
    await user.click(screen.getByRole('button', { name: 'Open menu' }))

    await user.click(screen.getByRole('link', { name: 'Yarrtube' }))

    // Home, its videos still loading.
    await waitFor(() => expect(document.querySelector('main [aria-busy="true"]')).not.toBeNull())
    expect(screen.getByRole('button', { name: 'Open menu' })).toHaveAttribute(
      'aria-expanded',
      'false',
    )
  })

  it('closes the sidebar when the logo is clicked while already home', async () => {
    renderShell({ route: '/' })
    const user = userEvent.setup()
    await user.click(screen.getByRole('button', { name: 'Open menu' }))

    await user.click(screen.getByRole('link', { name: 'Yarrtube' }))

    expect(screen.getByRole('button', { name: 'Open menu' })).toHaveAttribute(
      'aria-expanded',
      'false',
    )
  })

  it('closes the sidebar when navigating from the settings menu', async () => {
    renderShell({ route: '/' })
    const user = userEvent.setup()
    await user.click(screen.getByRole('button', { name: 'Open menu' }))

    await user.click(screen.getByRole('button', { name: 'Settings' }))
    await user.click(await screen.findByRole('menuitem', { name: 'Tasks' }))

    expect(await screen.findByText('Loading tasks…')).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Open menu' })).toHaveAttribute(
      'aria-expanded',
      'false',
    )
  })

  it('shows the running version next to the logo', async () => {
    renderShell({ version: aVersion({ version: 'v0.9.2' }) })

    expect(await within(screen.getByRole('banner')).findByText('v0.9.2')).toBeInTheDocument()
  })

  it('stays on the current view when the version is clicked', async () => {
    renderShell({ route: '/tasks', version: aVersion({ version: 'v0.9.2' }) })
    const user = userEvent.setup()

    await user.click(await screen.findByText('v0.9.2'))

    expect(screen.getByText('Loading tasks…')).toBeInTheDocument()
  })

  it('shows an edge badge instead of the version for an edge build', async () => {
    renderShell({
      version: aVersion({ version: 'edge-abc1234', channel: 'edge' }),
    })

    const banner = screen.getByRole('banner')
    expect(await within(banner).findByRole('button', { name: 'edge' })).toBeInTheDocument()
    expect(within(banner).queryByText('edge-abc1234')).not.toBeInTheDocument()
  })

  it('shows the commit of an edge build when its badge is clicked', async () => {
    renderShell({
      version: aVersion({ version: 'edge-abc1234', channel: 'edge' }),
    })
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'edge' }))

    const popover = await screen.findByRole('dialog')
    expect(within(popover).getByRole('link', { name: 'abc1234' })).toHaveAttribute(
      'href',
      'https://github.com/sergigp/yarrtube/commit/abc1234def5678abc1234def5678abc1234def56',
    )
    expect(within(popover).getByRole('link', { name: 'abc1234' })).toHaveAttribute(
      'target',
      '_blank',
    )
    expect(within(popover).getByText('Fix sync')).toBeInTheDocument()
    expect(within(popover).getByText(formatDateTime('2026-10-19T10:00:00Z'))).toBeInTheDocument()
  })

  it('closes the edge commit popover on Escape', async () => {
    renderShell({
      version: aVersion({ version: 'edge-abc1234', channel: 'edge' }),
    })
    const user = userEvent.setup()
    await user.click(await screen.findByRole('button', { name: 'edge' }))
    await screen.findByRole('dialog')

    await user.keyboard('{Escape}')

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())
  })

  it('stays on the current view when the edge badge is clicked', async () => {
    renderShell({
      route: '/tasks',
      version: aVersion({ version: 'edge-abc1234', channel: 'edge' }),
    })
    const user = userEvent.setup()

    await user.click(await screen.findByRole('button', { name: 'edge' }))

    expect(screen.getByText('Loading tasks…')).toBeInTheDocument()
  })

  it('shows the version of an edge build that carries no commit', async () => {
    renderShell({
      version: aVersion({
        version: 'edge-abc1234',
        channel: 'edge',
        commit: null,
      }),
    })

    expect(await within(screen.getByRole('banner')).findByText('edge-abc1234')).toBeInTheDocument()
  })

  it('shows no version while it is loading', () => {
    renderShell({ version: pendingForever() })

    expect(within(screen.getByRole('banner')).queryByText(/^(v\d|edge)/)).not.toBeInTheDocument()
  })

  it('shows no version and no error when the request fails', async () => {
    const { queryClient } = renderShell({
      version: { status: 500, error: 'version unavailable' },
    })
    await waitFor(() => expect(queryClient.isFetching({ queryKey: queryKeys.version })).toBe(0))

    expect(within(screen.getByRole('banner')).queryByText(/^(v\d|edge)/)).not.toBeInTheDocument()
    expect(screen.queryByText(/version unavailable/)).not.toBeInTheDocument()
    expect(screen.getByRole('link', { name: 'Yarrtube' })).toBeInTheDocument()
  })

  it('opens the search dialog from the header search control', async () => {
    renderShell()
    const user = userEvent.setup()

    await user.click(within(screen.getByRole('banner')).getByRole('button', { name: 'Search' }))

    expect(await screen.findByRole('combobox', { name: 'Search' })).toHaveFocus()
  })

  it('opens the search dialog with ⌘K or Ctrl+K, its field focused', async () => {
    renderShell()
    const user = userEvent.setup()

    await user.keyboard('{Meta>}k{/Meta}')
    expect(await screen.findByRole('combobox', { name: 'Search' })).toHaveFocus()
    await user.keyboard('{Escape}')
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument())

    await user.keyboard('{Control>}k{/Control}')
    expect(await screen.findByRole('combobox', { name: 'Search' })).toHaveFocus()
  })

  it('ignores ⌘K while another dialog is open', async () => {
    renderShell()
    const user = userEvent.setup()
    // Once the library loads, the empty Channels section offers its add row.
    await screen.findAllByText('None tracked yet.')
    await user.click(screen.getByRole('button', { name: 'Add channel' }))
    await screen.findByRole('dialog')

    await user.keyboard('{Meta>}k{/Meta}')

    expect(screen.queryByRole('combobox', { name: 'Search' })).not.toBeInTheDocument()
  })

  it('slides the phone header away while scrolling down, unless the sidebar is open', async () => {
    renderShell()
    const user = userEvent.setup()
    const scrollTo = (y: number) =>
      act(() => {
        Object.defineProperty(window, 'scrollY', { value: y, configurable: true })
        window.dispatchEvent(new Event('scroll'))
      })

    scrollTo(300)
    const hiddenWhileScrollingDown = screen.getByRole('banner').className
    scrollTo(200)
    const shownOnScrollUp = screen.getByRole('banner').className
    scrollTo(400)
    await user.click(screen.getByRole('button', { name: 'Open menu' }))
    const shownWithSidebarOpen = screen.getByRole('banner').className
    scrollTo(0)

    expect(hiddenWhileScrollingDown).toContain('max-sm:-translate-y-full')
    expect(shownOnScrollUp).not.toContain('max-sm:-translate-y-full')
    expect(shownWithSidebarOpen).not.toContain('max-sm:-translate-y-full')
  })
})

describe('AppShell confetti', () => {
  it('plays the confetti again when the CodelyTV channel page is reopened', async () => {
    mockApi({
      'GET /api/channels': [
        aChannel({ id: '@codely', name: 'Codely', youtube_channel_id: CODELYTV_CHANNEL_ID }),
        aChannel({ id: '@other', name: 'Other' }),
      ],
      'GET /api/playlists': [],
      'GET /api/categories': aCategoryList(),
      'GET /api/videos/home': pendingForever(),
      'GET /api/tasks': pendingForever(),
      'GET /api/version': pendingForever(),
      'GET /api/preferences': aPreferences(),
      'GET /api/channels/@codely/videos': [],
      'GET /api/channels/@other/videos': [],
      [`GET ${ANNOUNCEMENTS_URL}`]: [],
    })
    renderWithProviders(<AppShell />, { route: '/' })
    const user = userEvent.setup()
    const confetti = () => screen.queryByLabelText('Confetti')

    await user.click(await screen.findByRole('link', { name: /Codely/ }))
    expect(await screen.findByRole('heading', { name: 'Codely' })).toBeInTheDocument()
    expect(confetti()).toBeInTheDocument()

    await user.click(screen.getByRole('link', { name: /Other/ }))
    expect(await screen.findByRole('heading', { name: 'Other' })).toBeInTheDocument()
    expect(confetti()).not.toBeInTheDocument()

    await user.click(screen.getByRole('link', { name: /Codely/ }))
    expect(await screen.findByRole('heading', { name: 'Codely' })).toBeInTheDocument()
    expect(confetti()).toBeInTheDocument()
  })
})
