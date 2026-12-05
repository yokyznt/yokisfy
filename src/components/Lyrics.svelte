<script>
  import { player, livePos } from '../lib/state.svelte.js'

  let { lyr, time = 0, compact = false, style = 'glow', shift = 0 } = $props()
  let box = $state()
  let rail = $state()
  let offset = $state(0)
  let bh = $state(0)
  let bw = $state(0)

  let tq = $derived(Math.round(time * 24) / 24)
  let est = $derived(!!lyr?.auto)

  let items = $derived.by(() => {
    const ls = (lyr?.lines?.length ? lyr.lines : []).filter((l) => l.text.trim())
    const out = []
    if (!ls.length) return out
    if (est) return ls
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
    if (est) return -1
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
    if (est) {
      offset = 56
      return
    }
    const el = rail.querySelector(`[data-l="${i}"]`)
    if (!el) return
    offset = box.clientHeight * (compact ? 0.4 : window.innerWidth < 760 ? 0.42 : 0.5) - el.offsetTop - el.offsetHeight / 2
  })

  let manual = $state(0)
  let freeT
  let ty = null

  function nudge(dy) {
    const h = rail?.offsetHeight || 0
    manual = Math.max(-offset - h + (est ? (box?.clientHeight || 0) * 0.5 : 40), Math.min(-offset + (box?.clientHeight || 0) - 40, manual - dy))
    clearTimeout(freeT)
    if (!est) freeT = setTimeout(() => (manual = 0), 2600)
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

  $effect(() => {
    if (!rail) return
    const r = rail
    const slow = window.innerWidth < 760 || /android/i.test(navigator.userAgent)
    let raf
    let last = 0
    const tick = (n) => {
      raf = requestAnimationFrame(tick)
      if (n - last < (slow ? 30 : 12) || document.hidden) return
      last = n
      const t = livePos() - shift
      for (const el of r.querySelectorAll('.ly-line.on .kw')) {
        const a = +el.dataset.s
        const b = +el.dataset.e
        const p = t >= b ? 1 : t <= a ? 0 : (t - a) / Math.max(0.12, b - a)
        const v = p.toFixed(3)
        if (el._p !== v) {
          el._p = v
          el.style.setProperty('--p', v)
        }
      }
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  })
</script>

<div class="ly" class:compact class:ly-auto={est} data-ls={style} class:ly-free={manual !== 0} bind:this={box} bind:clientHeight={bh} bind:clientWidth={bw} onwheel={wheel} ontouchstart={tstart} ontouchmove={tmove} ontouchend={() => (ty = null)}>
  {#if est && !compact}<span class="ly-note">Letra sin tiempos · desliza para leer</span>{/if}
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
              <span class="ly-w kw" class:lit={p >= 100} class:ly-cur={i === cur && p > 0 && p < 100} data-s={w[0]} data-e={line.words[wi + 1]?.[0] ?? line.end} style={`--e:${emph(line, wi)};--i:${wi}`}>{w[1]}<span class="kw-f" aria-hidden="true">{w[1]}</span></span>
            {:else}
              <span class="ly-w" class:lit={p >= 100} style={`--p:${p}%;--i:${wi}`}>{w[1]}</span>
            {/if}
          {/each}
        {/if}
      </div>
    {/each}
  </div>
</div>
