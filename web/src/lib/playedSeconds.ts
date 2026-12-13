/** The played ranges summed, rounded down. */
export function playedSeconds(played: TimeRanges): number {
  const seconds = Array.from(
    { length: played.length },
    (_, index) => played.end(index) - played.start(index),
  )
  return Math.floor(seconds.reduce((total, range) => total + range, 0))
}
