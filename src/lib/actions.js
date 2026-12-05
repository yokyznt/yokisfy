import { api, refreshPlaylists } from './api.js'
import { ui, player, toast, go, openMenu, ask, splitArtists, livePos } from './state.svelte.js'
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener'

export async function like(t) {
  const on = await api.toggleLike(t)
  if (on) ui.liked[t.id] = true
  else delete ui.liked[t.id]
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
    const parts = [`${r.free + r.youtube} encontradas`]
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
    if (more.length && player.track?.id === t.id) await api.enqueue(more, true)
  } catch {}
}

export async function startRadio(t) {
  toast('Buscando música parecida…')
  try {
    const n = await api.startRadio(t)
    toast(n ? `Radio de ${t.artist}: ${n} canciones` : 'Sin canciones parecidas')
  } catch (e) {
    toast(String(e))
  }
}

export function eqConfig() {
  try {
    return { enabled: false, gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], preamp: 0, karaoke: false, kamt: 0.9, ...JSON.parse(ui.settings.eq || '{}') }
  } catch {
    return { enabled: false, gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], preamp: 0, karaoke: false, kamt: 0.9 }
  }
}

export function saveEq(cfg) {
  const v = JSON.stringify(cfg)
  ui.settings.eq = v
  api.setSetting('eq', v)
  document.querySelector('.yt iframe')?.contentWindow?.postMessage(JSON.stringify({ ykEq: cfg }), '*')
}

export function setKaraoke(on) {
  saveEq({ ...eqConfig(), karaoke: on })
  if (on) ui.lyrics = true
  toast(on ? 'Karaoke: se quita la voz y la letra va al ritmo' : 'Karaoke apagado')
}

const introTried = {}

export function checkIntro(tr, lyr) {
  if (!tr || tr.source !== 'youtube' || !lyr || !player.duration || player.track?.id !== tr.id || ui.ytSwap[tr.id] || introTried[tr.id]) return
  introTried[tr.id] = true
  const vdur = player.duration
  api.audioVersion(tr, vdur).then((r) => {
    if (player.track?.id !== tr.id) return
    if (r && r[0]) {
      const d = vdur - r[1]
      ui.ytSwap[tr.id] = { vid: r[0], dur: r[1], at: Math.max(0, livePos() - d) }
      player.duration = r[1]
      toast('Se puso la versión sin intro para que la letra vaya al tiempo')
    } else if (lyr.ldur && vdur - lyr.ldur >= 2.5 && vdur - lyr.ldur <= 90) ui.lyrShift[tr.id] = { auto: vdur - lyr.ldur, man: ui.lyrShift[tr.id]?.man || 0 }
  })
}

export function trackMenu(event, t, extra = []) {
  const items = [
    !t.live ? { label: 'Iniciar radio', icon: 'radio', action: () => startRadio(t) } : null,
    { label: 'Reproducir a continuación', icon: 'next', action: () => api.playNext(t).then(() => toast('Sonará a continuación')) },
    { label: 'Añadir a la cola', icon: 'queue', action: () => api.enqueue([t]).then(() => toast('Añadida a la cola')) },
    { label: 'Añadir a playlist', icon: 'list', sub: () => playlistItems([t]) },
    t.localPath ? { label: 'Mostrar en carpeta', icon: 'folder', action: () => revealItemInDir(t.localPath) } : null,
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
      const pc = d?.peer?.name || 'PC'
      if (out) {
        const pick = async (id, name) => {
          if (!remote) await api.switchTo('peer')
          await api.pcCall('cmd', { c: 'output', id, name })
          toast(`Ahora suena en ${pc}${name ? ` · ${name}` : ''}`)
        }
        items.push({ label: `${remote && !out.current ? '✓ ' : ''}${pc} · predeterminada`, icon: 'output', action: () => pick(null, null) })
        for (const o of out.list) items.push({ label: `${remote && out.current === o.id ? '✓ ' : ''}${pc} · ${o.name}`, icon: 'output', action: () => pick(o.id, o.name) })
      } else items.push({ label: `${pc} · no responde ahorita`, icon: 'output', action: () => toast('PC sin respuesta') })
    }
    return openMenu(ev, items)
  }
  const [r, tv, d] = await Promise.all([api.audioOutputs(), api.tvCurrent().catch(() => null), api.devices().catch(() => null)])
  const findTv = async () => {
    toast('Buscando teles…')
    const list = await api.tvList()
    if (!list.length) return toast('Sin teles en la red')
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
  else items.push({ label: 'Celular · sin conexión', icon: 'output', action: () => toast('Vincular en Ajustes') })
  openMenu(ev, items)
}
