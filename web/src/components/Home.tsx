import { useMemo, useRef } from 'react'
import { Link } from 'react-router-dom'
import { useCategories, useCategoriesShown, usePreferences, useRecentVideos } from '@/api/queries'
import { recordHomeImpression } from '@/api/client'
import type { HomeRow, HomeVideo, Mood, MoodVideo } from '@/api/types'
import { useHomeVisit } from '@/hooks/useHomeVisit'
import { moodReasonText } from '@/lib/moodReason'
import { newForYouRow, reasonText } from '@/lib/newForYouReason'
import type { PlayOriginState } from '@/lib/playOrigin'
import type { VideoGridLayout } from '@/lib/videoGridLayout'
import type { CategoryChip } from './CategoryChips'
import { VideoGrid } from './VideoGrid'
import { Busy, VideoGridSkeleton } from './VideoSkeletons'

interface HomeSectionProps {
  title: string
  /** Where the heading and a "See all" link lead, when the section links anywhere. */
  href?: string
  name: string
  videos: HomeVideo[] | undefined
  error: Error | null
  layout: VideoGridLayout
  /** Category chips for the cards, on the sections mixing categories. */
  chips?: Map<string, CategoryChip>
  hideWhenEmpty?: boolean
  reasonOf?: (video: HomeVideo) => string | null
  onCardSeen?: (video: HomeVideo, index: number) => void
  linkStateOf?: (video: HomeVideo, index: number) => PlayOriginState | undefined
}

/**
 * One home section: a heading over a grid of video cards. With `hideWhenEmpty`
 * the whole section, heading included, renders nothing unless it has videos
 * to show; otherwise it reports loading, errors and emptiness in place.
 */
function HomeSection({
  title,
  href,
  name,
  videos,
  error,
  layout,
  chips,
  hideWhenEmpty,
  reasonOf,
  onCardSeen,
  linkStateOf,
}: HomeSectionProps) {
  if (hideWhenEmpty && (error || !videos || videos.length === 0)) {
    return null
  }

  return (
    <section className="min-w-0">
      <div className="mb-4 flex items-baseline justify-between gap-4">
        <h2 className="font-heading text-xl font-bold tracking-tight text-foreground">
          {href ? (
            <Link to={href} className="hover:underline">
              {title}
            </Link>
          ) : (
            title
          )}
        </h2>
        {href && (
          <Link to={href} className="shrink-0 text-sm text-muted-foreground hover:text-foreground">
            See all
          </Link>
        )}
      </div>
      {error && (
        <p className="text-sm text-destructive">
          Failed to load {name}: {error.message}
        </p>
      )}
      {!error && videos && (
        <VideoGrid
          videos={videos}
          chips={chips}
          layout={layout}
          reasonOf={reasonOf}
          onCardSeen={onCardSeen}
          linkStateOf={linkStateOf}
        />
      )}
    </section>
  )
}

/** Stands in for the sections while the home videos load: two shelves over a grid. */
function HomeSkeleton() {
  return (
    <Busy>
      <div className="flex flex-col gap-5 sm:gap-10">
        {[0, 1].map((shelf) => (
          <div key={shelf} className="flex flex-col gap-4">
            <div aria-hidden className="h-7 w-48 animate-pulse rounded-md bg-muted" />
            <VideoGridSkeleton count={6} layout="shelf" announced={false} />
          </div>
        ))}
        <div className="flex flex-col gap-4">
          <div aria-hidden className="h-7 w-40 animate-pulse rounded-md bg-muted" />
          <VideoGridSkeleton count={12} layout="feed" announced={false} />
        </div>
      </div>
    </Busy>
  )
}

/** A section's row, or each card's where they differ. */
type CardRow = HomeRow | ((video: HomeVideo) => HomeRow)

function rowOf(row: CardRow, video: HomeVideo): HomeRow {
  return typeof row === 'function' ? row(video) : row
}

/**
 * Records each card seen during the visit, once per YouTube video. Gives a
 * row's `onCardSeen`, none until the visit is known.
 */
function useImpressions(visitId: number | undefined) {
  const recorded = useRef(new Set<string>())
  return (row: CardRow, categoryId?: string) =>
    visitId === undefined
      ? undefined
      : (video: HomeVideo, index: number) => {
          if (recorded.current.has(video.youtube_id)) {
            return
          }
          recorded.current.add(video.youtube_id)
          recordHomeImpression(video.id, {
            visit_id: visitId,
            row: rowOf(row, video),
            position: index,
            category_id: categoryId,
          }).catch(() => {})
        }
}

const MOOD_ROWS: { mood: Mood; title: string; name: string }[] = [
  { mood: 'listen', title: '🎧 Just listen', name: 'videos to listen to' },
  { mood: 'focus', title: '🧠 Focus', name: 'videos to focus on' },
]

/** Each card's line, by the card, for one mood row. */
function moodReasons(videos: MoodVideo[], mood: Mood): Map<HomeVideo, string> {
  return new Map(
    videos.map((video) => [video, moodReasonText(video.reason, mood, video.source.name)]),
  )
}

/**
 * What home says in place of a turned-off "Latest videos": the load error, or
 * that nothing shows once every other section turned out empty.
 */
