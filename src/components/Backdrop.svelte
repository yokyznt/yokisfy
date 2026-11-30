<script>
  import { levels, useLevels } from '../lib/levels.js'
  import { ui } from '../lib/state.svelte.js'

  let { cover = null, colors = [], intense = false } = $props()
  let el = $state()

  $effect(() => {
    const stop = useLevels()
    let raf
    let last = 0
    let sl = ''
    let sb = ''
    const gap = window.innerWidth < 760 || /android/i.test(navigator.userAgent) ? 66 : 33
    const tick = (now) => {
      raf = requestAnimationFrame(tick)
      if (now - last < gap || document.hidden || (ui.fullPlayer && !el?.closest('.fp')) || el?.closest('.vbg')) return
      last = now
      const l = levels()
      if (el) {
        const a = (intense ? l.low : l.rms * 0.6).toFixed(2)
        const b = l.beat.toFixed(2)
        if (a !== sl) el.style.setProperty('--lv', (sl = a))
        if (b !== sb) el.style.setProperty('--beat', (sb = b))
      }
    }
    raf = requestAnimationFrame(tick)
    return () => {
      cancelAnimationFrame(raf)
      stop()
    }
  })
</script>

<div class="bd" bind:this={el} style={`--c1:${colors[0] || '#7c5cff'};--c2:${colors[1] || '#ff4d8d'};--c3:${colors[2] || '#2bd4c5'};--c4:${colors[3] || '#111'}`} aria-hidden="true">
  {#if cover}<img class="bd-cover" src={cover} alt="" />{/if}
  <i class="bd-blob b1"></i>
  <i class="bd-blob b2"></i>
  <i class="bd-blob b3"></i>
  <i class="bd-shade"></i>
</div>
