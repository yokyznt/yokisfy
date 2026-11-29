import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ui, player, toast } from './state.svelte.js'

export async function call(cmd, args = {}) {
  try {
    return await invoke(cmd, args)
  } catch (e) {
    toast(String(e))
    throw e
  }
}

export const api = {
  search: (q) => call('search', { q }),
  quickSearch: (q) => call('quick_search', { q }),
  album: (id) => call('album', { id }),
  artist: (id) => call('artist', { id }),
  home: () => call('home'),
  stations: (q) => call('stations', { q }),
  serverInfo: () => call('server_info'),
  startRadio: (track) => call('start_radio', { track: plain(track) }),
  radioTracks: (track) => invoke('radio_tracks', { track: plain(track) }),
  play: (tracks, start = 0) => call('play', { tracks: plain(tracks), start }),
  toggle: () => call('toggle'),
  setPlaying: (playing) => invoke('set_playing', { playing }).catch(() => {}),
  next: () => call('next'),
  prev: () => call('prev'),
  seek: (secs) => {
    markSeek()
    return call('seek', { secs })
  },
  volume: (v) => call('volume', { v }),
  boost: (db) => call('boost', { db }),
  systemOutputs: () => call('system_outputs'),
  tvList: () => call('tv_list'),
  tvConnect: (tv) => call('tv_connect', { tv }),
  tvDisconnect: () => call('tv_disconnect'),
  tvCurrent: () => invoke('tv_current'),
  devices: () => invoke('connect_devices'),
  pcCall: (action, body = null) => call('pc_call', { action, body }),
  switchTo: (to) => call('connect_switch', { to }),
  foreground: (on) => invoke('connect_fg', { on }),
  handoffSend: () => call('handoff_send'),
  handoffPull: () => call('handoff_pull'),
  handoffOffer: () => call('handoff_offer'),
  handoffPoll: () => invoke('handoff_poll'),
  speech: () => invoke('speech'),
  getBoost: () => call('get_boost'),
  enqueue: (tracks, radio = false) => call('enqueue', { tracks: plain(tracks), radio }),
  playNext: (track) => call('play_next', { track: plain(track) }),
  jump: (index) => call('jump', { index }),
  queueRemove: (index) => call('queue_remove', { index }),
  shuffle: (on) => call('shuffle', { on }),
  repeat: (mode) => call('repeat', { mode }),
  playlists: () => call('playlists'),
  playlist: (id) => call('playlist', { id }),
  playlistCreate: (name, tracks = []) => call('playlist_create', { name, tracks: plain(tracks) }),
  playlistRename: (id, name) => call('playlist_rename', { id, name }),
  playlistDelete: (id) => call('playlist_delete', { id }),
  playlistAdd: (id, tracks) => call('playlist_add', { id, tracks: plain(tracks) }),
  playlistRemove: (id, index) => call('playlist_remove', { id, index }),
  liked: () => call('liked'),
  likedIds: () => call('liked_ids'),
  toggleLike: (track) => call('toggle_like', { track: plain(track) }),
  recent: () => call('recent'),
  downloads: () => call('downloads'),
  download: (track, kind = null) => call('download', { track: plain(track), kind }),
  deleteDownload: (id) => call('delete_download', { id }),
  importSpotify: (link) => call('import_spotify', { link }),
  lyrics: (track) => invoke('lyrics', { track: plain(track) }).catch(() => null),
  freeVersions: (tracks) => call('free_versions', { tracks: plain(tracks) }),
  downloadAs: (original, free, kind = null) => call('download_as', { original: plain(original), free: plain(free), kind }),
  formatSizes: (urls) => call('format_sizes', { urls }),
  snapshot: () => call('snapshot'),
  stats: (days) => call('stats', { days, offset: -new Date().getTimezoneOffset() * 60 }),
  pcSync: () => invoke('pc_sync'),
  dataInfo: () => invoke('data_info'),
  pcLink: (code) => invoke('pc_link', { code }),
  accountLogin: (user, pass) => invoke('account_login', { user, pass }),
  accountLogout: () => invoke('account_logout'),
  partyHosts: () => call('party_hosts'),
  partyJoin: (code) => call('party_join', { code }),
  imageData: (url) => call('image_data', { url }),
  saveImage: (name, data) => call('save_image', { name, data }),
  partyCall: (url, action, body = null) => call('party_call', { url, action, body }),
  openMini: () => call('open_mini'),
  audioOutputs: () => call('audio_outputs'),
  setAudioOutput: (id, name) => call('set_audio_output', { id, name }),
  newWindow: () => call('new_window'),
  extProgress: (pos, dur) => invoke('ext_progress', { pos, dur }).catch(() => {}),
  extEnded: () => invoke('ext_ended').catch(() => {}),
  extFailed: (error) => invoke('ext_failed', { error }).catch(() => {}),
  settings: () => call('settings'),
  setSetting: (key, value) => call('set_setting', { key, value: String(value) })
}

