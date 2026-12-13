import { describe, expect, it } from 'vitest'
import {
  countsText,
  formatDelay,
  ignoredText,
  metricsRowName,
  notEnoughDataText,
  weekLabel,
  weekRate,
  windowVisits,
} from './homeInsights'
import { aMetricsWeek } from '@/test/helpers'

describe('weekRate', () => {
  it('has no data for a week without visits', () => {
    expect(weekRate(aMetricsWeek(0))).toEqual({ kind: 'no_data' })
  })

  it('has not enough data under 5 visits', () => {
    expect(weekRate(aMetricsWeek(0, { visits: 4, hits: 2 }))).toEqual({
      kind: 'not_enough',
      visits: 4,
      hits: 2,
    })
  })

  it('rounds the rate to a whole percentage', () => {
    expect(weekRate(aMetricsWeek(0, { visits: 12, hits: 5 }))).toEqual({
      kind: 'rate',
      percent: 42,
      visits: 12,
      hits: 5,
    })
  })
})

describe('countsText', () => {
  it('counts hits of visits, singular for one visit', () => {
    expect(countsText(aMetricsWeek(0, { visits: 12, hits: 5 }))).toBe('5 of 12 visits')
    expect(countsText(aMetricsWeek(0, { visits: 1, hits: 1 }))).toBe('1 of 1 visit')
  })
})

describe('weekLabel', () => {
  it('names the week by its start date with its rate and counts', () => {
    const week = aMetricsWeek(0, { visits: 12, hits: 5 })

    expect(weekLabel(week, weekRate(week))).toBe('Week of 3 Nov: 42%, 5 of 12 visits')
  })

  it('leaves the counts out of a week without visits', () => {
    const week = aMetricsWeek(0)

    expect(weekLabel(week, weekRate(week))).toBe('Week of 3 Nov: No data')
  })
})

describe('metricsRowName', () => {
  it('names every row as on the home', () => {
    expect(
      (
        [
          'new_for_you',
          'wildcard',
          'listen',
          'focus',
          'continue_watching',
          'category',
          'quick_watches',
          'latest',
        ] as const
      ).map(metricsRowName),
    ).toEqual([
      'New for you',
      'Something different',
      '🎧 Just listen',
      '🧠 Focus',
      'Continue watching',
      'Categories',
      'Quick watches',
      'Latest videos',
    ])
  })
})

describe('notEnoughDataText', () => {
  it('counts the visits of the window, singular for one', () => {
    const weeks = [aMetricsWeek(0, { visits: 2 }), aMetricsWeek(1, { visits: 1 })]

    expect(notEnoughDataText(windowVisits(weeks), 8)).toBe(
      'Not enough data yet: the home had 3 visits in the last 8 weeks. Hit rates show from 5 visits.',
    )
    expect(notEnoughDataText(1, 8)).toBe(
      'Not enough data yet: the home had 1 visit in the last 8 weeks. Hit rates show from 5 visits.',
    )
  })
})

describe('ignoredText', () => {
  it('gives the ignored share rounded', () => {
    expect(ignoredText({ seen: 9, ignored: 2 })).toBe('2 of 9 cards ignored (22%)')
    expect(ignoredText({ seen: 1, ignored: 1 })).toBe('1 of 1 card ignored (100%)')
  })

  it('says when no card was seen', () => {
    expect(ignoredText({ seen: 0, ignored: 0 })).toBe(
      'No card was seen in New for you in these weeks.',
    )
  })
})

describe('formatDelay', () => {
  it('writes minutes, hours or days', () => {
    expect([45, 1200, 1439, 2880, 3120].map(formatDelay)).toEqual([
      '45 min',
      '20 h',
      '1 d',
      '2 d',
      '2 d 4 h',
    ])
  })
})
