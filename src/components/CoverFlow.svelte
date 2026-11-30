<script>
  import { levels, useLevels } from '../lib/levels.js'

  let { cover = null, colors = [] } = $props()
  let el = $state()

  $effect(() => {
    const stop = useLevels()
    let raf
    let lv = 0
    let last = 0
    let sl = ''
    let sb = ''
    const tick = (now) => {
      raf = requestAnimationFrame(tick)
      if (now - last < 50 || document.hidden || el?.closest('.vbg')) return
      last = now
      const l = levels()
      lv += ((l.low * 0.7 + l.rms * 0.3) - lv) * 0.3
      if (el) {
        const a = lv.toFixed(2)
        const b = l.beat.toFixed(2)
        if (a !== sl) el.style.setProperty('--lv', (sl = a))
        if (b !== sb) el.style.setProperty('--bt', (sb = b))
      }
    }
    raf = requestAnimationFrame(tick)
    return () => {
      cancelAnimationFrame(raf)
      stop()
    }
  })
</script>

<div class="cf" bind:this={el} style={`--c1:${colors[0] || '#333'};--c4:${colors[3] || '#111'}`} aria-hidden="true">
  {#if cover}
    {#key cover}
      <div class="cf-in">
        <img class="cf-base" src={cover} alt="" />
        <img class="cf-l l1" src={cover} alt="" />
        <img class="cf-l l2" src={cover} alt="" />
        <img class="cf-l l3" src={cover} alt="" />
        <img class="cf-l l4" src={cover} alt="" />
      </div>
    {/key}
  {/if}
  <i class="cf-shade"></i>
</div>
