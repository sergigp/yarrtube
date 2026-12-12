import { describe, expect, it } from 'vitest'
import { newForYouRow, reasonText } from './newForYouReason'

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

describe('newForYouRow', () => {
  it('gives the wildcard card its own row', () => {
    expect(newForYouRow({ kind: 'wildcard' })).toBe('wildcard')
  })

  it('keeps every other card in new for you', () => {
    expect(newForYouRow({ kind: 'fresh_from_followed' })).toBe('new_for_you')
    expect(newForYouRow({ kind: 'high_affinity', watched_share: 0.8 })).toBe('new_for_you')
  })
})
