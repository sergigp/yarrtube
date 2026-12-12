import type { HomeMetrics, HomeRow, MetricsWeek } from '@/api/types'

/** Fewer visits than this show no rate, for a week or for the whole window. */
export const MIN_VISITS = 5

export type WeekRate =
  | { kind: 'no_data' }
  | { kind: 'not_enough'; visits: number; hits: number }
  | { kind: 'rate'; percent: number; visits: number; hits: number }

export function weekRate(week: MetricsWeek): WeekRate {
  return { kind: 'no_data' }
}

export function rateText(rate: WeekRate): string {
  return ''
}

export function countsText(week: MetricsWeek): string {
  return ''
}

export function weekLabel(week: MetricsWeek, rate: WeekRate): string {
  return ''
}

export function windowVisits(weeks: MetricsWeek[]): number {
  return 0
}

export function notEnoughDataText(visits: number, weeks: number): string {
  return ''
}

export function metricsRowName(row: HomeRow): string {
  return ''
}

export function ignoredText(topRow: HomeMetrics['top_row']): string {
  return ''
}

export function formatDelay(minutes: number): string {
  return ''
}
