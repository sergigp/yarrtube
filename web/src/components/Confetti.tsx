import { useEffect, useState, type CSSProperties } from 'react'
import { usePrefersReducedMotion } from '@/hooks/usePrefersReducedMotion'
import { CONFETTI_DURATION_MS, confettiPieces, type ConfettiPiece } from '@/lib/confetti'

/** A one-shot confetti overlay over its positioned parent; never intercepts pointer input. */
export function Confetti() {
  const reducedMotion = usePrefersReducedMotion()
  const [pieces] = useState(() => confettiPieces(Math.random))
  const [done, setDone] = useState(false)

  useEffect(() => {
    const timer = setTimeout(() => setDone(true), CONFETTI_DURATION_MS)
    return () => clearTimeout(timer)
  }, [])

  if (reducedMotion || done) return null

  return (
    <div
      role="img"
      aria-label="Confetti"
      aria-hidden="true"
      className="pointer-events-none absolute inset-0 z-50 overflow-hidden"
    >
      {pieces.map((piece, index) => (
        <span
          key={index}
          className={`confetti-piece absolute bottom-[20%] ${piece.side === 'left' ? 'left-0' : 'right-0'}`}
          style={pieceStyle(piece)}
        />
      ))}
    </div>
  )
}

function pieceStyle(piece: ConfettiPiece): CSSProperties {
  const sign = piece.side === 'left' ? 1 : -1
  const width = piece.shape === 'strip' ? piece.sizePx * 0.4 : piece.sizePx
  const height = piece.shape === 'dot' ? piece.sizePx : piece.shape === 'strip' ? piece.sizePx * 1.6 : piece.sizePx
  return {
    width,
    height,
    backgroundColor: piece.color,
    borderRadius: piece.shape === 'dot' ? '9999px' : piece.shape === 'strip' ? 1 : 2,
    animation: `confetti-cannon ${CONFETTI_DURATION_MS}ms linear ${piece.delayMs}ms both`,
    '--confetti-dx': `${sign * piece.driftPx}px`,
    '--confetti-rise': `${-piece.risePx}px`,
    '--confetti-fall': `${piece.fallPx}px`,
    '--confetti-spin': `${piece.spinDeg}deg`,
  } as CSSProperties
}
