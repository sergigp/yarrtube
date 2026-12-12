import { PageHeader } from '@/components/PageHeader'
import { Busy } from '@/components/VideoSkeletons'
import { Skeleton } from '@/components/ui/skeleton'
import { SettingsCard } from '@/components/SettingsCard'
import { useHomeMetrics } from '@/api/queries'
import type { HomeMetrics, MetricsWeek } from '@/api/types'
import {
  MIN_VISITS,
  countsText,
  formatDelay,
  ignoredText,
  notEnoughDataText,
  windowVisits,
  metricsRowName,
  rateText,
  weekLabel,
  weekRate,
  weekStart,
} from '@/lib/homeInsights'
import { cn } from '@/lib/utils'
import { VIEW_WIDTH } from '@/lib/viewWidth'

/** The "Home insights" section of the Settings page. */
export function HomeInsightsView() {
  const { data: metrics, error } = useHomeMetrics()

  return (
    <div className={cn(VIEW_WIDTH, 'flex flex-col gap-8')}>
      <PageHeader
        title="Home insights"
        description="How often a visit to the home leads to a real watch."
        saved={false}
      />
      {error && (
        <p className="text-sm text-destructive">Failed to load home insights: {error.message}</p>
      )}
      {!error && !metrics && (
        <Busy>
          <div className="flex flex-col gap-6">
            <Skeleton className="h-32 w-full" />
            <Skeleton className="h-52 w-full" />
          </div>
        </Busy>
      )}
      {!error && metrics && <Loaded metrics={metrics} />}
    </div>
  )
}

/** The measures, or why there are none yet. */
function Loaded({ metrics }: { metrics: HomeMetrics }) {
  const visits = windowVisits(metrics.weeks)
  if (visits < MIN_VISITS) {
    return (
      <p className="text-sm text-muted-foreground">
        {notEnoughDataText(visits, metrics.weeks.length)}
      </p>
    )
  }
  return <Measures metrics={metrics} />
}

function Measures({ metrics }: { metrics: HomeMetrics }) {
  const [thisWeek, lastWeek] = metrics.weeks
  return (
    <>
      <div className="grid grid-cols-2 gap-3 sm:gap-6">
        {thisWeek && <HitRate title="This week" week={thisWeek} />}
        {lastWeek && <HitRate title="Last week" week={lastWeek} />}
      </div>
      <SettingsCard title="Trend" description="Hit rate of each of the last 8 weeks.">
        <Trend weeks={[...metrics.weeks].reverse()} />
      </SettingsCard>
      <SettingsCard title="Hits per row">
        <MeasureTable
          name="Hits per row"
          columns={['Row', 'Seen', 'Plays', 'Hits']}
          rows={metrics.rows.map((row) => ({
            key: row.row,
            cells: [metricsRowName(row.row), row.cards_seen, row.plays, row.hits],
          }))}
          empty="No card was seen or played in these weeks."
        />
      </SettingsCard>
      <SettingsCard title="Clicked cards">
        <MeasureTable
          name="Clicked cards"
          columns={['Row', 'Card', 'Plays']}
          rows={metrics.positions.map((clicked) => ({
            key: `${clicked.row}-${clicked.position}`,
            cells: [metricsRowName(clicked.row), `Card ${clicked.position + 1}`, clicked.plays],
          }))}
          empty="No play started from the home in these weeks."
        />
      </SettingsCard>
      <SettingsCard
        title="Ignored in New for you"
        description="Cards seen in 3 or more visits and never played."
      >
        <p className="text-sm text-foreground">{ignoredText(metrics.top_row)}</p>
      </SettingsCard>
      <SettingsCard
        title="Catch-up delay"
        description="Median time from publication to watched, for the channels you watch most."
      >
        <MeasureTable
          name="Catch-up delay"
          columns={['Source', 'Watched', 'Delay']}
          rows={metrics.catch_up.map((source, index) => ({
            key: `${index}-${source.source_name}`,
            cells: [
              source.source_name,
              source.watched,
              formatDelay(source.median_delay_minutes),
            ],
          }))}
          empty="No source had a video watched in these weeks."
        />
      </SettingsCard>
    </>
  )
}

function HitRate({ title, week }: { title: string; week: MetricsWeek }) {
  const rate = weekRate(week)
  return (
    <SettingsCard title={title}>
      <p
        className={cn(
          'font-heading font-bold text-foreground',
          rate.kind === 'rate' ? 'text-5xl tabular-nums' : 'text-xl',
        )}
      >
        {rateText(rate)}
      </p>
      {rate.kind !== 'no_data' && (
        <p className="text-sm text-muted-foreground">{countsText(week)}</p>
      )}
    </SettingsCard>
  )
}

/** One bar per week, as tall as its hit rate; none without one. */
function Trend({ weeks }: { weeks: MetricsWeek[] }) {
  return (
    <ol aria-label="Weekly hit rate" className="grid grid-cols-8 gap-1 sm:gap-3">
      {weeks.map((week) => {
        const rate = weekRate(week)
        return (
          <li key={week.starts_at} className="flex min-w-0 flex-col items-center gap-1">
            <span className="sr-only">{weekLabel(week, rate)}</span>
            <span aria-hidden="true" className="text-xs tabular-nums text-foreground">
              {rate.kind === 'rate' ? rateText(rate) : '–'}
            </span>
            <span
              aria-hidden="true"
              className="flex h-28 w-full items-end border-b border-border"
            >
              {rate.kind === 'rate' && (
                <span
                  className="w-full rounded-t-sm bg-primary"
                  style={{ height: `${rate.percent}%` }}
                />
              )}
            </span>
            <span
              aria-hidden="true"
              className="text-center text-[0.65rem] leading-tight text-muted-foreground sm:text-xs"
            >
              {weekStart(week)}
            </span>
          </li>
        )
      })}
    </ol>
  )
}

/** A small table of one measure, or `empty` when it has no rows. */
function MeasureTable({
  name,
  columns,
  rows,
  empty,
}: {
  name: string
  columns: string[]
  rows: { key: string; cells: (string | number)[] }[]
  empty: string
}) {
  if (rows.length === 0) {
    return <p className="text-sm text-muted-foreground">{empty}</p>
  }
  return (
    <table aria-label={name} className="w-full text-sm">
      <thead>
        <tr className="border-b border-border text-left text-muted-foreground">
          {columns.map((column, index) => (
            <th
              key={column}
              scope="col"
              className={cn('py-2 font-medium', index > 0 && 'pl-3 text-right')}
            >
              {column}
            </th>
          ))}
        </tr>
      </thead>
      <tbody className="divide-y divide-border">
        {rows.map((row) => (
          <tr key={row.key}>
            {row.cells.map((cell, index) => (
              <td
                key={columns[index]}
                className={cn(
                  'py-2',
                  index === 0 ? 'break-words' : 'whitespace-nowrap pl-3 text-right tabular-nums',
                )}
              >
                {cell}
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  )
}
