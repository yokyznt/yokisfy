<script>
  import { go, splitArtists } from '../lib/state.svelte.js'

  let { name = '', live = false, cls = 'link-artist' } = $props()
  let list = $derived(splitArtists(name))
</script>

{#if live || list.length < 2}
  <button class={cls} onclick={() => !live && go('artist', list[0] || name)}>{name}</button>
{:else}
  {#each list as a, i (a)}<button class={cls} onclick={() => go('artist', a)}>{a}</button>{#if i < list.length - 1}<span class="artist-sep">, </span>{/if}{/each}
{/if}
