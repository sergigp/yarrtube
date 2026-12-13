import { test, expect } from '../helpers/fixtures.js'
import { addChannel } from '../helpers/seed.js'
import { FRESH_CHANNEL } from '../helpers/fakeYoutube.js'

/** The first response to a `POST` to a path matching `pattern`. */
function posted(page, pattern) {
  return page.waitForResponse(
    (response) => response.request().method() === 'POST' && pattern.test(new URL(response.url()).pathname),
  )
}

/** Watches `video` to its end, as the channel's page would report it. */
async function watch(request, video) {
  const started = await request.post(`/api/videos/${video.id}/plays`, { data: { origin: 'channel' } })
  expect(started.ok(), await started.text()).toBeTruthy()
  const { id } = await started.json()
  const progress = await request.post(`/api/videos/${video.id}/progress`, {
    data: { position_seconds: video.duration_seconds, was_watched: false, play_id: id },
  })
  expect(await progress.json()).toEqual({ watched: true })
}

test('home recommendations: shows a fresh video of a watched channel first in New for you and records its impression and play', async ({ page }) => {
  const channel = await addChannel(page.request, FRESH_CHANNEL, { videoLimit: 3 })
  const [fresh, ...older] = ['Fresh out of the shell', 'Three days on the leaf', 'Four days on the leaf'].map(
    (title) => channel.videos.find((video) => video.title === title),
  )
  for (const video of older) {
    await watch(page.request, video)
  }

  const impression = posted(page, /^\/api\/home\/visits\/\d+\/impressions$/)
  await page.goto('/')
  const newForYou = page.locator('main section', {
    has: page.getByRole('heading', { name: 'New for you', exact: true }),
  })
  const card = newForYou.getByRole('listitem').first()
  await expect(card.getByRole('link', { name: fresh.title })).toBeVisible()
  await expect(card.getByText(`You watch most of ${channel.name}'s videos`)).toBeVisible()
  expect((await impression).status()).toBe(204)

  const play = posted(page, new RegExp(`^/api/videos/${fresh.id}/plays$`))
  await card.getByRole('link', { name: fresh.title }).click()
  await page.locator('video').evaluate(async (element) => {
    element.muted = true
    await element.play()
  })
  const response = await play
  expect(response.ok()).toBeTruthy()
  expect(response.request().postDataJSON()).toMatchObject({ origin: 'home', row: 'new_for_you', position: 0 })
  const { id: playId } = await response.json()
  // Only a played second is sure to have been captured for the report.
  await expect.poll(() => page.locator('video').evaluate((element) => element.currentTime)).toBeGreaterThan(1)
  const progress = posted(page, new RegExp(`^/api/videos/${fresh.id}/progress$`))
  // A video still playing when its channel is deleted reports its progress to
  // a video that is gone.
  await page.getByRole('link', { name: 'Yarrtube', exact: true }).click()
  await expect(page.locator('video')).toHaveCount(0)
  expect((await progress).request().postDataJSON()).toMatchObject({
    play_id: playId,
    played_seconds: expect.any(Number),
  })

  await page.getByRole('banner').getByRole('button', { name: 'Settings' }).click()
  await page.getByRole('menuitem', { name: 'Settings', exact: true }).click()
  await page.getByRole('link', { name: 'Home insights' }).click()
  await expect(
    page.getByText(
      'Not enough data yet: the home had 1 visit in the last 8 weeks. Hit rates show from 5 visits.',
    ),
  ).toBeVisible()
})
