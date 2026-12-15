import { beforeEach } from 'vitest'
import { PHONE_LANDSCAPE_QUERY } from '@/hooks/useIsPhoneLandscape'
import { REDUCED_MOTION_QUERY } from '@/hooks/usePrefersReducedMotion'

/** The viewport the `matchMedia` stub in `setup.ts` reports; a portrait phone by default. */
export const viewport = { desktop: false, phoneLandscape: false, reducedMotion: false }

/** The `change` listeners registered on the `matchMedia` stub, per query. */
export const mediaListeners = new Map<string, Set<() => void>>()

/** The `change` listeners of `query`, created on first use. */
export function listenersFor(query: string): Set<() => void> {
  let listeners = mediaListeners.get(query)
  if (!listeners) {
    listeners = new Set()
    mediaListeners.set(query, listeners)
  }
  return listeners
}

/** Whether the `matchMedia` stub matches `query` on the current viewport. */
export function matchesQuery(query: string): boolean {
  if (query === PHONE_LANDSCAPE_QUERY) return viewport.phoneLandscape
  if (query === REDUCED_MOTION_QUERY) return viewport.reducedMotion
  return viewport.desktop
}

/** Runs the calling `describe`'s tests on a desktop viewport. */
export function useDesktopViewport(): void {
  beforeEach(() => {
    viewport.desktop = true
  })
}

/** Turns the emulated phone and notifies `matchMedia` change listeners. */
export function rotatePhone(orientation: 'landscape' | 'portrait'): void {
  viewport.phoneLandscape = orientation === 'landscape'
  for (const listeners of mediaListeners.values()) {
    for (const listener of [...listeners]) listener()
  }
}

/** Runs the calling `describe`'s tests with reduced motion preferred. */
export function preferReducedMotion(): void {
  beforeEach(() => {
    viewport.reducedMotion = true
  })
}
