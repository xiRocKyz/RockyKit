import { chromium } from 'playwright-core'
import { preview } from 'vite'

const server = await preview({ preview: { host: '127.0.0.1', port: 0 } })
const origin = 'http://127.0.0.1:' + server.httpServer.address().port
let browser
try {
  browser = await chromium.launch(
    process.env.BROWSER_PATH
      ? { executablePath: process.env.BROWSER_PATH }
      : { channel: 'msedge' },
  )
  const context = await browser.newContext({
    viewport: { width: 1180, height: 820 },
    reducedMotion: 'no-preference',
  })
  const page = await context.newPage()
  const firstPaint = []
  for (let run = 0; run < 8; run++) {
    await page.goto(origin)
    await page.getByRole('heading', { name: 'Workbench', level: 1 }).waitFor()
    firstPaint.push(
      await page.evaluate(async () => {
        while (!performance.getEntriesByName('first-contentful-paint').length) {
          await new Promise((resolve) => requestAnimationFrame(resolve))
        }
        return performance.getEntriesByName('first-contentful-paint')[0]
          .startTime
      }),
    )
  }
  const frames = await page.evaluate(async () => {
    const intervals = []
    let previous = await new Promise((resolve) =>
      requestAnimationFrame(resolve),
    )
    for (let i = 0; i < 96; i++) {
      if (i % 16 === 0)
        document.querySelector('button[aria-label="Toggle navigation"]').click()
      const now = await new Promise((resolve) => requestAnimationFrame(resolve))
      intervals.push(now - previous)
      previous = now
    }
    return intervals.sort((a, b) => a - b)
  })
  const percentile = (values, p) =>
    Number(values[Math.ceil(p * values.length) - 1].toFixed(2))
  console.log(
    JSON.stringify(
      {
        browser: browser.version(),
        firstNavigationFcpMs: firstPaint[0],
        repeatNavigationMedianFcpMs: percentile(
          firstPaint.slice(1).sort((a, b) => a - b),
          0.5,
        ),
        railTransitionFrameIntervalMs: {
          median: percentile(frames, 0.5),
          p95: percentile(frames, 0.95),
          max: percentile(frames, 1),
        },
      },
      null,
      2,
    ),
  )
} finally {
  await browser?.close()
  await new Promise((resolve) => server.httpServer.close(resolve))
}
