<script>
  import DotWave from './DotWave.svelte'
  import ArtistLinks from './ArtistLinks.svelte'
  import Icon from './Icon.svelte'
  import Cover from './Cover.svelte'
  import MeltCover from './MeltCover.svelte'
  import Lyrics from './Lyrics.svelte'
  import Visualizer from './Visualizer.svelte'
  import Volume from './Volume.svelte'
  import CoverFlow from './CoverFlow.svelte'
  import { api } from '../lib/api.js'
  import { ui, player, fmt, go, openMenu, ytId, livePos, toast } from '../lib/state.svelte.js'
  import { like, trackMenu, outputMenu, eqConfig, setKaraoke, checkIntro } from '../lib/actions.js'
  import { sleepItems } from '../lib/sleep.js'
  import { paletteFor } from '../lib/palette.js'

  const STYLES = [
    ['glow', 'Brillo'],
    ['neon', 'Neón'],
    ['pop', 'Pop'],
    ['wave', 'Ola'],
    ['karaoke', 'Karaoke'],
    ['clean', 'Simple']
  ]
  const BGS = [
    ['cover', 'Portada', 'disc'],
    ['wax', 'Cera', 'sun'],
    ['video', 'Video', 'play'],
    ['visual', 'Efectos', 'spark'],
    ['black', 'Negro', 'moon']
  ]

  let now = $state(performance.now())
  let drag = $state(null)
  let idle = $state(false)
  let colors = $state([])
  let preset = $state(0)
  let idleTimer

  let bg = $derived(BGS.some((b) => b[0] === ui.fpMode) ? ui.fpMode : 'cover')
  let t = $derived(player.track)
  let yid = $derived(ytId(player.track))

  $effect(() => {
    const id = yid
    if (!id || id in ui.ytStill) return
    api.ytStill(id).then((v) => (ui.ytStill[id] = v ?? false))
  })
  let lyrOn = $derived(!!ui.lyrics && !!t && !t.live)
  const SIDES = [
    ['left', 'Izquierda', 'back'],
    ['split', 'Derecha', 'next'],
    ['right', 'Esquina', 'mini'],
    ['top', 'Arriba', 'up'],
    ['none', 'Solo letra', 'lyrics']
  ]
  const ART = { left: 'min(28vw, 48vh)', split: 'min(28vw, 48vh)', right: 'min(22vw, 26vh)', top: 'min(15vh, 130px)' }
  let side = $derived(SIDES.some((x) => x[0] === ui.fpSide) ? ui.fpSide : 'left')
  let sideInfo = $derived(SIDES.find((x) => x[0] === side))
  let kar = $derived(ui.settings.eq ? eqConfig().karaoke : false)
  let lstyle = $derived(kar ? 'karaoke' : STYLES.some((s) => s[0] === ui.lyrStyle) ? ui.lyrStyle : 'glow')
  let immersive = $derived(lyrOn || bg === 'visual' || bg === 'black')

  $effect(() => {
    if (!ui.fullPlayer) return
    let raf
    const slow = window.innerWidth < 760 || /android/i.test(navigator.userAgent)
    const tick = (n) => {
      raf = requestAnimationFrame(tick)
      if (n - now < (slow ? 32 : 15)) return
      now = n
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })

  let pos = $derived.by(() => {
    if (drag !== null) return drag
    const p = livePos(now)
    return player.duration ? Math.min(p, player.duration) : p
  })
  let pct = $derived(player.duration ? (pos / player.duration) * 100 : 0)

  let lyr = $state(null)
  let lyrFor = $state(null)
  let hasLines = $derived(!!lyr && lyr !== 'loading' && !lyr.instrumental && !!lyr.lines?.length)

  let durWait = $state(null)
  let slide = { x: 0, y: 0, ok: false, on: false }
  let seekEl = $state()

  $effect(() => {
    const ts = (e) => {
      const p = e.touches[0]
      const r = seekEl?.getBoundingClientRect()
      slide = { x: p.clientX, y: p.clientY, ok: false, on: !!r && p.clientX >= r.left && p.clientX <= r.right && p.clientY >= r.top - 10 && p.clientY <= r.bottom + 10 }
    }
    const tm = (e) => {
      const p = e.touches[0]
      const dx = Math.abs(p.clientX - slide.x)
      if (slide.on && !slide.ok && dx > 12 && dx > Math.abs(p.clientY - slide.y) * 1.5) slide.ok = true
    }
    const pd = (e) => {
      if (e.pointerType === 'mouse' || e.pointerType === 'pen') slide = { x: 0, y: 0, ok: true, on: true }
    }
    window.addEventListener('touchstart', ts, { capture: true, passive: true })
    window.addEventListener('touchmove', tm, { capture: true, passive: true })
    const kd = () => (slide.ok = true)
    window.addEventListener('pointerdown', pd, true)
    window.addEventListener('keydown', kd, true)
    return () => {
      window.removeEventListener('keydown', kd, true)
      window.removeEventListener('touchstart', ts, true)
      window.removeEventListener('touchmove', tm, true)
      window.removeEventListener('pointerdown', pd, true)
    }
  })
  $effect(() => {
    if (hasLines && player.duration) checkIntro(t, lyr)
  })

  let shift = $derived(t ? (ui.lyrShift[t.id]?.auto || 0) + (ui.lyrShift[t.id]?.man || 0) : 0)

  function nudgeLyr(s) {
    const cur = ui.lyrShift[t.id] || { auto: 0, man: 0 }
    ui.lyrShift[t.id] = { ...cur, man: s === 0 ? 0 : Math.round(((cur.man || 0) + s) * 10) / 10 }
    toast(s === 0 ? 'Letra en su tiempo original' : `Letra ${shift > 0 ? 'atrasada' : 'adelantada'} ${Math.abs(shift).toFixed(1)} s`)
  }

  $effect(() => {
    const sw = t ? ui.ytSwap[t.id] : null
    const key = t ? t.id + (sw ? ':s' : '') : null
    if (!lyrOn || !t || lyrFor === key) return
    const id = t.id
    const dur = sw?.dur || t.duration || (player.track?.id === id ? player.duration : 0)
    if (!dur && durWait !== id) {
      const w = setTimeout(() => (durWait = id), 3000)
      return () => clearTimeout(w)
    }
    lyrFor = key
    if (!sw) lyr = 'loading'
    api.lyrics({ ...$state.snapshot(t), duration: dur || 0 }).then(
      (l) => {
        if (lyrFor === key) lyr = l
      },
      () => {
        if (lyrFor === key && !sw) lyr = null
      }
    )
  })

  $effect(() => {
    const c = t?.cover
    if (!ui.fullPlayer) return
    paletteFor(c).then((p) => {
      if (t?.cover === c) colors = p
    })
  })

  function wake() {
    idle = false
    clearTimeout(idleTimer)
    if (immersive) idleTimer = setTimeout(() => (idle = true), 1400)
  }

  $effect(() => {
    if (!ui.fullPlayer) return
    immersive
    wake()
    return () => clearTimeout(idleTimer)
  })

  $effect(() => {
    ui.fpIdle = !!ui.fullPlayer && idle && immersive
  })

  function save(k, v) {
    ui[k] = v
    try {
      localStorage.setItem('yk-' + k, v)
    } catch {}
  }

  function toggleLyrics() {
    ui.lyrics = !ui.lyrics
    if (ui.lyrics) ui.fpMode = bg
  }

  function moreMenu(e) {
    openMenu(e, [
      { label: ui.sleep ? `Temporizador · ${ui.sleep.label}` : 'Temporizador', icon: 'moon', sub: () => sleepItems() },
      ...(ui.settings.mobile ? [{ label: 'Modo coche', icon: 'car', action: () => { ui.fullPlayer = false; ui.car = true } }] : []),
      ...(lyrOn && hasLines ? [{ label: shift ? `Sincronizar letra (${shift > 0 ? '+' : ''}${shift.toFixed(1)} s)` : 'Sincronizar letra', icon: 'lyrics', sub: () => [
        { label: 'La letra va adelantada · atrasarla 0.5 s', icon: 'down', action: () => nudgeLyr(0.5) },
        { label: 'La letra va atrasada · adelantarla 0.5 s', icon: 'up', action: () => nudgeLyr(-0.5) },
        { label: 'Volver al tiempo original', icon: 'repeat', action: () => nudgeLyr(0) }
      ] }] : []),
      { label: 'Fondo', icon: 'spark', sub: () => BGS.map(([k, label, icon]) => ({ label: bg === k ? `${label} ✓` : label, icon, action: () => save('fpMode', k) })) },
      { label: 'Canción', icon: 'more', action: () => trackMenu(e, t) }
    ])
  }

  function key(e) {
    if (!ui.fullPlayer) return
    wake()
    if (e.key === 'Escape') ui.fullPlayer = false
    else if (e.key === ' ' && e.target === document.body) {
      e.preventDefault()
      api.toggle()
    }
  }
</script>

<svelte:window onkeydown={key} />

{#if ui.fullPlayer && t}
  <section class="fp fx" class:vbg={t.source === 'youtube' && bg === 'video' && ui.settings.yt_video !== 'off' && ui.ytStill[ytId(t)] === false} class:immersive class:idle={idle && immersive} class:m-lyrics={lyrOn} class:m-visual={bg === 'visual'} class:fx-black={bg === 'black'} class:fx-lyr-on={lyrOn && hasLines} class:fx-kar={kar} data-side={side} data-ls={lstyle} aria-label="Reproductor" onmousemove={wake} onpointerdown={wake} ontouchstart={wake}>
    {#if bg === 'visual'}
      <Visualizer {colors} {preset} />
      {#if !lyrOn}<button class="fp-viz-hit" onclick={() => (preset = (preset + 1) % 3)} aria-label="Cambiar animación"></button>{/if}
    {:else if bg === 'cover'}
      <div class="cf cf-still">{#if t.cover}<img src={t.cover} alt="" draggable="false" />{/if}</div>
    {:else if bg === 'wax' || bg === 'video'}
      <div class="cf"><MeltCover src={t.cover} bg /></div>
    {/if}

    <header class="fp-head fp-chrome">
      <button class="icon-btn" onclick={() => (ui.fullPlayer = false)} aria-label="Cerrar"><Icon name="down" size={26} /></button>
      {#if kar}<button class="label kar-chip" onclick={() => setKaraoke(false)} title="Quitar karaoke"><i></i>Karaoke</button>{:else}<span class="label">{t.album}</span>{/if}
      <button class="icon-btn" onclick={moreMenu} aria-label="Más opciones"><Icon name="more" size={22} /></button>
    </header>

    <div class="fx-stage">
      {#if lyrOn ? hasLines && side !== 'none' : bg !== 'visual'}
        <div class="fx-art" class:fx-art-corner={lyrOn && hasLines && side === 'right'}>
          <Cover src={t.cover} size={lyrOn && hasLines ? ART[side] : 'min(80vw, 50vh)'} radius={side === 'top' && lyrOn ? 12 : 16} />
          {#if lyrOn && hasLines}
            {#key t.id}
              <div class="fx-art-meta">
                <strong>{t.title}</strong>
                <span class="fx-artists"><ArtistLinks name={t.artist} live={t.live} /></span>
              </div>
            {/key}
          {/if}
        </div>
      {/if}
      {#if lyrOn && hasLines}
        <div class="fx-lyr"><Lyrics {lyr} time={pos - shift} {shift} style={lstyle} /></div>
      {/if}
    </div>

    {#if lyrOn}
      <aside class="fx-rail fp-chrome" class:open={!(idle && immersive)} aria-label="Vista">
        {#each BGS as [k, label, icon] (k)}
          <button class="fx-big" class:on={bg === k} onclick={() => save('fpMode', k)} aria-pressed={bg === k}><Icon name={icon} size={24} /><span>{label}</span></button>
        {/each}
        <i class="fx-sep"></i>
        <button class="fx-big" onclick={() => save('lyrStyle', STYLES[(STYLES.findIndex((s) => s[0] === lstyle) + 1) % STYLES.length][0])}><Icon name="lyrics" size={24} /><span>{STYLES.find((s) => s[0] === lstyle)[1]}</span></button>
        <button class="fx-big fx-side" onclick={() => save('fpSide', SIDES[(SIDES.findIndex((x) => x[0] === side) + 1) % SIDES.length][0])}><Icon name={sideInfo[2]} size={24} /><span>{sideInfo[1]}</span></button>
      </aside>
    {/if}

    <div class="fp-bottom fp-chrome">
      {#if !immersive}
        <div class="fp-meta">
          <div>
            <h2>{#if t.albumId}<button onclick={() => go('album', t.albumId)}>{t.title}</button>{:else}{t.title}{/if}</h2>
            <p><ArtistLinks name={t.artist} live={t.live} /></p>
          </div>
          <button class="icon-btn like" class:on={ui.liked[t.id]} onclick={() => like(t)} aria-label="Me gusta"><Icon name={ui.liked[t.id] ? 'heartFill' : 'heart'} size={26} /></button>
        </div>
      {:else if !(lyrOn && hasLines)}
        <div class="fp-mini">
          <strong>{t.title}</strong>
          <span><ArtistLinks name={t.artist} live={t.live} inline /></span>
        </div>
      {/if}
      {#if t.live}<span class="live-pill mono"><i></i>EN VIVO · {fmt(pos)}</span>{:else}<span class="seek-box big" bind:this={seekEl}><DotWave p={pct / 100} seed={t.id} rows={7} dot={4} gap={3} /><input type="range" class="range big" min="0" max={player.duration || 1} step="0.1" value={pos} style={`--p:${pct}%`} oninput={(e) => { if (!slide.ok) { e.currentTarget.value = pos; return } drag = Number(e.currentTarget.value) }} onchange={(e) => { if (!slide.ok) { e.currentTarget.value = pos; drag = null; return } const v = Number(e.currentTarget.value); player.position = v; player.at = performance.now(); drag = null; api.seek(v) }} aria-label="Posición" /></span>
      <div class="fp-times mono"><span>{fmt(pos)}</span><span>{fmt(player.duration)}</span></div>{/if}
      <div class="fp-controls">
        <button class="icon-btn" class:active={player.shuffle} onclick={() => { player.shuffle = !player.shuffle; api.shuffle(player.shuffle) }} aria-label="Aleatorio"><Icon name="shuffle" size={24} /></button>
        <button class="icon-btn" onclick={() => api.prev()} aria-label="Anterior"><Icon name="prev" size={34} /></button>
        <button class="play-btn xl" onclick={() => api.toggle()} aria-label={player.playing ? 'Pausar' : 'Reproducir'}>
          {#if player.loading}<span class="spin dark"></span>{:else}<Icon name={player.playing ? 'pause' : 'play'} size={32} />{/if}
        </button>
        <button class="icon-btn" onclick={() => api.next()} aria-label="Siguiente"><Icon name="next" size={34} /></button>
        <button class="icon-btn rep" class:active={player.repeat !== 'off'} onclick={() => { player.repeat = { off: 'all', all: 'one', one: 'off' }[player.repeat]; api.repeat(player.repeat) }} aria-label="Repetir"><Icon name="repeat" size={24} />{#if player.repeat === 'one'}<b>1</b>{/if}</button>
      </div>
      {#if player.device}<button class="fp-device" onclick={outputMenu}><Icon name="output" size={15} /> {player.device}</button>{/if}
      <div class="fp-foot fx-foot">
        {#if immersive}<button class="icon-btn like" class:on={ui.liked[t.id]} onclick={() => like(t)} aria-label="Me gusta"><Icon name={ui.liked[t.id] ? 'heartFill' : 'heart'} size={24} /></button>{/if}
        {#if !t.live}<button class="icon-btn" class:active={lyrOn} onclick={toggleLyrics} aria-label="Letra" title="Letra"><Icon name="lyrics" size={24} /></button>{/if}
        {#if !t.live}<button class="icon-btn" class:active={kar} onclick={() => setKaraoke(!kar)} aria-label="Karaoke" title="Karaoke"><Icon name="mic" size={24} /></button>{/if}
        <button class="icon-btn" class:active={ui.eqOpen} onclick={() => (ui.eqOpen = !ui.eqOpen)} aria-label="Ecualizador" title="Ecualizador"><Icon name="eq" size={24} /></button>
        <button class="icon-btn" onclick={outputMenu} aria-label="Salida de audio" title="Salida de audio"><Icon name="output" size={24} /></button>
        <button class="icon-btn" onclick={() => { ui.fullPlayer = false; ui.queueOpen = true }} aria-label="Cola" title="Cola"><Icon name="queue" size={24} /></button>
        <span class="fx-vol"><Volume big /></span>
      </div>
    </div>
  </section>
{/if}
