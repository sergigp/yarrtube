import type { PlayOrigin } from '@/api/types'

/** A page a video is watched on. */
export type WatchPage = 'channel' | 'playlist' | 'category' | 'favorites'

/** Navigation state a link carries so the page it opens knows where the play came from. */
export interface PlayOriginState {
  playOrigin: PlayOrigin
}

export function playOriginOf(
  _state: unknown,
  page: WatchPage,
  _pickedWhileSelected: boolean,
): PlayOrigin {
  return { origin: page }
}

/** The watching page at `pathname`. */
export function watchPageOf(_pathname: string): WatchPage {
  return 'channel'
}
