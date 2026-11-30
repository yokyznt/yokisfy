<script>
  import { player } from '../lib/state.svelte.js'

  let { lyr, time = 0, compact = false, style = 'glow' } = $props()
  let box = $state()
  let rail = $state()
  let offset = $state(0)
  let bh = $state(0)
  let bw = $state(0)

  let tq = $derived(Math.round(time * 24) / 24)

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
      if (items[k].start <= tq + 0.08) i = k
      else break
    }
    return i
  })

  let gapP = $derived.by(() => {
    const it = items[cur]
    if (!it?.gap) return 0
    return Math.max(0, Math.min(1, (tq - it.start) / Math.max(0.5, it.end - it.start)))
  })

  function fill(line, wi) {
    const w = line.words[wi]
    const next = line.words[wi + 1]?.[0] ?? line.end
    const s = w[0]
    if (tq >= next) return 100
    if (tq <= s) return 0
    return Math.min(100, ((tq - s) / Math.max(0.12, next - s)) * 100)
  }

  function chars(text, p) {
    const cs = Array.from(text)
    const n = cs.filter((c) => c.trim()).length || 1
    let k = 0
    return cs.map((c) => {
      if (!c.trim()) return [c, -1]
      const a = (k / n) * 100
      const b = ((k + 1) / n) * 100
      k++
      return [c, p >= b ? 1 : p <= a ? 0 : Math.max(0.1, Math.round(((p - a) / (b - a)) * 10) / 10), k - 1]
    })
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
    offset = box.clientHeight * (compact ? 0.4 : window.innerWidth < 760 ? 0.42 : 0.5) - el.offsetTop - el.offsetHeight / 2
  })

  let manual = $state(0)
  let freeT
  let ty = null

  function nudge(dy) {
    const h = rail?.offsetHeight || 0
    manual = Math.max(-offset - h + 40, Math.min(-offset + (box?.clientHeight || 0) - 40, manual - dy))
    clearTimeout(freeT)
    freeT = setTimeout(() => (manual = 0), 2600)
  }

  function wheel(e) {
    e.preventDefault()
    nudge(e.deltaY)
  }

  function tstart(e) {
    ty = e.touches[0].clientY
  }

  function tmove(e) {
    if (ty === null) return
    const y = e.touches[0].clientY
    nudge(ty - y)
    ty = y
  }

  $effect(() => () => clearTimeout(freeT))
</script>

<div class="ly" class:compact class:ly-auto={lyr?.auto} data-ls={style} class:ly-free={manual !== 0} bind:this={box} bind:clientHeight={bh} bind:clientWidth={bw} onwheel={wheel} ontouchstart={tstart} ontouchmove={tmove} ontouchend={() => (ty = null)}>
  <div class="ly-rail" bind:this={rail} style={`transform:translate3d(0,${offset + manual}px,0)`}>
    {#each items as line, i (i)}
      {@const d = i - (cur < 0 ? 0 : cur)}
      <div class={`ly-line${line.gap ? ' ly-gap' : ''}${i === cur ? ' on' : ''}${i < cur ? ' past' : ''}${d === 1 ? ' next' : ''}`} data-l={i} data-kind={line.kind} style={`--d:${Math.min(5, Math.abs(d))}`}>
        {#if line.gap}
          <span class="ly-dots" class:end={line.kind === 'end'}><i style={`--f:${i === cur ? dot(0) : i < cur ? 1 : 0}`}></i><i style={`--f:${i === cur ? dot(1) : i < cur ? 1 : 0}`}></i><i style={`--f:${i === cur ? dot(2) : i < cur ? 1 : 0}`}></i></span>
        {:else}
          {#each line.words as w, wi}
            {@const p = i === cur ? fill(line, wi) : i < cur ? 100 : 0}
            {#if i === cur || i === cur - 1}
              <span class="ly-w chars" class:lit={p >= 100} class:ly-cur={i === cur && p > 0 && p < 100} style={`--e:${emph(line, wi)};--i:${wi}`}>{#each chars(w[1], p) as [c, f, k]}{#if f < 0}{c}{:else}<span class="ly-c" class:lit={f >= 1} class:ing={f > 0 && f < 1} style={`--k:${k}${f > 0 && f < 1 ? `;--f:${f}` : ''}`}>{c}</span>{/if}{/each}</span>
            {:else}
              <span class="ly-w" class:lit={p >= 100} style={`--p:${p}%;--i:${wi}`}>{w[1]}</span>
            {/if}
          {/each}
        {/if}
      </div>
    {/each}
  </div>
</div>