function plain(v) {
  return JSON.parse(JSON.stringify(v))
}

let seekAt = 0
export function markSeek() {
  seekAt = Date.now()
}

export async function boot() {
  await listen('player', (e) => {
    const p = e.payload
    const now = performance.now()
    const shown = player.playing && !player.loading && player.at ? player.position + (now - player.at) / 1000 : player.position
    const same = p.track?.id && p.track.id === player.track?.id
    const back = shown - p.position
    if (same && p.playing && player.playing && back > 0 && back < 1.5 && Date.now() - seekAt > 1500) {
      Object.assign(player, p, { position: shown - back * 0.15, at: now })
    } else Object.assign(player, p, { at: now })
  })
  await listen('queue', (e) => {
    player.queue = e.payload.tracks
  })
  await listen('scan', (e) => {
    if (ui.scanning) ui.scanning = e.payload
  })
  await listen('import', (e) => {
    if (ui.importing) ui.importing = e.payload
  })
  await listen('tv-error', (e) => toast(String(e.payload)))
  await listen('net', (e) => {
    const was = ui.metered
    ui.metered = !!e.payload
    if (!ui.metered || was) return
    if (ui.settings.data_saver === 'on') toast('Estás con datos: solo suena lo que ya descargaste')
    else if (!localStorage.getItem('yk-saver-tip')) {
      localStorage.setItem('yk-saver-tip', '1')
      toast('Con datos móviles · «Modo sin datos» en Ajustes')
    }
  })
  await listen('handoff-out', () => toast('Sonando en el celular'))
  await listen('handoff-in', () => toast('Sonando en la PC'))
  await listen('party-skip', () => toast('Canción saltada por votación'))
  await listen('party-add', (e) => {
    toast(`${e.payload.from} agregó «${e.payload.title}» a la fiesta`)
  })
  await listen('synced', (e) => {
    toast(`Sincronizado con tu celular: ${e.payload} cambios`)
    refreshPlaylists()
  })
  await listen('autoradio', (e) => {
    toast(`Radio automática: música parecida a ${e.payload}`)
  })
  await listen('download', (e) => {
    const p = e.payload
    ui.downloads[p.id] = p
    if (p.state === 'done') {
      ui.local[p.id] = p.path
      toast(`Descargada: ${p.title}`)
    } else if (p.state === 'error') {
      toast(`No se pudo descargar ${p.title}: ${p.error}`)
    }
  })
  const snap = await api.snapshot().catch(() => null)
  if (snap?.player) Object.assign(player, snap.player, { at: performance.now() })
  if (snap?.queue) player.queue = snap.queue.tracks
  const [ids, pls, settings, dls] = await Promise.all([api.likedIds(), api.playlists(), api.settings(), api.downloads()])
  for (const id of ids) ui.liked[id] = true
  ui.playlists = pls
  ui.settings = settings
  for (const t of dls) ui.local[t.id] = t.localPath
  if (settings.mobile) {
    setTimeout(() => {
      api
        .pcSync()
        .then((r) => {
          if (r.received) {
            toast(`Se sincronizó con ${r.name}: ${r.received} cosas nuevas`)
            refreshPlaylists()
            api.likedIds().then((ids) => ids.forEach((id) => (ui.liked[id] = true)))
          }
        })
        .catch(() => {})
    }, 6000)
  }
  if (!ui.settings.mobile) {
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window')
      getCurrentWindow().onFocusChanged(async ({ payload }) => {
        if (!payload) return
        const [ids2, pls2, st2] = await Promise.all([api.likedIds(), api.playlists(), api.settings()])
        for (const k of Object.keys(ui.liked)) delete ui.liked[k]
        for (const id of ids2) ui.liked[id] = true
        ui.playlists = pls2
        ui.settings = st2
      })
    } catch {}
  }
  setTimeout(() => import('./update.js').then((m) => m.checkUpdate()), 4000)
}

export async function refreshPlaylists() {
  ui.playlists = await api.playlists()
}