function NothingElseShown({
  error,
  othersHaveVideos,
  loaded,
}: {
  error: Error | null
  othersHaveVideos: boolean
  loaded: boolean
}) {
  if (error) {
    return <p className="text-sm text-destructive">Failed to load videos: {error.message}</p>
  }
  if (!loaded || othersHaveVideos) {
    return null
  }
  return (
    <p className="text-sm text-muted-foreground">
      Nothing to show here.{' '}
      <Link to="/settings/general" className="underline hover:text-foreground">
        Settings
      </Link>
    </p>
  )
}

export function Home() {
  const { data: home, error } = useRecentVideos()
  const { data: categories } = useCategories()
  const { data: preferences } = usePreferences()
  // Category sections and chips show only while categories do, even when the
  // cached response is from before they were turned off.
  const withCategories = useCategoriesShown()
  const categorySections = (withCategories && home?.categories) || []
  const chips = useMemo(
    () =>
      withCategories
        ? new Map(
            (categories?.categories ?? []).map((category) => [
              category.id,
              { name: category.name, color: category.color },
            ]),
          )
        : undefined,
    [categories, withCategories],
  )
  const visitId = useHomeVisit()
  const impressionsOf = useImpressions(visitId)
  const originOf = (row: CardRow, categoryId?: string) =>
    visitId === undefined
      ? undefined
      : (video: HomeVideo, index: number): PlayOriginState => ({
          playOrigin: {
            origin: 'home',
            visit_id: visitId,
            row: rowOf(row, video),
            position: index,
            category_id: categoryId,
          },
        })
  // Shown until the preferences say otherwise, as before they existed.
  const showLatest = preferences?.home_show_latest !== false
  // "Latest videos" stands in for an empty home, so it only hides when
  // another section has something to show. A failed refresh keeps the last
  // response cached, but those sections hide on error, so Latest shows it.
  const othersHaveVideos =
    !!home &&
    !error &&
    (home.new_for_you.length > 0 ||
      home.listen.length > 0 ||
      home.focus.length > 0 ||
      home.continue_watching.length > 0 ||
      categorySections.some((category) => category.videos.length > 0) ||
      home.quick_watches.length > 0)

  const reasons = new Map<HomeVideo, string>(
    home?.new_for_you.map((video) => [video, reasonText(video.reason, video.source.name)]),
  )

  const newForYouRows = new Map<HomeVideo, HomeRow>(
    home?.new_for_you.map((video) => [video, newForYouRow(video.reason)]),
  )
  const newForYouRowOf = (video: HomeVideo) => newForYouRows.get(video) ?? 'new_for_you'

  if (!home && !error) {
    return <HomeSkeleton />
  }

  return (
    <div className="flex min-w-0 flex-col gap-5 sm:gap-10">
      <HomeSection
        title="New for you"
        name="new videos for you"
        videos={home?.new_for_you}
        reasonOf={(video) => reasons.get(video) ?? null}
        error={error}
        layout="shelf"
        chips={chips}
        onCardSeen={impressionsOf(newForYouRowOf)}
        linkStateOf={originOf(newForYouRowOf)}
        hideWhenEmpty
      />
      {MOOD_ROWS.map(({ mood, title, name }) => {
        const cardReasons = moodReasons(home?.[mood] ?? [], mood)
        return (
          <HomeSection
            key={mood}
            title={title}
            name={name}
            videos={home?.[mood]}
            reasonOf={(video) => cardReasons.get(video) ?? null}
            error={error}
            layout="shelf"
            chips={chips}
            onCardSeen={impressionsOf(mood)}
            linkStateOf={originOf(mood)}
            hideWhenEmpty
          />
        )
      })}
      <HomeSection
        title="Continue watching"
        name="continue watching videos"
        videos={home?.continue_watching}
        onCardSeen={impressionsOf('continue_watching')}
        linkStateOf={originOf('continue_watching')}
        error={error}
        layout="shelf"
        chips={chips}
        hideWhenEmpty
      />
      {categorySections.map((category) => (
        <HomeSection
          key={category.id}
          title={`More about ${category.name}`}
          href={`/categories/${encodeURIComponent(category.id)}`}
          name={`${category.name} videos`}
          videos={category.videos}
          onCardSeen={impressionsOf('category', category.id)}
          linkStateOf={originOf('category', category.id)}
          error={error}
          layout="shelf"
          hideWhenEmpty
        />
      ))}
      <HomeSection
        title="Quick watches"
        name="quick watches"
        videos={home?.quick_watches}
        onCardSeen={impressionsOf('quick_watches')}
        linkStateOf={originOf('quick_watches')}
        error={error}
        layout="shelf"
        chips={chips}
        hideWhenEmpty
      />
      {showLatest ? (
        <HomeSection
          title="Latest videos"
          name="recent videos"
          videos={home?.latest}
          onCardSeen={impressionsOf('latest')}
          linkStateOf={originOf('latest')}
          error={error}
          layout="feed"
          chips={chips}
          hideWhenEmpty={othersHaveVideos}
        />
      ) : (
        <NothingElseShown error={error} othersHaveVideos={othersHaveVideos} loaded={!!home} />
      )}
    </div>
  )
}
