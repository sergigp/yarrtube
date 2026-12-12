import type { PlayOrigin } from '@/api/types'

/** A page a video is watched on. */
export type WatchPage = 'channel' | 'playlist' | 'category' | 'favorites'

/** Navigation state a link carries so the page it opens knows where the play came from. */
export interface PlayOriginState {
  playOrigin: PlayOrigin
}

/**
 * Where playing the selected video on `page` started from: the queue when it
 * was picked while another was selected, else what the link that opened the
 * page said (`state`), else the page.
 */
export function playOriginOf(
  state: unknown,
  page: WatchPage,
  pickedWhileSelected: boolean,
): PlayOrigin {
  if (pickedWhileSelected) {
    return { origin: 'queue' }
  }
  return (state as PlayOriginState | null)?.playOrigin ?? { origin: page }
}

/** The watching page at `pathname`. */
export function watchPageOf(pathname: string): WatchPage {
  if (pathname.startsWith('/channels/')) {
    return 'channel'
  }
  if (pathname.startsWith('/playlists/')) {
    return 'playlist'
  }
  return pathname.startsWith('/categories/') ? 'category' : 'favorites'
}
