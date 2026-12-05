<script>
  import Icon from '../components/Icon.svelte'
  import Cover from '../components/Cover.svelte'
  import TrackList from '../components/TrackList.svelte'
  import AlbumGrid from '../components/AlbumGrid.svelte'
  import ArtistGrid from '../components/ArtistGrid.svelte'
  import Stations from '../components/Stations.svelte'
  import { api } from '../lib/api.js'
  import { ui, go, player } from '../lib/state.svelte.js'
  import { startRadio } from '../lib/actions.js'

  let sections = $state(ui.homeCache || [])
  let recent = $state([])
  let loading = $state(!ui.homeCache)

  const h = new Date().getHours()
  const greet = h < 6 ? 'Buenas noches' : h < 12 ? 'Buenos días' : h < 19 ? 'Buenas tardes' : 'Buenas noches'

  $effect(() => {
    api.recent().then((r) => (recent = r))
    api.home().then((s) => {
      sections = s
      ui.homeCache = s
      loading = false
    }).catch(() => (loading = false))
  })

  let mix = $derived(sections.find((s) => s.tracks?.length > 2 && !s.tracks[0].live))
  let now = $derived(player.track || recent[0] || null)

  function radio() {
    if (now) startRadio(now)
  }

  let tiles = $derived.by(() => {
    const seen = new Set()
    const out = []
    for (const t of recent) {
      const k = t.albumId || t.id
      if (seen.has(k)) continue
      seen.add(k)
      out.push(t)
      if (out.length === 6) break
    }
    return out
  })
</script>

<div class="page">
  <h1 class="h1">{greet}</h1>

  <div class="wg">
    <div class="wg-b wg-now">
      <button class="wg-hit" onclick={() => now && (player.track ? (ui.fullPlayer = true) : api.play(recent, 0))} aria-label="Abrir lo que suena"></button>
      <Cover src={now?.cover} size={132} radius={999} />
      <div class="wg-txt">
        <span class="wg-h">{player.track ? (player.playing ? 'Sonando' : 'En pausa') : 'Para seguir'}</span>
        <b class="wg-t">{now?.title || 'Nada sonando'}</b>
        <span class="wg-s">{now?.artist?.split(',')[0] || 'Busca algo para empezar'}</span>
        {#if now}
          <span class="wg-keys">
            <button onclick={() => api.prev()} disabled={!player.track} aria-label="Anterior"><Icon name="prev" size={18} /></button>
            <button class="on" onclick={() => (player.track ? api.toggle() : api.play(recent, 0))} aria-label={player.playing ? 'Pausar' : 'Reproducir'}><Icon name={player.playing ? 'pause' : 'play'} size={20} /></button>
            <button onclick={() => api.next()} disabled={!player.track} aria-label="Siguiente"><Icon name="next" size={18} /></button>
          </span>
        {/if}
      </div>
    </div>
    <button class="wg-b wg-white" onclick={() => mix && api.play(mix.tracks, 0)} disabled={!mix}>
      <span class="wg-h">{mix?.title || 'Mix'}</span>
      <b class="wg-num">{mix?.tracks.length ?? '··'}</b>
      <span class="wg-h">Canciones</span>
    </button>
    <button class="wg-b" onclick={radio} disabled={!now}>
      <i class="wg-red"></i>
      <span class="wg-h">Radio</span>
      <b class="wg-num sm">{(now?.artist || 'YK').split(/[ ,]+/).filter(Boolean).slice(0, 2).map((w) => w[0]).join('').toUpperCase()}</b>
      <span class="wg-h">De {now?.artist?.split(',')[0] || '—'}</span>
    </button>
    {#if tiles.length}
      <div class="wg-b wg-wide">
        <span class="wg-h">Recientes</span>
        <span class="wg-covs">
          {#each tiles as t, k (t.id)}
            <button onclick={() => api.play(recent, recent.indexOf(t))} aria-label={`Reproducir ${t.title}`} style={`--k:${k}`}><Cover src={t.cover} size={56} radius={999} /></button>
          {/each}
        </span>
      </div>
    {/if}
    <button class="wg-b wg-search" onclick={() => go('search')}><Icon name="search" size={18} /> Buscar canción, artista…</button>
  </div>


  {#if recent.length}
    <section class="sec">
      <h2 class="h2">Escuchado recientemente</h2>
      <TrackList tracks={recent} limit={5} />
    </section>
  {/if}

  {#if loading}
    <section class="sec">
      <div class="skel-title"></div>
      <div class="grid">{#each Array(6) as _}<div class="skel-card"></div>{/each}</div>
    </section>
  {/if}

  {#each sections as s (s.title)}
    <section class="sec">
      <h2 class="h2">{s.title}</h2>
      {#if s.tracks.length && s.tracks[0].live}<Stations stations={s.tracks} limit={12} />{:else if s.tracks.length}<TrackList tracks={s.tracks} limit={8} />{/if}
      {#if s.albums.length}<AlbumGrid albums={s.albums} limit={12} />{/if}
      {#if s.artists?.length}<ArtistGrid artists={s.artists} limit={12} />{/if}
    </section>
  {/each}
</div>
