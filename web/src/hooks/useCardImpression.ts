import { useCallback, useEffect, useRef } from 'react'

const VISIBLE_SHARE = 0.5
const DWELL_MS = 1000

/** Calls `onSeen` once the element has been ≥50% visible for 1 s continuously. */
export function useCardImpression(
  onSeen: (() => void) | undefined,
): (element: Element | null) => void {
  const latest = useRef(onSeen)
  const watched = onSeen !== undefined

  useEffect(() => {
    latest.current = onSeen
  })

  return useCallback(
    (element: Element | null) => {
      if (!element || !watched) {
        return undefined
      }
      let timer: ReturnType<typeof setTimeout> | undefined
      const stop = () => {
        clearTimeout(timer)
        timer = undefined
      }
      const observer = new IntersectionObserver(
        ([entry]) => {
          if (!entry || entry.intersectionRatio < VISIBLE_SHARE) {
            stop()
            return
          }
          timer ??= setTimeout(() => {
            observer.disconnect()
            latest.current?.()
          }, DWELL_MS)
        },
        { threshold: VISIBLE_SHARE },
      )
      observer.observe(element)
      return () => {
        stop()
        observer.disconnect()
      }
    },
    [watched],
  )
}
