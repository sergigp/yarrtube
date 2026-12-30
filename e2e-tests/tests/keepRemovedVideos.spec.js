import { existsSync } from 'node:fs'
import { join } from 'node:path'
import { test, expect } from '../helpers/fixtures.js'
import { KEEP_PLAYLIST, removeFromPlaylist } from '../helpers/fakeYoutube.js'
import { addPlaylist } from '../helpers/seed.js'
import { chooseHeaderAction } from '../helpers/video.js'

/** Waits for the next `method` response to a URL ending in `suffix`. */
function nextResponse(page, method, suffix) {
  return page.waitForResponse(
    (response) => response.request().method() === method && response.url().endsWith(suffix),
  )
}

/** Syncs from the page header and waits for the request to be accepted. */
async function sync(page) {
  const synced = nextResponse(page, 'POST', '/reconcile')
  await page.getByRole('button', { name: 'Sync', exact: true }).click()
  expect((await synced).ok()).toBe(true)
}

test('keep videos removed from YouTube: a removed video stays kept, and turning it off removes it', async ({
  page,
  fakeYoutube,
}) => {
  const playlist = await addPlaylist(page.request, KEEP_PLAYLIST)
  const [removed] = playlist.videos
  const main = page.locator('main')
  const card = (title) => main.locator('li', { hasText: title }).filter({ has: page.locator('a') })
  const fileOf = (video) => join(process.env.E2E_VIDEOS_DIR, playlist.path, video.filename)
  await page.goto(`/playlists/${encodeURIComponent(playlist.id)}`)

  // Turn the option on from the playlist's settings.
  const editDialog = async () => {
    await chooseHeaderAction(page, 'Edit settings')
    return page.getByRole('dialog', { name: `Edit ${playlist.name} settings` })
  }
  let dialog = await editDialog()
  const keep = dialog.getByRole('checkbox', { name: 'Keep videos removed from YouTube' })
  await expect(keep).not.toBeChecked()
  await keep.check()
  const turnedOn = nextResponse(page, 'PATCH', `/playlists/${encodeURIComponent(playlist.id)}`)
  await dialog.getByRole('button', { name: 'Save' }).click()
  expect((await turnedOn).ok()).toBe(true)
  await dialog.waitFor({ state: 'hidden' })

  // Taken out of the YouTube playlist, the video stays: listed as Kept,
  // with its file, and it plays.
  await removeFromPlaylist(page.request, fakeYoutube, KEEP_PLAYLIST, removed.youtube_id)
  await sync(page)
  await expect(card(removed.title).getByText('Kept')).toBeVisible({ timeout: 30_000 })
  expect(existsSync(fileOf(removed))).toBe(true)
  await card(removed.title).getByRole('link').first().click()
  await expect(page.locator('video')).toHaveAttribute('src', /\.mp4$/)
  await page.goBack()

  // Turned off and confirmed, the next sync removes it, with its file.
  dialog = await editDialog()
  await dialog.getByRole('checkbox', { name: 'Keep videos removed from YouTube' }).uncheck()
  await dialog.getByRole('button', { name: 'Save' }).click()
  await page
    .getByRole('dialog', { name: 'Stop keeping videos removed from YouTube?' })
    .getByRole('button', { name: 'Turn off' })
    .click()
  await dialog.waitFor({ state: 'hidden' })
  await sync(page)
  await expect(main.getByText(removed.title, { exact: true })).toHaveCount(0, { timeout: 30_000 })
  await expect.poll(() => existsSync(fileOf(removed)), { timeout: 30_000 }).toBe(false)
})
