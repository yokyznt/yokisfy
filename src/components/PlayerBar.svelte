<script>
  import DotWave from './DotWave.svelte'
  import ArtistLinks from './ArtistLinks.svelte'
  import Icon from './Icon.svelte'
  import Cover from './Cover.svelte'
  import Volume from './Volume.svelte'
  import { api } from '../lib/api.js'
  import { ui, player, fmt, go, sourceName, isLocal } from '../lib/state.svelte.js'
  import { like, trackMenu, outputMenu } from '../lib/actions.js'
  import { sleepItems } from '../lib/sleep.js'
  import { openMenu } from '../lib/state.svelte.js'

  let now = $state(performance.now())
  let drag = $state(null)
  let volDrag = $state(null)
  let lastVol = 0.8

  function openLyrics() {
    if (ui.lyrics && ui.fullPlayer) {
      ui.fullPlayer = false
      return
    }
    ui.lyrics = true
    ui.fullPlayer = true
  }

  function moreMenu(e) {
    const t = player.track
    openMenu(e, [
      { label: ui.sleep ? `Temporizador · ${ui.sleep.label}` : 'Temporizador', icon: 'moon', sub: () => sleepItems() },
      { label: ui.eqOpen ? 'Ecualizador ✓' : 'Ecualizador', icon: 'eq', action: () => (ui.eqOpen = !ui.eqOpen) },
      ...(ui.settings.mobile ? [] : [
        { label: 'Mini reproductor', icon: 'mini', action: () => api.openMini() }
      ]),
      ...(t ? [{ label: 'Canción', icon: 'more', action: () => trackMenu(e, t) }] : [])
    ])
  }

  $effect(() => {
    let raf
    const gap = ui.settings.mobile || window.innerWidth < 760 ? 250 : 100
    const tick = (n) => {
      raf = requestAnimationFrame(tick)
      if (n - now < gap || document.hidden) return
      now = n
    }
    if (player.playing && !player.loading && !ui.fullPlayer) raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })

  let pos = $derived.by(() => {
    if (drag !== null) return drag
    let p = player.position
    if (player.playing && !player.loading && player.at) p += (now - player.at) / 1000
    return player.duration ? Math.min(p, player.duration) : p
  })
  let pct = $derived(player.duration ? (pos / player.duration) * 100 : 0)
  let vol = $derived(volDrag ?? player.volume)
  let t = $derived(player.track)
  let quality = $derived.by(() => {
    if (!t) return ''
    if (isLocal(t)) return 'LOCAL'
    if (t.source === 'youtube') return ''
    const hq = (ui.settings.stream_quality || 'alta') !== 'normal'
    const f = hq ? t.formats?.find((f) => f.kind !== 'wav') : t.formats?.find((f) => f.kind === 'mp3' || f.kind === 'ogg')
    return f ? f.label.split(' ')[0] : 'STREAM'
  })

  function seekInput(e) {
    drag = Number(e.currentTarget.value)
  }
  function seekCommit(e) {
    const v = Number(e.currentTarget.value)
    player.position = v
    player.at = performance.now()
    drag = null
    api.seek(v)
  }
  function volInput(e) {
    volDrag = Number(e.currentTarget.value)
    api.volume(volDrag)
  }
  function volCommit() {
    player.volume = volDrag
    volDrag = null
  }
  function mute() {
    if (player.volume > 0) {
      lastVol = player.volume
      player.volume = 0
      api.volume(0)
    } else {
      player.volume = lastVol || 0.8
      api.volume(player.volume)
    }
  }
  function cycleRepeat() {
    const m = { off: 'all', all: 'one', one: 'off' }[player.repeat] || 'off'
    player.repeat = m
    api.repeat(m)
  }
  function toggleShuffle() {
    player.shuffle = !player.shuffle
    api.shuffle(player.shuffle)
  }
</script>

