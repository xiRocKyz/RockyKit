import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { chromium } from 'playwright-core'
import { preview } from 'vite'

// Exercise the production assets on an ephemeral loopback port.
const server = await preview({
  preview: { host: '127.0.0.1', port: 0, open: false },
})
const origin = 'http://127.0.0.1:' + server.httpServer.address().port
let browser
try {
  browser = await chromium.launch(
    process.env.BROWSER_PATH
      ? { executablePath: process.env.BROWSER_PATH }
      : { channel: 'msedge' },
  )
  const page = await browser.newPage({
    viewport: { width: 1180, height: 820 },
    colorScheme: 'light',
  })
  const errors = [],
    external = []
  page.on('pageerror', (e) => errors.push(e.message))
  page.on('request', (req) => {
    if (new URL(req.url()).origin !== origin) external.push(req.url())
  })
  async function checkAccessibility() {
    await page.addScriptTag({
      path: createRequire(import.meta.url).resolve('axe-core/axe.min.js'),
    })
    const violations = await page.evaluate(async () => {
      const { violations } = await window.axe.run(document, {
        runOnly: {
          type: 'tag',
          values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'],
        },
      })
      return violations.map((v) => ({
        rule: v.id,
        selectors: v.nodes.map((node) => node.target),
      }))
    })
    assert.deepEqual(violations, [])
  }
  await page.goto(origin)
  const button = (name) => page.getByRole('button', { name, exact: true })
  const heading = (name) =>
    page.getByRole('heading', { name, exact: true, level: 1 }).waitFor()
  const command = async (name) => {
    await page.keyboard.press('Control+k')
    await page.getByRole('combobox', { name: 'Search commands' }).fill(name)
    await page.keyboard.press('Enter')
  }
  await heading('Workbench')
  assert.equal(await page.title(), 'RockyKit')
  await page.getByRole('heading', { name: 'Contrast meter' }).waitFor()
  await page.screenshot({
    path: join(tmpdir(), 'rockykit-home.png'),
    animations: 'disabled',
  })
  await checkAccessibility()
  await button('Next preview').click()
  await page.getByRole('heading', { name: 'JSON formatter' }).waitFor()
  await button('Previous preview').click()
  await button('Open tool').click()
  await heading('Contrast meter')
  await button('Close Contrast meter').click()
  await heading('Workbench')
  await page.getByLabel('Filter tools').fill('wcag')
  assert.equal(await page.locator('.toolrow').count(), 1)
  await button('Pin Contrast meter').click()
  await page.getByTitle('Pinned tools', { exact: true }).click()
  await heading('Pinned tools')
  assert.equal(await page.locator('.toolrow').count(), 1)
  await command('Contrast meter')
  await heading('Contrast meter')
  await page.getByLabel('Foreground', { exact: true }).fill('#000000')
  await page.getByLabel('Background', { exact: true }).fill('#ffffff')
  assert.match(await page.locator('.bigvalue').innerText(), /21.00/)
  await button('Swap colours').click()
  assert.equal(
    await page.getByLabel('Foreground', { exact: true }).inputValue(),
    '#ffffff',
  )
  await command('Word counter')
  await page.getByLabel('Source text').fill('Hello local world')
  assert.match(
    await page.locator('.toolpage:visible .output').innerText(),
    /Words\s+3/,
  )
  await command('JSON formatter')
  await page.getByLabel('JSON input').fill('{"n": 9007199254740993}')
  await button('Compact').click()
  assert.equal(
    await page.locator('pre:visible').innerText(),
    '{"n":9007199254740993}',
  )
  await page.getByLabel('JSON input').fill('{')
  await page.getByText('Check the JSON syntax', { exact: false }).waitFor()
  await command('Number bases')
  await page.getByLabel('Source base').selectOption('16')
  await page.getByLabel('Integer', { exact: true }).fill('FF')
  assert.match(await page.locator('pre:visible').innerText(), /Decimal  255/)
  await command('Type scale')
  await page.getByLabel('Size (px)', { exact: true }).fill('32')
  assert.equal(await page.locator('pre:visible').innerText(), '2 rem')
  await command('Base64 codec')
  await page.getByLabel('UTF-8 text').fill('hello')
  assert.equal(await page.locator('pre:visible').innerText(), 'aGVsbG8=')
  await button('Word counter').click()
  assert.equal(
    await page.getByLabel('Source text').inputValue(),
    'Hello local world',
  )
  await button('Back').click()
  await heading('Base64 codec')
  await button('Forward').click()
  await heading('Word counter')
  await button('Close Word counter').click()
  await heading('Base64 codec')
  await command('Use dark theme')
  assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark')
  await page.getByTitle('Settings', { exact: true }).click()
  await page.getByLabel('Motion', { exact: true }).selectOption('disabled')
  assert.equal(
    await page.locator('html').getAttribute('data-motion'),
    'disabled',
  )
  await page.reload()
  await heading('Workbench')
  assert.equal(await page.locator('html').getAttribute('data-theme'), 'dark')
  assert.equal(await button('Unpin Contrast meter').count(), 1)
  assert.ok(
    !(await page.evaluate(() => JSON.stringify(localStorage))).includes(
      'Hello local world',
    ),
  )
  await page.setViewportSize({ width: 720, height: 540 })
  const rail = page.locator('.rail')
  const narrowWidth = (await rail.boundingBox()).width
  await button('Toggle navigation').click()
  assert.ok((await rail.boundingBox()).width > narrowWidth)
  await button('Toggle navigation').click()
  await page.screenshot({
    path: join(tmpdir(), 'rockykit-dark.png'),
    animations: 'disabled',
  })
  await checkAccessibility()
  assert.ok(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  )
  await page.keyboard.press('Control+k')
  await page.getByRole('combobox', { name: 'Search commands' }).fill('zzzzzzz')
  await page.getByText('No matching commands.').waitFor()
  await page.keyboard.press('Escape')
  assert.equal(await page.getByRole('dialog').count(), 0)
  await page.evaluate(() => localStorage.setItem('rockykit.settings.v1', '{'))
  await page.reload()
  await heading('Workbench')
  assert.equal(await page.locator('html').getAttribute('data-theme'), 'light')
  assert.deepEqual(errors, [])
  assert.deepEqual(external, [])
  console.log(
    'Passed six workspaces, palette, navigation, themes, pin persistence, storage recovery and local-only requests.',
  )
} finally {
  await browser?.close()
  await new Promise((resolve) => server.httpServer.close(resolve))
}
