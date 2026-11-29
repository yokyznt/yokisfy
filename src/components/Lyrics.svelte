<script>
  import { api } from '../lib/api.js'
  import { player } from '../lib/state.svelte.js'

  let { lyr, time = 0, compact = false, style = 'glow' } = $props()
  let box = $state()
  let rail = $state()
  let offset = $state(0)
  let bh = $state(0)
  let bw = $state(0)

  let items = $derived.by(() => {
    const ls = (lyr?.lines?.length ? lyr.lines : []).filter((l) => l.text.trim())
    const out = []
    if (!ls.length) return out
    if (ls[0].start > 3) out.push({ gap: true, start: 0, end: ls[0].start, kind: 'start' })
    ls.forEach((l, k) => {
      out.push(l)
      const next = ls[k + 1]
      const end = Math.max(l.end, l.start + 1)
      if (next && next.start - end > 4) out.push({ gap: true, start: end + 0.4, end: next.start, kind: 'pause' })
    })
    const last = ls[ls.length - 1]
    const dur = player.duration || 0
    out.push({ gap: true, start: Math.max(last.end, last.start + 1) + 0.6, end: dur > last.end + 2 ? dur : Math.max(last.end, last.start + 1) + 6, kind: 'end' })
    return out
  })

  let cur = $derived.by(() => {
    let i = -1
    for (let k = 0; k < items.length; k++) {
      if (items[k].start <= time + 0.08) i = k
      else break
    }
    return i
  })

  let gapP = $derived.by(() => {
    const it = items[cur]
    if (!it?.gap) return 0
    return Math.max(0, Math.min(1, (time - it.start) / Math.max(0.5, it.end - it.start)))
  })

  function fill(line, wi) {
    const w = line.words[wi]
    const next = line.words[wi + 1]?.[0] ?? line.end
    const s = w[0]
    if (time >= next) return 100
    if (time <= s) return 0
    return Math.min(100, ((time - s) / Math.max(0.12, next - s)) * 100)
  }

  function emph(line, wi) {
    const w = line.words[wi]
    const next = line.words[wi + 1]?.[0] ?? line.end
    return Math.max(0, Math.min(1, (next - w[0] - 0.25) / 1.1)).toFixed(2)
  }

  function dot(k) {
    const p = gapP * 3 - k
    return Math.max(0, Math.min(1, p)).toFixed(2)
  }

  $effect(() => {
    const i = cur < 0 ? 0 : cur
    style
    items
    bh
    bw
    if (!rail || !box) return
    const el = rail.querySelector(`[data-l="${i}"]`)
    if (!el) return
    offset = box.clientHeight * (compact ? 0.4 : 0.5) - el.offsetTop - el.offsetHeight / 2
  })

  function jump(t) {
    player.position = t
    player.at = performance.now()
    api.seek(Math.max(0, t - 0.05))
  }
</script>

<div class="ly" class:compact class:ly-auto={lyr?.auto} data-ls={style} bind:this={box} bind:clientHeight={bh} bind:clientWidth={bw}>
  <div class="ly-rail" bind:this={rail} style={`transform:translate3d(0,${offset}px,0)`}>
    {#each items as line, i (i)}
      {@const d = i - (cur < 0 ? 0 : cur)}
      <button class="ly-line" class:ly-gap={line.gap} class:on={i === cur} class:past={i < cur} class:next={d === 1} data-l={i} data-kind={line.kind} style={`--d:${Math.min(5, Math.abs(d))}`} onclick={() => jump(line.start)}>
        {#if line.gap}
          <span class="ly-dots" class:end={line.kind === 'end'}><i style={`--f:${i === cur ? dot(0) : i < cur ? 1 : 0}`}></i><i style={`--f:${i === cur ? dot(1) : i < cur ? 1 : 0}`}></i><i style={`--f:${i === cur ? dot(2) : i < cur ? 1 : 0}`}></i></span>
        {:else}
          {#each line.words as w, wi}
            {@const p = i === cur ? fill(line, wi) : i < cur ? 100 : 0}
            <span class="ly-w" class:lit={p >= 100} class:ly-cur={p > 0 && p < 100} style={`--p:${p}%;--e:${emph(line, wi)};--i:${wi}`}>{w[1]}</span>
          {/each}
        {/if}
      </button>
    {/each}
  </div>
</div>
