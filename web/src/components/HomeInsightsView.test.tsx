import { describe, expect, it } from 'vitest'
import { screen, within } from '@testing-library/react'
import { HomeInsightsView } from './HomeInsightsView'
import type { HomeMetrics } from '@/api/types'
import { aHomeMetrics, aMetricsWeek, mockApi, renderWithProviders } from '@/test/helpers'

describe('HomeInsightsView', () => {
  it("shows this week's hit rate next to last week's", async () => {
    renderInsights({
      weeks: weeks(
        { visits: 12, hits: 5 },
        { visits: 10, hits: 3 },
      ),
    })

    const thisWeek = await screen.findByRole('group', { name: 'This week' })

    expect(thisWeek).toHaveTextContent('42%')
    expect(thisWeek).toHaveTextContent('5 of 12 visits')
    const lastWeek = screen.getByRole('group', { name: 'Last week' })
    expect(lastWeek).toHaveTextContent('30%')
    expect(lastWeek).toHaveTextContent('3 of 10 visits')
  })

  it('shows no data for a week without visits', async () => {
    renderInsights({ weeks: weeks({ visits: 12, hits: 5 }) })

    const lastWeek = await screen.findByRole('group', { name: 'Last week' })

    expect(lastWeek).toHaveTextContent('No data')
    expect(lastWeek).not.toHaveTextContent('%')
  })

  it('shows not enough data for a week under 5 visits', async () => {
    renderInsights({ weeks: weeks({ visits: 3, hits: 1 }, { visits: 5, hits: 1 }) })

    const thisWeek = await screen.findByRole('group', { name: 'This week' })

    expect(thisWeek).toHaveTextContent('Not enough data')
    expect(thisWeek).toHaveTextContent('1 of 3 visits')
    expect(thisWeek).not.toHaveTextContent('%')
  })

  it('shows the trend of 8 weeks oldest first', async () => {
    renderInsights({ weeks: weeks({ visits: 12, hits: 5 }, { visits: 2, hits: 1 }) })

    const trend = await screen.findByRole('list', { name: 'Weekly hit rate' })

    const items = within(trend).getAllByRole('listitem')
    expect(items).toHaveLength(8)
    expect(items[0]).toHaveTextContent('Week of 15 Sept: No data')
    expect(items[6]).toHaveTextContent('Week of 27 Oct: Not enough data, 1 of 2 visits')
    expect(items[7]).toHaveTextContent('Week of 3 Nov: 42%, 5 of 12 visits')
  })

  it('shows hits per row with the wildcard as something different', async () => {
    renderInsights({
      weeks: weeks({ visits: 12, hits: 5 }),
      rows: [{ row: 'wildcard', cards_seen: 3, plays: 1, hits: 1 }],
    })

    const table = await screen.findByRole('table', { name: 'Hits per row' })

    expect(cellsOf(table)).toEqual([['Something different', '3', '1', '1']])
  })

  it('shows clicked cards numbered from 1', async () => {
    renderInsights({
      weeks: weeks({ visits: 12, hits: 5 }),
      positions: [{ row: 'new_for_you', position: 0, plays: 3 }],
    })

    const table = await screen.findByRole('table', { name: 'Clicked cards' })

    expect(cellsOf(table)).toEqual([['New for you', 'Card 1', '3']])
  })
})

/** 8 weeks, the first ones with the given counts. */
function weeks(...counts: { visits: number; hits: number }[]) {
  return Array.from({ length: 8 }, (_, ago) => aMetricsWeek(ago, counts[ago]))
}

function renderInsights(metrics: Partial<HomeMetrics>) {
  mockApi({ 'GET /api/home/metrics?weeks=8': aHomeMetrics(metrics) })
  renderWithProviders(<HomeInsightsView />)
}

/** The text of each body cell, row by row. */
function cellsOf(table: HTMLElement): (string | null)[][] {
  return within(table)
    .getAllByRole('row')
    .slice(1)
    .map((row) => within(row).getAllByRole('cell').map((cell) => cell.textContent))
}
