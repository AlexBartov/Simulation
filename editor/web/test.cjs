// Run in Chrome against the exact static directory uploaded to Pages.
const { chromium } = require('playwright-core')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')

const root = process.env.EDITOR_URL || 'http://127.0.0.1:8942/Simulation/'
async function test(browser, mode, width, height) {
  const page = await browser.newPage({ viewport: { width, height }, colorScheme: mode === 'dark' ? 'dark' : 'light', hasTouch: mode === 'phone' })
  const errors = []
  const modules = new Map()
  page.on('request', request => {
    const url = new URL(request.url())
    modules.set(url.pathname.split('/').pop(), url.searchParams.get('v'))
  })
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', m => {
    if (m.type() === 'error' || m.type() === 'warning') console.log(mode, m.text().slice(0, 500))
  })
  const capture = async name => page.screenshot({path: 'browser-check/' + mode + '-' + name + '.png'})
  const save = async () => {
    const event = page.waitForEvent('download', {timeout: 10000})
    if (mode === 'dark') await page.keyboard.press('Control+s')
    else await page.mouse.click(332, 22, {delay: 100})
    const download = await event
    console.log(mode, download.suggestedFilename())
    const file = await fs.readFile(await download.path(), 'utf8')
    return JSON.parse(file)
  }
  try {
    await page.goto(root)
    await page.waitForFunction(() => document.querySelector('progress').offsetWidth === 0, null, {timeout: 30000})
    assert.ok(await page.locator('main').isHidden(), await page.locator('#status').textContent())
    const version = modules.get('boot.js')
    assert.ok(version, 'Missing loader cache key')
    assert.equal(modules.get('simulation.js'), version)
    assert.equal(modules.get('simulation_bg.wasm'), version)
    await page.waitForTimeout(1000)
    const image = await capture('initial')
    assert.ok(image.length > 20000, 'Expected a rendered canvas')
    if (width > 800) {
      await page.keyboard.press('Space')
      await page.waitForTimeout(1200)
      await page.keyboard.press('Space')
      await page.waitForTimeout(400)
      const playing = await save()
      assert.equal(playing.objects.length, 4)
      assert.ok(playing.time > 2.5, 'Play must advance the simulated clock')
      await page.keyboard.press('F3')
      await page.waitForTimeout(800)
      await capture('springs')
      const springs = await save()
      assert.equal(springs.objects.length, 8)
      await page.locator('#file').setInputFiles({
        name: 'new.csv', mimeType: 'text/csv',
        buffer: Buffer.from('TIME,left,right\n0,1,2\n1,2,1')
      })
      await page.waitForTimeout(600)
      const replaced = await save()
      assert.deepEqual(replaced.table.columns[1], [1, 2])
      await page.locator('#file').setInputFiles({
        name: 'again.sim', mimeType: 'application/json',
        buffer: Buffer.from(JSON.stringify(springs))
      })
      await page.waitForTimeout(600)
      assert.deepEqual((await save()).objects, springs.objects)
    }
    assert.deepEqual(errors, [])
  } finally {
    console.log(mode, await page.locator('main').isHidden() ? 'Editor loaded' : await page.locator('#status').textContent(), errors)
    await capture('end')
    await page.close()
  }
}

async function checkRecording() {
  const browser = await chromium.launch({executablePath: process.env.CHROME_BIN, args: ['--disable-webgl']})
  try {
    const page = await browser.newPage({reducedMotion: 'reduce', viewport: {width: 390, height: 825}})
    await page.goto(root)
    const preview = page.locator('#recording')
    await preview.waitFor({state: 'visible', timeout: 30000})
    await preview.evaluate(image => image.decode())
    assert.equal(await preview.getAttribute('src'), './editor.png')
    await page.getByRole('button', {name: 'Play recording'}).click()
    await preview.evaluate(image => image.decode())
    assert.equal(await preview.getAttribute('src'), './editor.gif')
    await page.getByRole('button', {name: 'Stop recording'}).click()
    assert.equal(await preview.getAttribute('src'), './editor.png')
    console.log('Recording available without WebGL')
  } finally {
    await browser.close()
  }
}

async function main() {
  await fs.mkdir('browser-check', { recursive: true })
  console.log('Opening', root)
  const browser = await chromium.launch({
    executablePath: process.env.CHROME_BIN,
    args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader']
  })
  try {
    for (const [mode, width, height] of [['light', 1280, 820], ['dark', 1280, 820], ['phone', 390, 825]]) {
      try {
        await test(browser, mode, width, height)
      } catch (e) {
        console.error(mode, e)
        process.exitCode = 1
      }
    }
  } finally {
    await browser.close()
  }
  await checkRecording()
}

main().catch(e => { console.error(e); process.exitCode = 1 })
