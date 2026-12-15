import { test, expect } from '../helpers/fixtures.js'
import { CODELYTV_CHANNEL } from '../helpers/fakeYoutube.js'
import { addChannel } from '../helpers/seed.js'

const CHANNEL_URL = `/channels/${encodeURIComponent(CODELYTV_CHANNEL.handle)}`

test('channel confetti: plays on the CodelyTV channel page, lets clicks through, ends and replays', async ({ page }) => {
  const channel = await addChannel(page.request, CODELYTV_CHANNEL, { videoLimit: 1 })
  const confetti = page.getByLabel('Confetti', { exact: true })

  await test.step('opening the channel page plays the confetti', async () => {
    await page.goto(CHANNEL_URL)
    await expect(page.getByRole('heading', { name: channel.name })).toBeVisible()
    await expect(confetti).toBeAttached()
    await expect(confetti.locator('span')).toHaveCount(90)
  })

  await test.step('the page stays usable while it plays', async () => {
    // Playwright fails the click if the overlay intercepts the pointer.
    await page.getByRole('button', { name: `More actions for ${channel.name}` }).click()
    await expect(page.getByRole('menu')).toBeVisible()
    await page.keyboard.press('Escape')
  })

  await test.step('it ends by itself', async () => {
    await expect(confetti).toHaveCount(0, { timeout: 5_000 })
  })

  await test.step('going home and back plays it again', async () => {
    await page.goto('/')
    await expect(confetti).toHaveCount(0)
    await page.getByRole('link', { name: new RegExp(channel.name) }).first().click()
    await expect(confetti).toBeAttached()
  })
})
