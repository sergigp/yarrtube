import { describe, expect, it } from 'vitest'
import { moodReasonText } from './moodReason'

describe('moodReasonText', () => {
  it('reads a topic reason', () => {
    expect(moodReasonText({ kind: 'topic_affinity' }, 'listen', 'GothamChess')).toBe(
      'You often watch videos like this from GothamChess',
    )
  })

  it('reads a high affinity reason', () => {
    expect(
      moodReasonText({ kind: 'high_affinity', watched_share: 0.8 }, 'focus', 'GothamChess'),
    ).toBe("You watch most of GothamChess's videos")
  })

  it('reads a listening mood reason', () => {
    expect(moodReasonText({ kind: 'mood' }, 'listen', 'GothamChess')).toBe('Good for listening')
  })

  it('reads a focusing mood reason', () => {
    expect(moodReasonText({ kind: 'mood' }, 'focus', 'GothamChess')).toBe('Good for focusing')
  })
})
