// Run in Chrome against the exact static directory uploaded to Pages.
const { chromium } = require('playwright-core')
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')

const root = process.env.EDITOR_URL || 'http://127.0.0.1:8942/Simulation/'

// Inspect the composited 3D view, not just the playhead or the saved time.
// The blue and orange meshes occupy opposite halves of the default scene.
async function ballRows(page, mode, frame) {
  const {width, height} = page.viewportSize()
  const center = width / 2 - (mode === 'phone' ? 0 : 20)
  const clip = {x: center - 120, y: 90, width: 240, height: height - 225}
  const png = await page.screenshot({clip, scale: 'css', path: `browser-check/${mode}-ball-${frame}.png`})
  return page.evaluate(async data => {
    const image = new Image()
    image.src = 'data:image/png;base64,' + data
    await image.decode()
    const {width, height} = image
    const ctx = new OffscreenCanvas(width, height).getContext('2d')
    ctx.drawImage(image, 0, 0)
    const pixels = ctx.getImageData(0, 0, width, height).data
    const rows = [[], []]
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const i = 4 * (y * width + x)
        const r = pixels[i], g = pixels[i + 1], b = pixels[i + 2]
        if (x < width / 2 && g > 65 && b > 1.12 * g && b > 2 * r) rows[0].push(y)
        if (x >= width / 2 && r > 90 && r > 1.35 * g && g > 1.6 * b) rows[1].push(y)
      }
    }
    // Taking the median suppresses thin leader lines and axis arrows.
    return rows.map(ys => ys.length > 200 ? ys[Math.floor(ys.length / 2)] : null)
  }, png.toString('base64'))
}

async function checkPlayback(page, mode) {
  const y = page.viewportSize().height - 110
  const toggle = () => {
    if (mode === 'phone') return page.touchscreen.tap(63, y)
    if (mode === 'light') return page.mouse.click(115, y, {delay: 80})
    return page.keyboard.press('Space')
  }
  const frames = [await ballRows(page, mode, 0)]
  assert.ok(frames[0].every(y => y > 0 && y < 130), 'Start at release, not halfway through a bounce')
  await toggle()
  // Reading back a 3x-DPI SwiftShader frame can take over a second.
  // Pause during playback, before the 8.5 s run changes Pause to Replay.
  const start = Date.now()
  for (let i = 1; i <= 5 && Date.now() - start < 2400; i++) {
    await page.waitForTimeout(260)
    frames.push(await ballRows(page, mode, i))
  }
  await toggle()
  await page.waitForTimeout(400)
  const paused = await ballRows(page, mode, 'paused')
  frames.push(paused)
  console.log(mode, 'Rendered ball rows', JSON.stringify(frames))
  for (let i = 0; i < 2; i++) {
    const ys = frames.map(row => row[i])
    assert.ok(ys.every(Number.isFinite), 'Both balls must be visible')
    assert.ok(new Set(ys).size >= 3 && Math.max(...ys) - Math.min(...ys) > 180,
      'Play must visibly move ball ' + i)
  }
  await page.waitForTimeout(350)
  assert.deepEqual(await ballRows(page, mode, 'still'), paused, 'Pause must stop both balls')
  return paused
}

async function test(browser, mode, width, height) {
  const page = await browser.newPage({
    viewport: { width, height },
    colorScheme: mode === 'dark' ? 'dark' : 'light',
    hasTouch: mode === 'phone',
    deviceScaleFactor: mode === 'phone' ? 3 : 1,
  })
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
    if (mode !== 'light') await page.keyboard.press('Control+s')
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
    const size = await page.locator('#scene').evaluate(canvas => {
      const rect = canvas.getBoundingClientRect()
      return [canvas.width, canvas.height, rect.width * devicePixelRatio, rect.height * devicePixelRatio]
    })
    console.log(mode, 'Backing size and expected size', size)
    assert.ok(Math.abs(size[0] - size[2]) <= 1 && Math.abs(size[1] - size[3]) <= 1,
      'Canvas pixels must match the logical viewport and touch coordinates')
    assert.ok(image.length > 20000, 'Expected a rendered canvas')
    const paused = await checkPlayback(page, mode)
    if (mode === 'phone') {
      await page.keyboard.press('End')
      await page.waitForTimeout(400)
      const end = await ballRows(page, mode, 'end')
      assert.ok(end.every(y => y > 430), 'End should put both balls at the floor')
      await page.touchscreen.tap(63, height - 110)
      await page.waitForTimeout(300)
      const replay = await save()
      assert.ok(replay.time > 0 && replay.time < 8, 'Replay should restart the recording')
      console.log(mode, 'Paused rows, end rows and replay time', paused, end, replay.time)
    }
    if (width > 800) {
      const playing = await save()
      assert.equal(playing.objects.length, 4)
      assert.ok(playing.time > 0, 'Play must advance the simulated clock')
      const csv = await fs.readFile(__dirname + '/../../ml/output/motion.csv', 'utf8')
      const [header, ...samples] = csv.trim().split(/\r?\n/)
      assert.deepEqual(playing.table.names, header.split(','))
      assert.equal(playing.table.columns[0].length, samples.length)
      for (const [i, row] of samples.entries()) {
        assert.deepEqual(playing.table.columns.map(col => col[i]), row.split(',').map(Number))
      }
      console.log(mode, 'Verified ML samples:', samples.length)
      await page.keyboard.press('F1')
      await page.waitForTimeout(500)
      const ml = await save()
      assert.equal(ml.time, 0)
      assert.deepEqual(ml.table.names, ['TIME', 'y_true', 'y_pred', 'abs_error'])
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
    const version = await page.locator('script[type="module"]').evaluate(el => new URL(el.src).search)
    assert.ok(version)
    assert.equal(await preview.getAttribute('src'), './editor.png' + version)
    await page.getByRole('button', {name: 'Play recording'}).click()
    await preview.evaluate(image => image.decode())
    assert.equal(await preview.getAttribute('src'), './editor.gif' + version)
    await page.getByRole('button', {name: 'Stop recording'}).click()
    assert.equal(await preview.getAttribute('src'), './editor.png' + version)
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
