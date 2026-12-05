<script>
  let { p = 0, seed = '', rows = 6, gap = 3, dot = 3 } = $props()
  let cv = $state()
  let w = $state(0)
  let h = $state(0)

  function heights(n) {
    let s = 7
    for (const c of String(seed)) s = (s * 31 + c.charCodeAt(0)) % 233280
    const rnd = () => (s = (s * 9301 + 49297) % 233280) / 233280
    const raw = Array.from({ length: n }, (_, i) => 0.25 + 0.75 * Math.abs(Math.sin(i * 0.31 + rnd() * 2)) * (0.45 + rnd() * 0.55))
    return raw.map((v, i) => (v + (raw[i - 1] ?? v) + (raw[i + 1] ?? v)) / 3)
  }

  let cols = $derived(Math.max(8, Math.floor((w + gap) / (dot + gap))))
  let hs = $derived(heights(cols))

  $effect(() => {
    if (!cv || !w || !h) return
    const k = Math.min(window.devicePixelRatio || 1, 2)
    cv.width = Math.round(w * k)
    cv.height = Math.round(h * k)
    const x = cv.getContext('2d')
    x.setTransform(k, 0, 0, k, 0, 0)
    x.clearRect(0, 0, w, h)
    const step = dot + gap
    const rr = Math.max(1, Math.min(rows, Math.floor((h + gap) / step)))
    const head = Math.min(cols - 1, Math.floor(p * cols))
    for (let i = 0; i < cols; i++) {
      const n = Math.max(1, Math.round(hs[i] * rr))
      x.fillStyle = i === head && p > 0 ? '#d71921' : i < head ? '#fff' : '#4d4d4d'
      for (let j = 0; j < n; j++) {
        x.beginPath()
        x.arc(i * step + dot / 2, h - (j * step + dot / 2), dot / 2, 0, Math.PI * 2)
        x.fill()
      }
    }
  })
</script>

<span class="dw" bind:clientWidth={w} bind:clientHeight={h}><canvas bind:this={cv} aria-hidden="true"></canvas></span>
