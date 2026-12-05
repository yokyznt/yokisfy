<script>
  import ArtistLinks from './ArtistLinks.svelte'
  import { untrack } from 'svelte'
  import Icon from './Icon.svelte'
  import Cover from './Cover.svelte'
  import { api } from '../lib/api.js'
  import { ui, player, go, livePos } from '../lib/state.svelte.js'
  import { like, checkIntro } from '../lib/actions.js'
  import Lyrics from './Lyrics.svelte'
  import { paletteFor } from '../lib/palette.js'

  let t = $derived(player.track)
  let colors = $state([])
  let lyr = $state(null)
  let now = $state(0)

  $effect(() => {
    const c = t?.cover
    if (!c) return
    let alive = true
    paletteFor(c).then((p) => alive && (colors = p))
    return () => (alive = false)
  })

  let tid = $derived(t && !t.live ? t.id : null)
  let nshift = $derived(t ? (ui.lyrShift[t.id]?.auto || 0) + (ui.lyrShift[t.id]?.man || 0) : 0)

  $effect(() => {
    if (lyr && player.duration) checkIntro(t, lyr)
  })
  let dOk = $derived(!!(t?.duration || player.duration))
  let late = $state(null)

  let nsw = $derived(tid ? ui.ytSwap[tid] : null)

  $effect(() => {
    const id = tid
    const sw = nsw
    if (!sw) lyr = null
    if (!id) return
    if (!dOk && late !== id) {
      const w = setTimeout(() => (late = id), 3000)
      return () => clearTimeout(w)
    }
    let alive = true
    api.lyrics(untrack(() => ({ ...$state.snapshot(player.track), duration: sw?.dur || player.track.duration || player.duration || 0 }))).then((l) => alive && (lyr = l?.lines?.length ? l : null))
    return () => (alive = false)
  })

  $effect(() => {
    if (!lyr || ui.fullPlayer || !player.playing) return
    let raf
    let last = 0
    const tick = (ts) => {
      raf = requestAnimationFrame(tick)
      if (ts - last < 50) return
      last = ts
      const p = livePos()
      now = p
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })
  let liked = $derived(t ? !!ui.liked[t.id] : false)

  function openLyrics() {
    ui.lyrics = true
    ui.fullPlayer = true
  }
</script>

{#if t}
  <aside class="now" aria-label="Ahora suena">
    <header class="now-head">
      <strong>{t.album || 'Ahora suena'}</strong>
      <button class="icon-btn sm now-toggle" onclick={() => { ui.nowOpen = false; localStorage.setItem('yk-nowOpen', '0') }} aria-label="Ocultar panel" title="Ocultar panel"><Icon name="disc" size={18} /></button>
    </header>
    <button class="now-cover" onclick={() => (ui.fullPlayer = true)} aria-label="Abrir reproductor">
      {#key t.cover}<Cover src={t.cover} size="100%" radius={10} />{/key}
    </button>
    <div class="now-meta">
      <div class="now-txt">
        <h2>{#if t.albumId}<button onclick={() => go('album', t.albumId)}>{t.title}</button>{:else}{t.title}{/if}</h2>
        <ArtistLinks name={t.artist} live={t.live} />
      </div>
      {#if !t.live}<button class="icon-btn like" class:on={liked} onclick={() => like(t)} aria-label={liked ? 'Quitar de me gusta' : 'Me gusta'}><Icon name={liked ? 'heartFill' : 'heart'} size={20} /></button>{/if}
    </div>
    {#if lyr}
      <div class="now-lyr" style={`--lc:${colors[0] || '#444'}`}>
        <button class="now-lyr-h" onclick={openLyrics}>Letra</button>
        <div class="now-lyr-box"><Lyrics {lyr} time={now - nshift} shift={nshift} compact /></div>
      </div>
    {/if}
  </aside>
{/if}
