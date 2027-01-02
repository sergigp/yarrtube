import { describe, expect, it } from 'vitest'
import { unfavoriteDeletesKept } from './keptVideos'

describe('unfavoriteDeletesKept', () => {
  it("deletes a kept video when the playlist doesn't keep removed videos", () => {
    expect(unfavoriteDeletesKept({ kept: true, status: 'DOWNLOADED' }, false)).toBe(true)
  })

  it('keeps a kept, downloaded video when the playlist keeps removed videos', () => {
    expect(unfavoriteDeletesKept({ kept: true, status: 'DOWNLOADED' }, true)).toBe(false)
  })

  it('deletes a kept video not downloaded yet even when the playlist keeps removed videos', () => {
    expect(unfavoriteDeletesKept({ kept: true, status: 'PENDING' }, true)).toBe(true)
  })

  it("never deletes a video that isn't kept", () => {
    expect([
      unfavoriteDeletesKept({ kept: false, status: 'DOWNLOADED' }, false),
      unfavoriteDeletesKept({ kept: false, status: 'PENDING' }, true),
    ]).toEqual([false, false])
  })
})
