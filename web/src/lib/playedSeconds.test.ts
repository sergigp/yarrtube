import { describe, expect, it } from 'vitest'
import { playedSeconds } from './playedSeconds'

describe('playedSeconds', () => {
  it('sums the played ranges rounded down', () => {
    expect(
      playedSeconds(
        timeRanges([
          [0, 20.4],
          [500, 510.7],
        ]),
      ),
    ).toBe(31)
  })

  it('is 0 with nothing played', () => {
    expect(playedSeconds(timeRanges([]))).toBe(0)
  })
})

function timeRanges(ranges: [number, number][]): TimeRanges {
  return {
    length: ranges.length,
    start: (index: number) => ranges[index]![0],
    end: (index: number) => ranges[index]![1],
  }
}
