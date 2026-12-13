import { describe, expect, it } from 'vitest'
import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { Routes } from 'react-router-dom'
import { settingsRoutes } from './settingsRoutes'
import { aHomeMetrics, aPlexStatus, aPreferences, mockApi, renderWithProviders } from '@/test/helpers'
import { RouteProbe } from '@/test/RouteProbe'

describe('SettingsView', () => {
  it('switches sections from its nav and marks the open one', async () => {
    mockApi({
      'GET /api/preferences': aPreferences(),
      'GET /api/plex': aPlexStatus(),
    })
    renderSettings('/settings/general')
    const user = userEvent.setup()

    await user.click(await screen.findByRole('link', { name: 'Plex' }))

    expect(screen.getByRole('status', { name: 'Current route' })).toHaveTextContent(
      /^\/settings\/plex$/,
    )
    expect(screen.getByRole('link', { name: 'Plex' })).toHaveAttribute('aria-current', 'page')
    expect(screen.getByRole('link', { name: 'General' })).not.toHaveAttribute('aria-current')
    expect(
      within(screen.getByRole('navigation', { name: 'Settings sections' }))
        .getAllByRole('link')
        .map((link) => link.getAttribute('aria-label')),
    ).toEqual(['General', 'AI', 'Plex', 'Home insights'])
  })

  it('opens home insights from the section nav', async () => {
    mockApi({
      'GET /api/preferences': aPreferences(),
      'GET /api/plex': aPlexStatus(),
      'GET /api/home/metrics?weeks=8': aHomeMetrics(),
    })
    renderSettings('/settings/general')
    const user = userEvent.setup()

    await user.click(await screen.findByRole('link', { name: 'Home insights' }))

    expect(screen.getByRole('status', { name: 'Current route' })).toHaveTextContent(
      /^\/settings\/home-insights$/,
    )
    expect(screen.getByRole('link', { name: 'Home insights' })).toHaveAccessibleDescription(
      'Hit rate and trends',
    )
    expect(screen.getByRole('heading', { name: 'Home insights' })).toBeInTheDocument()
  })

  it("shows each section's status under its name", async () => {
    mockApi({
      'GET /api/preferences': aPreferences({ ai_enabled: true, ai_provider: 'anthropic' }),
      'GET /api/plex': aPlexStatus(),
    })

    renderSettings('/settings/general')

    await waitFor(() =>
      expect(screen.getByRole('link', { name: 'AI' })).toHaveAccessibleDescription('On · Anthropic'),
    )
    await waitFor(() =>
      expect(screen.getByRole('link', { name: 'Plex' })).toHaveAccessibleDescription('Connected'),
    )
    expect(screen.getByRole('link', { name: 'General' })).toHaveAccessibleDescription(
      'Home and categories',
    )
  })

  it.each([
    ['/settings', '/settings/general', 'General'],
    ['/preferences', '/settings/general', 'General'],
    ['/ai', '/settings/ai', 'AI'],
  ])('opens %s at %s', async (route, expected, section) => {
    mockApi({ 'GET /api/preferences': aPreferences() })

    renderSettings(route)

    expect(await screen.findByRole('link', { name: section })).toHaveAttribute(
      'aria-current',
      'page',
    )
    expect(screen.getByRole('status', { name: 'Current route' })).toHaveTextContent(
      new RegExp(`^${expected}$`),
    )
  })
})

function renderSettings(route: string) {
  return renderWithProviders(
    <>
      <Routes>{settingsRoutes()}</Routes>
      <RouteProbe />
    </>,
    { route },
  )
}
