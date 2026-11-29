import { api, refreshPlaylists } from './api.js'
import { ui, player, toast, go, openMenu, ask, splitArtists } from './state.svelte.js'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'
import { chooseQuality, savedTier, pick } from './quality.js'

export async function like(t) {
  const on = await api.toggleLike(t)
  if (on) ui.liked[t.id] = true
  else delete ui.liked[t.id]
}

export function canDownload(t) {
  return !!(t.downloadable && t.formats?.length)
}

export async function download(t, kind = null) {
  if (!canDownload(t)) return toast('El artista solo permite escucharla en streaming')
  ui.downloads[t.id] = { id: t.id, title: t.title, artist: t.artist, format: kind || t.formats[0].label, received: 0, total: null, state: 'queued' }
  try {
    await api.download(t, kind)
  } catch {
    delete ui.downloads[t.id]
  }
}

async function tierFor(tracks) {
  const saved = savedTier()
  if (saved && saved !== 'ask') return saved
  return chooseQuality(tracks)
}

export async function downloadAll(tracks) {
  const todo = tracks.filter((t) => !t.live && !isLocalTrack(t))
  if (!todo.length) return toast('Ya está todo descargado')
  if (ui.scanning) return toast('Ya estoy buscando otras canciones, espera un momento')
  ui.scanning = { done: 0, total: todo.length }
  let found
  try {
    found = await api.freeVersions(todo)
  } catch {
    ui.scanning = null
    return
  }
  ui.scanning = null
  const pairs = todo.map((t, i) => [t, found[i]]).filter(([, f]) => f)
  const online = todo.length - pairs.length
  if (!pairs.length) return toast(`Ninguna tiene versión gratis para descargar; ${online} se escuchan en línea`)
  const tier = await tierFor(pairs.map(([, f]) => f))
  if (!tier) return
  toast(`Descargando ${pairs.length}${online ? ` · ${online} solo se pueden escuchar en línea` : ''}`)
  let next = 0
  const worker = async () => {
    while (next < pairs.length) {
      const [orig, free] = pairs[next++]
      const f = pick(free, tier)?.f
      ui.downloads[orig.id] = { id: orig.id, title: orig.title, artist: orig.artist, format: f?.label || '', received: 0, total: null, state: 'queued' }
      try {
        const t = await api.downloadAs(orig, free, f?.label || null)
        if (t.localPath) ui.local[orig.id] = t.localPath
        if (ui.downloads[orig.id]?.state !== 'done') delete ui.downloads[orig.id]
      } catch {
        delete ui.downloads[orig.id]
      }
    }
  }
  await Promise.all([worker(), worker()])
}

function isLocalTrack(t) {
  return !!(ui.local[t.id] || t.localPath)
}

export async function smartDownload(event, tracks) {
  const list = (Array.isArray(tracks) ? tracks : [tracks]).filter(canDownload)
  if (!list.length) return toast('El artista solo permite escuchar este álbum en streaming')
  const tier = await tierFor(list)
  if (!tier) return
  for (const t of list) {
    const f = pick(t, tier)?.f
    if (f) download(t, f.label)
  }
  toast(list.length > 1 ? `Descargando ${list.length} canciones` : `Descargando ${list[0].title}`)
}

export async function newPlaylist(tracks = []) {
  const name = await ask('Nueva playlist', `Playlist ${ui.playlists.length + 1}`, 'Crear')
  if (!name?.trim()) return
  const id = await api.playlistCreate(name.trim(), tracks)
  await refreshPlaylists()
  toast(`Creada: ${name.trim()}`)
  return id
}

export async function importSpotify() {
  const link = await ask('Pega el link de una playlist de Spotify o YouTube Music', '', 'Importar')
  if (!link?.trim()) return
  ui.importing = { done: 0, total: 0 }
  try {
    const r = await api.importSpotify(link.trim())
    await refreshPlaylists()
    go('playlist', r.playlistId)
    const parts = [`${r.free} gratis para descargar`, `${r.youtube} desde YouTube`]
    if (r.missing.length) parts.push(`${r.missing.length} sin encontrar`)
    toast(`«${r.name}»: ${parts.join(', ')}`)
  } catch {
  } finally {
    ui.importing = null
  }
}

export function playlistItems(tracks) {
  return [
    { label: 'Nueva playlist', icon: 'plus', action: () => newPlaylist(tracks) },
    ...ui.playlists.map((p) => ({
      label: p.name,
      icon: 'list',
      action: async () => {
        await api.playlistAdd(p.id, tracks)
        await refreshPlaylists()
        toast(`Añadida a ${p.name}`)
      }
    }))
  ]
}

export async function playFromSearch(t) {
  if (player.track?.id === t.id) return api.toggle()
  await api.play([t], 0)
  if (t.live) return
  try {
    const more = await api.radioTracks(t)
    if (more.length && player.track?.id === t.id) await api.enqueue(more)
  } catch {}
}

export async function startRadio(t) {
  toast('Buscando música parecida…')
  try {
    const n = await api.startRadio(t)
    toast(n ? `Radio de ${t.artist}: ${n} canciones` : 'No encontré canciones parecidas')
  } catch (e) {
    toast(String(e))
  }
}

