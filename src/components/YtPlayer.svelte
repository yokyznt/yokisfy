<script>
  import { listen } from '@tauri-apps/api/event'
  import { api } from '../lib/api.js'
  import { player, toast, ui, ytId, clock } from '../lib/state.svelte.js'

  let frame = $state()
  let vbg = $derived(ui.fullPlayer && ui.fpMode === 'video' && player.track?.source === 'youtube' && !player.loading && ui.settings.yt_video !== 'off' && ui.ytStill[ytId(player.track)] === false)
  let ready = $state(false)
  let firstId = $state(null)
  let alt = 0
  let loadedId = null
  let lastState = -1
  let lastSent = 0
  let trackId = null
  let hiddenAt = 0
  let lastPos = 0
  let lastVid = null
  let loadAt = 0
  let fadeT = null
  let startAt = 0
  let startT = 0

  let active = $derived(!!player.track && player.track.source === 'youtube' && player.external && !player.device)
  let swap = $derived(active ? ui.ytSwap[player.track.id] : null)
  let ids = $derived(active ? [...(swap ? [swap.vid] : []), ...(player.track.formats || []).filter((f) => f.kind === 'yt').map((f) => f.url)] : [])

  $effect(() => {
    const s = swap
    if (!s || !ready || !active || loadedId === s.vid) return
    startAt = s.at
    startT = performance.now()
    alt = 0
    load(s.vid)
  })
  let src = $derived(firstId ? `https://www.youtube-nocookie.com/embed/${firstId}?enablejsapi=1&autoplay=1&playsinline=1&rel=0&iv_load_policy=3&cc_load_policy=0&origin=${encodeURIComponent(location.origin)}` : '')

  $effect(() => {
    if (active && !firstId && ids[0]) {
      firstId = ids[0]
      loadedId = ids[0]
      trackId = player.track.id
    }
  })

  function cmd(func, args = []) {
    frame?.contentWindow?.postMessage(JSON.stringify({ event: 'command', func, args }), '*')
  }

  function hello() {
    frame?.contentWindow?.postMessage(JSON.stringify({ event: 'listening', id: 1, channel: 'widget' }), '*')
    frame?.contentWindow?.postMessage(JSON.stringify({ ykBoost: Number(localStorage.getItem('yk-boost') || 0) }), '*')
    sendEq()
  }

  function sendEq() {
    let e = {}
    try {
      e = JSON.parse(ui.settings.eq || '{}')
    } catch {}
    frame?.contentWindow?.postMessage(JSON.stringify({ ykEq: e }), '*')
  }

  $effect(() => {
    ui.settings.eq
    loadedId
    if (ready) sendEq()
  })

  function vol(k = 1) {
    return Math.round(player.volume * player.volume * 100 * k)
  }

  function fadeIn() {
    clearInterval(fadeT)
    const secs = Math.min(Number(ui.settings.crossfade ?? 5), 1.5)
    if (!(secs > 0)) return cmd('setVolume', [vol()])
    const t0 = performance.now()
    cmd('setVolume', [0])
    fadeT = setInterval(() => {
      const t = (performance.now() - t0) / 1000 / secs
      if (t >= 1) {
        clearInterval(fadeT)
        fadeT = null
        cmd('setVolume', [vol()])
      } else cmd('setVolume', [vol(Math.sin((t * Math.PI) / 2))])
    }, 60)
  }

  let ytDur = 0

  function load(id) {
    ytDur = 0
    clock.id = null
    loadedId = id
    lastPos = 0
    lastState = -1
    loadAt = performance.now()
    const at = performance.now() - startT < 8000 ? startAt : 0
    cmd(player.playing ? 'loadVideoById' : 'cueVideoById', [{ videoId: id, startSeconds: Math.floor(at) }])
    fadeIn()
    setTimeout(() => active && player.playing && loadedId === id && cmd('playVideo'), 700)
    setTimeout(() => {
      cmd('unloadModule', ['captions'])
      cmd('unloadModule', ['cc'])
    }, 1500)
  }

  $effect(() => {
    if (!active || !ready) return
    const id = player.track.id
    if (id !== trackId) {
      trackId = id
      alt = 0
      if (ids[0]) load(ids[0])
    }
  })

  $effect(() => {
    if (!ready) return
    if (!active) {
      cmd('pauseVideo')
      trackId = null
      loadedId = null
      return
    }
    if (player.playing) cmd('playVideo')
    else cmd('pauseVideo')
  })

  $effect(() => {
    if (ready && !fadeT) cmd('setVolume', [vol()])
  })

  $effect(() => {
    const vis = () => {
      if (document.visibilityState === 'hidden') hiddenAt = performance.now()
      else if (active && player.playing) cmd('playVideo')
    }
    document.addEventListener('visibilitychange', vis)
    return () => document.removeEventListener('visibilitychange', vis)
  })

  $effect(() => {
    const un = listen('ext-seek', (e) => {
      startAt = e.payload
      startT = performance.now()
      if (!active) return
      lastPos = e.payload
      cmd('seekTo', [e.payload, true])
    })
    return () => un.then((f) => f())
  })

  let netLost = -1e9
  let waitNet = false

  function resume() {
    if (!active || !loadedId) return
    waitNet = false
    cmd('loadVideoById', [{ videoId: loadedId, startSeconds: Math.max(0, Math.floor(lastPos) - 1) }])
    setTimeout(() => active && player.playing && cmd('playVideo'), 700)
  }

  $effect(() => {
    const off = () => (netLost = performance.now())
    const on = () => {
      netLost = performance.now()
      if (waitNet || (active && player.playing && lastState === 3)) setTimeout(resume, 800)
    }
    window.addEventListener('offline', off)
    window.addEventListener('online', on)
    return () => {
      window.removeEventListener('offline', off)
      window.removeEventListener('online', on)
    }
  })

  function onMessage(e) {
    if (!String(e.origin).includes('youtube')) return
    let d
    try {
      d = JSON.parse(e.data)
    } catch {
      return
    }
    if (d.info && d.info.duration > 0 && (d.info.videoData?.video_id ? d.info.videoData.video_id === loadedId : true)) ytDur = d.info.duration
    if (d.event === 'onReady' || d.event === 'initialDelivery') {
      if (!ready) ready = true
      return
    }
    if (d.event === 'onError') {
      if (!active) return
      if (!navigator.onLine || performance.now() - netLost < 90000) {
        waitNet = true
        return
      }
      alt += 1
      if (ids[alt]) {
        load(ids[alt])
      } else {
        toast(`YouTube no deja reproducir «${player.track.title}» aquí; se pasa a la siguiente`)
        api.extFailed('YouTube no permite este video fuera de su app')
      }
      return
    }
    if (d.event !== 'infoDelivery' || !d.info || !active) return
    const i = d.info
    if (typeof i.playerState === 'number') clock.run = i.playerState === 1
    if (typeof i.playerState === 'number' && i.playerState !== lastState) {
      lastState = i.playerState
      if (i.playerState === 0) api.extEnded()
      else if ((i.playerState === 5 || i.playerState === -1) && player.playing && performance.now() - loadAt < 4000) setTimeout(() => active && player.playing && cmd('playVideo'), 200)
      else if (i.playerState === 2 && player.playing) {
        if (performance.now() - hiddenAt < 4000 || performance.now() - loadAt < 3000) setTimeout(() => active && player.playing && cmd('playVideo'), 300)
        else api.setPlaying(false)
      } else if (i.playerState === 1 && !player.playing) api.setPlaying(true)
    }
    if (typeof i.currentTime === 'number') {
      if (startAt > 2 && performance.now() - startT < 9000 && i.currentTime < startAt - 3) {
        cmd('seekTo', [startAt, true])
        return
      }
      if (startAt && i.currentTime >= startAt - 3) startAt = 0
      if (i.currentTime < 0.5 && lastPos > 2 && loadedId === lastVid) return
      lastPos = i.currentTime
      clock.t = Math.max(0, i.currentTime)
      clock.at = performance.now()
      clock.id = player.track?.id ?? null
      lastVid = loadedId
      const cf = Number(ui.settings.crossfade ?? 5)
      const dur = i.duration > 0 ? i.duration : ytDur
      const left = (dur || 0) - i.currentTime
      if (cf > 0 && dur > cf * 3 && left < cf && !fadeT) cmd('setVolume', [vol(Math.max(0, Math.sin((Math.max(0, left) / cf) * (Math.PI / 2))))])
      const now = performance.now()
      if (now - lastSent > 900) {
        lastSent = now
        api.extProgress(Math.max(0, i.currentTime), Math.max(0, dur || 0))
        if (dur > 0 && !player.duration) player.duration = dur
      }
    }
  }
</script>

<svelte:window onmessage={onMessage} />

{#if firstId}
  <div class="yt" class:bg={vbg} aria-hidden="true">
    <iframe bind:this={frame} {src} title="Reproductor" tabindex="-1" allow="autoplay; encrypted-media" referrerpolicy="strict-origin-when-cross-origin" onload={hello}></iframe>
  </div>
{/if}
