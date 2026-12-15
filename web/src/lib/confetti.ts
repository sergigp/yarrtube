/** The YouTube channel id of CodelyTV, the channel whose page throws confetti. */
export const CODELYTV_CHANNEL_ID = 'UC9IKtxn9AIGelnYmwYr0Lxw'

/** The app's greens plus a few party colours. */
export const CONFETTI_COLORS: readonly string[] = [
  '#3fa168',
  '#5cc085',
  '#f5c542',
  '#4f8ff7',
  '#f1f1f1',
  '#e8743b',
  '#c86bd9',
]

/** How long the confetti stays on the page, fade-out included. */
export const CONFETTI_DURATION_MS = 3000

const PIECE_COUNT = 90
const MAX_DELAY_MS = 220

export interface ConfettiPiece {
  /** The cannon it leaves from: the left or right edge of the content area. */
  side: 'left' | 'right'
  shape: 'square' | 'strip' | 'dot'
  color: string
  /** Start delay, 0–220 ms. */
  delayMs: number
  /** Horizontal drift, in px, positive toward the inside of the page. */
  driftPx: number
  /** How high it is shot up, in px. */
  risePx: number
  /** How far below its launch point it ends, in px. */
  fallPx: number
  /** Total rotation, in degrees. */
  spinDeg: number
  /** Its longest side, in px. */
  sizePx: number
}

/** Whether the channel with this YouTube id gets the confetti. */
export function celebratesChannel(youtubeChannelId: string): boolean {
  return youtubeChannelId === CODELYTV_CHANNEL_ID
}

/** About 90 pieces, split between both cannons; `random` returns [0, 1). */
export function confettiPieces(random: () => number): ConfettiPiece[] {
  const between = (min: number, max: number) => min + random() * (max - min)
  return Array.from({ length: PIECE_COUNT }, (_, index) => {
    const shapeDraw = random()
    return {
      side: index % 2 === 0 ? 'left' : 'right',
      shape: shapeDraw < 0.5 ? 'square' : shapeDraw < 0.85 ? 'strip' : 'dot',
      color: CONFETTI_COLORS[Math.floor(random() * CONFETTI_COLORS.length)],
      delayMs: Math.round(between(0, MAX_DELAY_MS)),
      driftPx: Math.round(between(120, 520)),
      risePx: Math.round(between(220, 520)),
      fallPx: Math.round(between(260, 620)),
      spinDeg: Math.round(between(-900, 900)),
      sizePx: Math.round(between(6, 12)),
    }
  })
}
