<script>
  import { go, splitArtists } from '../lib/state.svelte.js'

  let { name = '', live = false, cls = 'link-artist', inline = false } = $props()
  let list = $derived(live ? [name] : splitArtists(name))

  function open(e, a) {
    e.stopPropagation()
    e.preventDefault()
    if (!live) go('artist', a)
  }
</script>

<span class="artists">
  {#each list as a (a)}
    {#if inline}
      <span class={cls} role="link" tabindex="-1" onclick={(e) => open(e, a)} onkeydown={(e) => e.key === 'Enter' && open(e, a)}>{a}</span>
    {:else}
      <button class={cls} onclick={(e) => open(e, a)}>{a}</button>
    {/if}
  {/each}
</span>
