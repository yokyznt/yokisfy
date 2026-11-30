<script>
  import { untrack } from 'svelte'
  import Cover from './Cover.svelte'
  import { api } from '../lib/api.js'
  import { levels, useLevels } from '../lib/levels.js'

  let { src = null, size = '300px', radius = 16, bg = false } = $props()
  let host = $state()
  let url0 = $derived(src)
  let failed = $state(false)
  let shown = $state(false)

  const vert = `attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}`
  const frag = `precision highp float;
uniform sampler2D tex;uniform vec2 r;uniform float t;uniform float bt;uniform float lo;uniform float rad;uniform float on;uniform float bg;
float h(float x){return fract(sin(x*127.1)*43758.5453);}
float n1(float x){float i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(h(i),h(i+1.),f);}
float pp(float y){return 1.-abs(1.-mod(y,2.));}
float boxa(vec2 uv){vec2 q=abs(uv-.5)-.5+rad;float b=length(max(q,0.))+min(max(q.x,q.y),0.)-rad;return (1.-smoothstep(-.004,.002,b))*step(0.,uv.x)*step(uv.x,1.);}
void main(){
  float x=gl_FragCoord.x/r.x;
  float v=(r.y-gl_FragCoord.y)/(bg>.5?r.y:r.x);
  float wob=(sin(v*9.+t*1.6+x*5.)*.010+sin(v*23.-t*2.7)*.004)*on;
  float xx=x+wob*(1.+lo);
  float D=(.22+.6*n1(xx*8.)+.45*pow(n1(xx*21.+4.),3.)+.22*pow(n1(xx*47.+9.),6.))*(1.+bt*.15+lo*.25)*on;
  float sm=bg>.5?.35+.65*v:smoothstep(-.05,1.,v);
  float p1=fract(t*.11);
  float p2=fract(t*.11+.5);
  float w1=1.-abs(1.-2.*p1);
  float w2=1.-w1;
  vec2 u1=vec2(xx,v-p1*D*sm);
  vec2 u2=vec2(xx,v-p2*D*sm);
  float a1=1.;float a2=1.;
  if(bg>.5){u1.y=pp(u1.y);u2.y=pp(u2.y);u1.x=pp(u1.x);u2.x=pp(u2.x);}
  else{a1=boxa(u1);a2=boxa(u2);}
  vec3 c1=texture2D(tex,clamp(u1,0.,1.)).rgb;
  vec3 c2=texture2D(tex,clamp(u2,0.,1.)).rgb;
  float a=a1*w1+a2*w2;
  vec3 col=(c1*a1*w1+c2*a2*w2)/max(a,1e-4);
  float e=.004;
  float g=(n1((xx+e)*8.)-n1((xx-e)*8.))*22.*on;
  col*=1.+clamp(g,-1.,1.)*.10*sm;
  col+=vec3(1.)*pow(max(0.,1.-abs(g-.6)),6.)*.10*sm*on;
  if(bg>.5){col=mix(vec3(dot(col,vec3(.333))),col,1.3)*(.62+lo*.12);a=1.;}
  gl_FragColor=vec4(col*a,a);
}`

  $effect(() => {
    const url = url0
    const box = host
    untrack(() => {
      shown = false
      failed = false
    })
    if (!url || !box) return
    const canvas = document.createElement('canvas')
    canvas.className = 'melt-c'
    canvas.setAttribute('aria-hidden', 'true')
    box.appendChild(canvas)
    const gl = canvas.getContext('webgl', { premultipliedAlpha: true, antialias: false, alpha: true, powerPreference: 'low-power' })
    if (!gl) {
      canvas.remove()
      failed = true
      return
    }
    const sh = (type, code) => {
      const s = gl.createShader(type)
      gl.shaderSource(s, code)
      gl.compileShader(s)
      return s
    }
    const pr = gl.createProgram()
    gl.attachShader(pr, sh(gl.VERTEX_SHADER, vert))
    gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, frag))
    gl.bindAttribLocation(pr, 0, 'p')
    gl.linkProgram(pr)
    if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) {
      gl.getExtension('WEBGL_lose_context')?.loseContext()
      canvas.remove()
      failed = true
      return
    }
    gl.useProgram(pr)
    const U = {}
    for (const k of ['tex', 'r', 't', 'bt', 'lo', 'rad', 'on', 'bg']) U[k] = gl.getUniformLocation(pr, k)
    const buf = gl.createBuffer()
    gl.bindBuffer(gl.ARRAY_BUFFER, buf)
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
    gl.enableVertexAttribArray(0)
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
    const tx = gl.createTexture()
    let ready = false
    let dead = false
    const img = new Image()
    img.onload = () => {
      if (dead) return
      gl.bindTexture(gl.TEXTURE_2D, tx)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      try {
        let srcImg = img
        if (bg) {
          const c2 = document.createElement('canvas')
          c2.width = 36
          c2.height = 36
          const x2 = c2.getContext('2d')
          x2.filter = 'blur(2px) saturate(1.4)'
          x2.drawImage(img, -3, -3, 42, 42)
          srcImg = c2
        }
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, srcImg)
        ready = true
        canvas.classList.add('on')
        shown = true
      } catch {
        failed = true
      }
    }
    img.onerror = () => !dead && (failed = true)
    const load = async () => {
      let s = url
      if (/^https?:/.test(url)) {
        try {
          s = await api.imageData(url)
        } catch {
          s = url
        }
      }
      if (!dead) img.src = s
    }
    untrack(load)
    const mobile = window.innerWidth < 760 || /android/i.test(navigator.userAgent)
    let lastDraw = 0
    const fit = () => {
      const k = bg ? (mobile ? 0.22 : 0.32) : mobile ? Math.min(window.devicePixelRatio || 1, 1.25) : Math.min(window.devicePixelRatio || 1, 2)
      canvas.width = Math.max(2, Math.round(canvas.clientWidth * k))
      canvas.height = Math.max(2, Math.round(canvas.clientHeight * k))
    }
    const ro = new ResizeObserver(fit)
    ro.observe(canvas)
    fit()
    let vis = true
    const io = new IntersectionObserver(([e]) => (vis = e.isIntersecting))
    io.observe(canvas)
    const stop = untrack(useLevels)
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    const t0 = performance.now() - 2000
    let raf
    let lo = 0
    const draw = (now) => {
      raf = requestAnimationFrame(draw)
      if (!ready || !vis || document.hidden || (bg && canvas.closest('.vbg'))) return
      if (now - lastDraw < (mobile ? 32 : 15)) return
      lastDraw = now
      const l = levels()
      lo += (l.low - lo) * 0.15
      gl.viewport(0, 0, canvas.width, canvas.height)
      gl.clearColor(0, 0, 0, 0)
      gl.clear(gl.COLOR_BUFFER_BIT)
      gl.uniform1i(U.tex, 0)
      gl.uniform2f(U.r, canvas.width, canvas.height)
      gl.uniform1f(U.t, (now - t0) / 1000)
      gl.uniform1f(U.bt, l.beat)
      gl.uniform1f(U.lo, lo)
      gl.uniform1f(U.rad, (radius / Math.max(1, canvas.clientWidth)) || 0.05)
      gl.uniform1f(U.on, reduce ? 0 : 1)
      gl.uniform1f(U.bg, bg ? 1 : 0)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
    }
    raf = requestAnimationFrame(draw)
    return () => {
      dead = true
      cancelAnimationFrame(raf)
      ro.disconnect()
      io.disconnect()
      stop()
      gl.getExtension('WEBGL_lose_context')?.loseContext()
      canvas.remove()
    }
  })
</script>

{#if bg}
  <div class="melt melt-bg">
    {#if failed || !shown}{#if src}<img class="melt-fb" {src} alt="" />{/if}{/if}
    <div class="melt-box" bind:this={host}></div>
  </div>
{:else}
  <div class="melt" style={`width:${size};height:${size}`}>
    {#if failed || !src || !shown}<Cover {src} {size} {radius} />{/if}
    <div class="melt-box" bind:this={host}></div>
  </div>
{/if}
