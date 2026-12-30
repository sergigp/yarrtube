import type { Video } from '../api/types'

/** Whether unfavoriting `video` gets it removed, with its files, at the next sync. */
export function unfavoriteDeletesKept(
  video: Pick<Video, 'kept' | 'status'>,
  keepsRemovedVideos: boolean,
): boolean {
  void keepsRemovedVideos
  return video.kept
}
