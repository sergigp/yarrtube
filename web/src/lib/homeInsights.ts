import type { HomeMetrics, HomeRow, MetricsWeek } from '@/api/types'

/** Fewer visits than this show no rate, for a week or for the whole window. */
export const MIN_VISITS = 5

export type WeekRate =
  | { kind: 'no_data' }
  | { kind: 'not_enough'; visits: number; hits: number }
  | { kind: 'rate'; percent: number; visits: number; hits: number }

const ROW_NAMES: Record<HomeRow, string> = {
  new_for_you: 'New for you',
  wildcard: 'Something different',
  listen: '🎧 Just listen',
  focus: '🧠 Focus',
  continue_watching: 'Continue watching',
  category: 'Categories',
  quick_watches: 'Quick watches',
  latest: 'Latest videos',
}

export function weekRate({ visits, hits }: MetricsWeek): WeekRate {
  if (visits === 0) return { kind: 'no_data' }
  if (visits < MIN_VISITS) return { kind: 'not_enough', visits, hits }
  return { kind: 'rate', percent: Math.round((hits / visits) * 100), visits, hits }
}

export function rateText(rate: WeekRate): string {
  switch (rate.kind) {
    case 'no_data':
      return 'No data'
    case 'not_enough':
      return 'Not enough data'
    case 'rate':
      return `${rate.percent}%`
  }
}

export function countsText({ visits, hits }: MetricsWeek): string {
  return `${hits} of ${plural(visits, 'visit')}`
}

/** The day a week starts, e.g. "3 Nov". */
export function weekStart(week: MetricsWeek): string {
  return new Date(week.starts_at).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })
}

export function weekLabel(week: MetricsWeek, rate: WeekRate): string {
  const counts = rate.kind === 'no_data' ? '' : `, ${countsText(week)}`
  return `Week of ${weekStart(week)}: ${rateText(rate)}${counts}`
}

export function windowVisits(weeks: MetricsWeek[]): number {
  return weeks.reduce((total, week) => total + week.visits, 0)
}

export function notEnoughDataText(visits: number, weeks: number): string {
  return `Not enough data yet: the home had ${plural(visits, 'visit')} in the last ${weeks} weeks. Hit rates show from ${MIN_VISITS} visits.`
}

export function metricsRowName(row: HomeRow): string {
  return ROW_NAMES[row]
}

export function ignoredText({ seen, ignored }: HomeMetrics['top_row']): string {
  if (seen === 0) return 'No card was seen in New for you in these weeks.'
  return `${ignored} of ${plural(seen, 'card')} ignored (${Math.round((ignored / seen) * 100)}%)`
}

export function formatDelay(minutes: number): string {
  if (minutes < 60) return `${minutes} min`
  const hours = Math.round(minutes / 60)
  if (hours < 24) return `${hours} h`
  const rest = hours % 24
  const days = `${Math.floor(hours / 24)} d`
  return rest === 0 ? days : `${days} ${rest} h`
}

function plural(count: number, noun: string): string {
  return `${count} ${noun}${count === 1 ? '' : 's'}`
}