<footer class="pb" class:empty={!t}>
  <div class="pb-progress-mobile" style={`--p:${pct}%`} aria-hidden="true"></div>
  {#if t && !t.live}<div class="pb-wave-m" aria-hidden="true"><DotWave p={pct / 100} seed={t.id} rows={2} dot={3} gap={2} /></div>{/if}
  {#if player.device && t}<button class="pb-device" onclick={outputMenu}><Icon name="output" size={13} /> Sonando en {player.device}</button>{/if}
  <div class="pb-left">
    {#if t}
      <button class="pb-open" onclick={() => (ui.fullPlayer = true)} aria-label="Abrir reproductor">
        <span class="pb-cover"><Cover src={t.cover} size={76} /></span>
        <span class="pb-meta">
          <span class="pb-title">{t.title}</span>
          <span class="pb-artist"><ArtistLinks name={t.artist} live={t.live} inline /></span>
        </span>
      </button>
      <button class="icon-btn like" class:on={ui.liked[t.id]} onclick={() => like(t)} aria-label="Me gusta">
        <Icon name={ui.liked[t.id] ? 'heartFill' : 'heart'} size={22} />
      </button>
    {:else}
      <span class="pb-idle">Nada sonando</span>
    {/if}
  </div>

  <div class="pb-center">
    <div class="pb-controls">
      <button class="icon-btn sm" class:active={player.shuffle} onclick={toggleShuffle} aria-label="Aleatorio" title="Aleatorio"><Icon name="shuffle" size={21} /></button>
      <button class="icon-btn" onclick={() => api.prev()} disabled={!t} aria-label="Anterior"><Icon name="prev" size={26} /></button>
      <button class="play-btn" onclick={() => api.toggle()} disabled={!t} aria-label={player.playing ? 'Pausar' : 'Reproducir'}>
        {#if player.loading}<span class="spin dark"></span>{:else}<Icon name={player.playing ? 'pause' : 'play'} size={24} />{/if}
      </button>
      <button class="icon-btn" onclick={() => api.next()} disabled={!t} aria-label="Siguiente"><Icon name="next" size={26} /></button>
      <button class="icon-btn sm rep" class:active={player.repeat !== 'off'} onclick={cycleRepeat} aria-label="Repetir" title={{ off: 'Repetir', all: 'Repetir todo', one: 'Repetir una' }[player.repeat]}>
        <Icon name="repeat" size={21} />{#if player.repeat === 'one'}<b>1</b>{/if}
      </button>
    </div>
    <div class="pb-seek">
      {#if t?.live}
        <span class="live-pill mono"><i></i>EN VIVO · {fmt(pos)}</span>
      {:else}
        <span class="mono time">{fmt(pos)}</span>
        <span class="seek-box">
          <DotWave p={pct / 100} seed={t?.id} rows={4} dot={3} gap={2} />
          <input type="range" class="range" min="0" max={player.duration || 1} step="0.1" value={pos} style={`--p:${pct}%`} oninput={seekInput} onchange={seekCommit} disabled={!t} aria-label="Posición" />
        </span>
        <span class="mono time">{fmt(player.duration)}</span>
      {/if}
    </div>
  </div>

  <div class="pb-right">
    {#if t}
      {#if quality && t.source !== 'youtube'}<span class="tag" title={`Fuente: ${sourceName(t.source)}`}>{quality}</span>{/if}
      {#if !t.live}<button class="icon-btn" class:active={ui.lyrics && ui.fullPlayer} onclick={openLyrics} aria-label="Letra" title="Letra"><Icon name="lyrics" size={22} /></button>{/if}
    {/if}
    <button class="icon-btn" class:active={!!player.device} onclick={outputMenu} aria-label="Salida de audio" title="Salida de audio"><Icon name="output" size={22} /></button>
    <button class="icon-btn" class:active={ui.queueOpen} onclick={() => (ui.queueOpen = !ui.queueOpen)} aria-label="Cola" title="Cola"><Icon name="queue" size={22} /></button>
    <button class="icon-btn" class:active={!!ui.sleep || ui.eqOpen} onclick={moreMenu} aria-label="Más opciones" title="Más"><Icon name="more" size={22} /></button>
    <Volume />
  </div>

  <div class="pb-mobile-ctl">
    {#if t}
      <button class="icon-btn" onclick={() => api.toggle()} aria-label={player.playing ? 'Pausar' : 'Reproducir'}>
        {#if player.loading}<span class="spin"></span>{:else}<Icon name={player.playing ? 'pause' : 'play'} size={22} />{/if}
      </button>
    {/if}
  </div>
</footer>

{#if player.error}
  <div class="pb-error" role="status">{player.error}</div>
{/if}
