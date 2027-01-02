import { expect } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

// The fake YouTube's world (see fake-youtube/catalogue.json), for specs to
// use by name instead of hardcoding ids and titles.
const CATALOGUE = JSON.parse(
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', 'fake-youtube', 'catalogue.json'), 'utf8'),
)

function playlist(id) {
  return CATALOGUE.playlists.find((candidate) => candidate.id === id)
}

/** The golden-path playlist, holding one regular video. */
export const PLAYLIST = playlist('PLyarrtubeFixtureTest')
/** Its video downloads for about 8 seconds. */
export const SLOW_PLAYLIST = playlist('PLyarrtubeFixtureSlow')
/** Its video's download always fails. */
export const BROKEN_PLAYLIST = playlist('PLyarrtubeFixtureBroken')
/** Six regular videos, for a list longer than a phone's screen. */
export const LONG_PLAYLIST = playlist('PLyarrtubeFixtureLong')
/** An upcoming premiere, then a regular video. */
export const PREMIERE_PLAYLIST = playlist('PLyarrtubeFixturePremiere')
/** 16 empty playlists, enough for the search boxes to show. */
export const SEARCH_PLAYLISTS = CATALOGUE.playlists.filter((candidate) => candidate.id.startsWith('PLyarrtubeFixtureSearch'))
/** Two videos, for specs that take one out of the playlist (see `removeFromPlaylist`). */
export const KEEP_PLAYLIST = playlist('PLyarrtubeFixtureKeep')
/** Two videos, newest first. */
export const CHANNEL = CATALOGUE.channels[0]
/** Videos published 20 hours, 3 days and 4 days ago, newest first. */
export const FRESH_CHANNEL = CATALOGUE.channels[1]
/** One video; its YouTube channel id is CodelyTV's, under another handle, so the confetti spec proves the id match. */
export const CODELYTV_CHANNEL = CATALOGUE.channels[2]

/**
 * Takes `videoId` out of the fake YouTube's listing of `playlist`, as if its
 * owner removed it, until `restorePlaylists`. The stub is shared by every
 * worker: only a playlist no other spec adds should be changed. Pass the
 * test's `fakeYoutube` fixture, which restores it when the test ends.
 */
export async function removeFromPlaylist(request, fakeYoutube, playlist, videoId) {
  fakeYoutube.changed = true
  const response = await request.post(
    `http://localhost:${process.env.E2E_YOUTUBE_STUB_PORT}/__remove?playlist=${playlist.id}&video=${videoId}`,
  )
  expect(response.ok()).toBeTruthy()
}

/** Undoes every `removeFromPlaylist` (the `fakeYoutube` fixture does it after a test). */
export async function restorePlaylists(request) {
  const response = await request.post(`http://localhost:${process.env.E2E_YOUTUBE_STUB_PORT}/__reset`)
  expect(response.ok()).toBeTruthy()
}
