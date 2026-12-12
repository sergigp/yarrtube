import { describe, expect, it } from 'vitest'
import { playOriginOf, watchPageOf } from './playOrigin'

describe('playOriginOf', () => {
  it('should let the home state win over the page', () => {
    const playOrigin = { origin: 'home', visit_id: 3, row: 'latest', position: 1 } as const

    expect(playOriginOf({ playOrigin }, 'channel', false)).toEqual(playOrigin)
  })

  it('should be the queue if picked while another video was selected', () => {
    const playOrigin = { origin: 'search' } as const

    expect(playOriginOf({ playOrigin }, 'playlist', true)).toEqual({ origin: 'queue' })
  })

  it('should otherwise be the page', () => {
    expect(playOriginOf(null, 'favorites', false)).toEqual({ origin: 'favorites' })
  })
})

describe('watchPageOf', () => {
  it('should name the page of a path', () => {
    expect(['/channels/a', '/playlists/b', '/categories/c', '/favorites'].map(watchPageOf)).toEqual([
      'channel',
      'playlist',
      'category',
      'favorites',
    ])
  })
})