export function trackMenu(event, t, extra = []) {
  const items = [
    !t.live ? { label: 'Iniciar radio', icon: 'radio', action: () => startRadio(t) } : null,
    { label: 'Reproducir a continuación', icon: 'next', action: () => api.playNext(t).then(() => toast('Sonará a continuación')) },
    { label: 'Añadir a la cola', icon: 'queue', action: () => api.enqueue([t]).then(() => toast('Añadida a la cola')) },
    { label: 'Añadir a playlist', icon: 'list', sub: () => playlistItems([t]) },
    ui.local[t.id] || t.localPath
      ? { label: 'Mostrar en carpeta', icon: 'folder', action: () => revealItemInDir(ui.local[t.id] || t.localPath) }
      : canDownload(t)
        ? { label: 'Descargar', icon: 'download', action: (e) => smartDownload(e, t) }
        : { label: 'Solo streaming', icon: 'download', disabled: true },
    t.albumId ? { label: 'Ir al álbum', icon: 'disc', action: () => go('album', t.albumId) } : null,
    ...(t.artist && !t.live ? (splitArtists(t.artist).length > 1 ? splitArtists(t.artist).map((a) => ({ label: `Ir a ${a}`, icon: 'mic', action: () => go('artist', a) })) : [{ label: 'Ir al artista', icon: 'mic', action: () => go('artist', t.artist) }]) : []),
    t.source === 'youtube' ? { label: 'Copiar link', icon: 'list', action: () => copyLink(t) } : null,
    t.license ? { label: 'Ver licencia', icon: 'info', action: () => openLicense(t.license) } : null,
    ...extra
  ].filter(Boolean)
  openMenu(event, items)
}

export async function copyLink(t) {
  const url = `https://music.youtube.com/watch?v=${t.stream_url || t.streamUrl}`
  try {
    await navigator.clipboard.writeText(url)
    toast('Link copiado')
  } catch {
    toast(url)
  }
}

export function openLicense(l) {
  if (/^https?:\/\//.test(l)) openUrl(l)
  else toast(l)
}

export async function outputMenu(e) {
  const ev = { clientX: e.clientX, clientY: e.clientY, currentTarget: e.currentTarget }
  const remote = !!player.device
  const goHere = async () => {
    await api.switchTo('here')
    toast(ui.settings.mobile ? 'Ahora suena en este celular' : 'Ahora suena en esta PC')
  }
  if (ui.settings.mobile) {
    const linked = !!(ui.settings.pc_server || ui.settings.pc_code)
    const items = [{ label: `${remote ? '' : '✓ '}Este celular · bocina, audífonos o Bluetooth`, icon: 'volume', action: async () => { if (remote) await goHere(); else api.systemOutputs() } }]
    if (linked) {
      const d = await api.devices().catch(() => null)
      const out = d?.outputs
      const pc = d?.peer?.name || 'Tu PC'
      if (out) {
        const pick = async (id, name) => {
          if (!remote) await api.switchTo('peer')
          await api.pcCall('cmd', { c: 'output', id, name })
          toast(`Ahora suena en ${pc}${name ? ` · ${name}` : ''}`)
        }
        items.push({ label: `${remote && !out.current ? '✓ ' : ''}${pc} · predeterminada`, icon: 'output', action: () => pick(null, null) })
        for (const o of out.list) items.push({ label: `${remote && out.current === o.id ? '✓ ' : ''}${pc} · ${o.name}`, icon: 'output', action: () => pick(o.id, o.name) })
      } else items.push({ label: `${pc} · no responde ahorita`, icon: 'output', action: () => toast('Abre Yokisfy en tu PC y revisa que tenga internet') })
    }
    return openMenu(ev, items)
  }
  const [r, tv, d] = await Promise.all([api.audioOutputs(), api.tvCurrent().catch(() => null), api.devices().catch(() => null)])
  const findTv = async () => {
    toast('Buscando teles en tu casa…')
    const list = await api.tvList()
    if (!list.length) return toast('No encontré teles. Revisa que la tele esté prendida y en el mismo Wi‑Fi que la PC')
    openMenu(ev, list.map((t) => ({ label: t.name, icon: 'output', action: async () => { if (remote) await api.switchTo('here'); await api.tvConnect(t); toast(`Sonando en ${t.name}`) } })))
  }
  const pick = async (id, name) => {
    if (remote) await api.switchTo('here')
    await api.setAudioOutput(id, name)
    toast(name ? `Sonando en ${name}` : 'Sonando en la salida de Windows')
  }
  const items = [
    { label: `${!remote && !r.current ? '✓ ' : ''}Esta PC · predeterminada de Windows`, icon: 'volume', action: () => pick(null, null) },
    ...r.list.map((o) => ({ label: `${!remote && r.current === o.id ? '✓ ' : ''}Esta PC · ${o.name}`, icon: 'volume', action: () => pick(o.id, o.name) })),
    tv ? { label: `✓ ${tv.name} · dejar de mandar a la tele`, icon: 'output', action: async () => { await api.tvDisconnect(); toast('Volvió a sonar en la PC') } } : { label: 'Mandar a la tele…', icon: 'output', action: findTv }
  ]
  if (d?.peer) items.push({ label: `${remote ? '✓ ' : ''}${d.peer.name}`, icon: 'output', action: async () => { if (remote) return; await api.switchTo('peer'); toast(`Ahora suena en ${d.peer.name}`) } })
  else items.push({ label: 'Tu celular · abre Yokisfy en él para verlo aquí', icon: 'output', action: () => toast('Une tu celular con el código de Ajustes y ábrelo') })
  openMenu(ev, items)
}
