const status = document.getElementById('status')
const panel = document.querySelector('main')
const file = document.getElementById('file')
const canvas = document.getElementById('scene')

function failed(error) {
  console.error(error)
  panel.hidden = false
  status.textContent = 'Could not load the editor. ' + (error?.message || String(error))
  document.querySelector('progress').hidden = true
  document.getElementById('help').hidden = false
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

async function start() {
  const {default: init, start_editor, open_file} = await import('./simulation.js')
  await init()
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
  const gl = new URLSearchParams(location.search).get('renderer') === 'gl'
  await start_editor(canvas, gl)
  panel.hidden = true
  canvas.focus()
}

start().catch(failed)
