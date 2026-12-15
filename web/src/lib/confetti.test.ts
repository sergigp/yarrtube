import { describe, expect, it } from 'vitest'
import { CODELYTV_CHANNEL_ID, CONFETTI_COLORS, celebratesChannel, confettiPieces } from './confetti'

/** A deterministic `random` for the tests: a linear congruential generator in [0, 1). */
function seeded(seed: number): () => number {
  let state = seed
  return () => {
    state = (state * 1664525 + 1013904223) % 4294967296
    return state / 4294967296
  }
}

describe('celebratesChannel', () => {
  it('celebrates only the CodelyTV channel', () => {
    expect(celebratesChannel('UC9IKtxn9AIGelnYmwYr0Lxw')).toBe(true)
    expect(celebratesChannel('UCsomeoneelse000000000')).toBe(false)
    expect(celebratesChannel('@codelytv')).toBe(false)
    expect(CODELYTV_CHANNEL_ID).toBe('UC9IKtxn9AIGelnYmwYr0Lxw')
  })
})

describe('confettiPieces', () => {
  it('shoots about 90 pieces from both cannons', () => {
    const pieces = confettiPieces(seeded(1))

    expect(pieces).toHaveLength(90)
    expect(new Set(pieces.map((piece) => piece.side))).toEqual(new Set(['left', 'right']))
    expect(new Set(pieces.map((piece) => piece.shape))).toEqual(new Set(['square', 'strip', 'dot']))
  })

  it('colours every piece from the confetti palette', () => {
    const pieces = confettiPieces(seeded(2))

    for (const piece of pieces) expect(CONFETTI_COLORS).toContain(piece.color)
    expect(CONFETTI_COLORS).toEqual([
      '#3fa168',
      '#5cc085',
      '#f5c542',
      '#4f8ff7',
      '#f1f1f1',
      '#e8743b',
      '#c86bd9',
    ])
  })

  it('starts every piece within 220 ms', () => {
    for (const seed of [3, 4, 5]) {
      for (const piece of confettiPieces(seeded(seed))) {
        expect(piece.delayMs).toBeGreaterThanOrEqual(0)
        expect(piece.delayMs).toBeLessThanOrEqual(220)
      }
    }
  })
})
