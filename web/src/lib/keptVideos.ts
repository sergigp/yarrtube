import type { Video } from '../api/types'

/**
 * Whether unfavoriting `video` gets it removed, with its files, at the next
 * sync: a kept video leaves unless its playlist keeps removed videos and it
 * is downloaded.
 */
export function unfavoriteDeletesKept(
  video: Pick<Video, 'kept' | 'status'>,
  keepsRemovedVideos: boolean,
): boolean {
  return video.kept && !(keepsRemovedVideos && video.status === 'DOWNLOADED')
}
