import { test, expect } from '../helpers/fixtures.js'
import { addChannel } from '../helpers/seed.js'
import { FRESH_CHANNEL } from '../helpers/fakeYoutube.js'

test('home moods: lists a tagged channel under "Just listen" instead of "Quick watches"', async ({ page, daemon }) => {
  const channel = await addChannel(page.request, FRESH_CHANNEL, { videoLimit: 3 })
  const preferences = await page.request.patch('/api/preferences', {
    data: { ollama_url: daemon.ollamaUrl, ai_enabled: true },
  })
  expect(preferences.ok(), await preferences.text()).toBeTruthy()
  await expect
    .poll(async () => (await (await page.request.get('/api/videos/home')).json()).listen.length, {
      message: 'every video tagged',
      timeout: 30_000,
    })
    .toBe(channel.videos.length)

  await page.goto('/')

  const justListen = page.locator('main section', {
    has: page.getByRole('heading', { name: '🎧 Just listen', exact: true }),
  })
  for (const video of channel.videos) {
    await expect(justListen.getByRole('link', { name: video.title, exact: true })).toBeVisible()
  }
  await expect(justListen.getByText('Good for listening')).toHaveCount(channel.videos.length)
  await expect(page.locator('main').getByRole('heading', { name: 'Quick watches' })).toHaveCount(0)
})
