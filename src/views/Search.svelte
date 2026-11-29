<script>
  import Icon from '../components/Icon.svelte'
  import TrackList from '../components/TrackList.svelte'
  import AlbumGrid from '../components/AlbumGrid.svelte'
  import ArtistGrid from '../components/ArtistGrid.svelte'
  import Stations from '../components/Stations.svelte'
  import { api } from '../lib/api.js'
  import { ui } from '../lib/state.svelte.js'

  let q = $state(ui.searchQ ?? ui.searchCache.q)
  $effect(() => {
    const v = ui.searchQ
    if (v === undefined || v === q) return
    q = v
    run(v)
  })
  let results = $state(ui.searchCache.results)
  let quick = $state(null)
  let loading = $state(false)
  let showAll = $state(false)
  let input = $state()
  let timer
  let seq = 0

  $effect(() => {
    input?.focus()
  })

  function run(value) {
    clearTimeout(timer)
    const v = value.trim()
    if (!v) {
      results = null
      ui.searchCache = { q: '', results: null }
      return
    }
    const mq = seq + 1
    api.quickSearch(v).then((r) => {
      if (seq <= mq && r.q === v) quick = r
    }).catch(() => {})
    timer = setTimeout(async () => {
      const my = ++seq
      loading = true
      try {
        const r = await api.search(v)
        if (my !== seq) return
        results = r
        quick = null
        showAll = false
        ui.searchCache = { q: v, results: r }
      } finally {
        if (my === seq) loading = false
      }
    }, 450)
  }

  let tracks = $derived(results ? results.tracks : [])
  let albums = $derived(results ? results.albums : [])
  let artists = $derived(results ? results.artists || [] : [])
  let stations = $derived(results ? results.stations || [] : [])
  const genres = ['jazz', 'lo-fi', 'rock', 'electrónica', 'clásica', 'hip hop', 'ambient', 'folk', 'funk', 'reggae', 'blues', 'piano']
</script>

<div class="page">
  <div class="search-bar">
    <Icon name="search" size={20} />
    <input bind:this={input} bind:value={q} oninput={() => run(q)} placeholder="Canciones, artistas o álbumes" aria-label="Buscar" spellcheck="false" />
    {#if loading}<span class="spin"></span>{:else if q}<button class="icon-btn sm" onclick={() => { q = ''; run('') }} aria-label="Borrar"><Icon name="close" size={16} /></button>{/if}
  </div>

  {#if quick && (loading || !results || ui.searchCache.q !== q.trim())}
    <section class="sec">
      <h2 class="h2">Resultados rápidos</h2>
      <TrackList tracks={quick.tracks} radio />
      {#if quick.artists.length}<ArtistGrid artists={quick.artists} limit={4} />{/if}
    </section>
  {:else if !results}
    <h2 class="h2">Explorar</h2>
    <div class="genres">
      {#each genres as g, i}
        <button class="genre" style={`--h:${(i * 37) % 360}`} onclick={() => { q = g; run(g) }}>{g}</button>
      {/each}
    </div>
  {:else}
    {#each results.warnings as w}<p class="warn">{w}</p>{/each}

    {#if tracks.length}
      <section class="sec">
        <div class="sec-head">
          <h2 class="h2">Canciones</h2>
          {#if tracks.length > 6}<button class="link" onclick={() => (showAll = !showAll)}>{showAll ? 'Ver menos' : `Ver las ${tracks.length}`}</button>{/if}
        </div>
        <TrackList {tracks} limit={showAll ? 0 : 6} radio />
      </section>
    {/if}
    {#if artists.length}
      <section class="sec">
        <h2 class="h2">Artistas</h2>
        <ArtistGrid {artists} limit={6} />
      </section>
    {/if}
    {#if albums.length}
      <section class="sec">
        <h2 class="h2">Álbumes</h2>
        <AlbumGrid {albums} limit={12} />
      </section>
    {/if}
    {#if stations.length}
      <section class="sec">
        <h2 class="h2">Radios en vivo</h2>
        <Stations {stations} limit={6} />
      </section>
    {/if}
    {#if !tracks.length && !albums.length && !artists.length && !stations.length && !loading}
      <p class="empty">Sin resultados para “{ui.searchCache.q}”.</p>
    {/if}
  {/if}
</div>
