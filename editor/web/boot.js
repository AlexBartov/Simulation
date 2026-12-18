const status = document.getElementById('status')
const panel = document.querySelector('main')
const file = document.getElementById('file')
const canvas = document.getElementById('scene')
const version = new URL(import.meta.url).search

function failed(error) {
  console.error(error)
  const noGL = /webgl ?2|getcontext|wgpu surface/i.test(String(error))
  status.textContent = noGL
    ? 'WebGL 2 is unavailable here. Watch the recording below or enable WebGL 2 and retry the interactive editor.'
    : 'The interactive editor could not start. Watch the recording below or retry the editor.'
  canvas.remove()
  panel.hidden = false
  panel.classList.add('preview')
  document.querySelector('progress').hidden = true
  for (const id of ['help', 'title', 'mode']) document.getElementById(id).hidden = false

  const recording = document.getElementById('recording')
  const toggle = document.getElementById('toggle')
  function show(playing) {
    recording.src = (playing ? './editor.gif' : './editor.png') + version
    toggle.textContent = playing ? 'Stop recording' : 'Play recording'
    toggle.onclick = () => show(!playing)
  }
  show(!window.matchMedia('(prefers-reduced-motion: reduce)').matches)
}

window.simulationPick = csv => {
  file.accept = csv ? '.csv' : '.sim,.model,.csv'
  file.value = ''
  file.click()
}

window.simulationSave = (name, text) => {
  const blob = new Blob([text], {type: 'application/octet-stream'})
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = name
  document.body.append(a)
  a.click()
  a.remove()
  setTimeout(() => URL.revokeObjectURL(a.href), 30000)
}

// Some Chromium views report CSS dimensions in devicePixelContentBoxSize.
// eframe divides the backing size by DPR for both layout and hit testing.
// Correct only mismatches after the runner has sized its canvas.
function syncCanvas(repaint) {
  const sync = () => {
    const rect = canvas.getBoundingClientRect()
    const w = Math.round(rect.width * window.devicePixelRatio)
    const h = Math.round(rect.height * window.devicePixelRatio)
    if (!w || !h) return
    if (Math.abs(canvas.width - w) <= 1 && Math.abs(canvas.height - h) <= 1) return
    canvas.width = w
    canvas.height = h
    repaint()
  }
  const observer = new MutationObserver(sync)
  observer.observe(canvas, {attributes: true, attributeFilter: ['width', 'height']})
  sync()
}

async function start() {
  const {default: init, start_editor, open_file, request_repaint} = await import('./simulation.js' + version)
  await init({module_or_path: new URL('./simulation_bg.wasm' + version, import.meta.url)})
  file.onchange = async () => {
    const source = file.files[0]
    if (!source) return
    try {
      open_file(source.name, await source.text())
      canvas.focus()
    } catch (e) {
      window.alert('Could not read ' + source.name + ' · ' + e)
    }
  }
  await start_editor(canvas)
  syncCanvas(request_repaint)
  panel.hidden = true
  canvas.focus()
}

start().catch(failed)
