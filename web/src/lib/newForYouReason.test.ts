import { describe, expect, it } from 'vitest'
import { reasonText } from './newForYouReason'

describe('reasonText', () => {
  it('names the source most of whose videos are watched', () => {
    expect(reasonText({ kind: 'high_affinity', watched_share: 0.8 }, 'GothamChess')).toBe(
      "You watch most of GothamChess's videos",
    )
  })

  it('names the followed source a video is new from', () => {
    expect(reasonText({ kind: 'fresh_from_followed' }, 'GothamChess')).toBe(
      'New from GothamChess, which you keep up with',
    )
  })

  it('calls the wildcard something different', () => {
    expect(reasonText({ kind: 'wildcard' }, 'GothamChess')).toBe('Something different')
  })
})
