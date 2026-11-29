<script>
  import { untrack } from 'svelte'
  import Cover from './Cover.svelte'
  import { api } from '../lib/api.js'
  import { levels, useLevels } from '../lib/levels.js'

  let { src = null, size = '300px', radius = 16 } = $props()
  let canvas = $state()
  let failed = $state(false)
  let shown = $state(false)

  const vert = `attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}`
  const frag = `precision highp float;
uniform sampler2D tex;uniform vec2 r;uniform float t;uniform float bt;uniform float lo;uniform float rad;uniform float on;
float h(float x){return fract(sin(x*127.1)*43758.5453);}
float n1(float x){float i=floor(x),f=fract(x);f=f*f*(3.-2.*f);return mix(h(i),h(i+1.),f);}
void main(){
  float x=gl_FragCoord.x/r.x;
  float v=(r.y-gl_FragCoord.y)/r.x;
  float P=15.;
  float ph=mod(t,P);
  float cyc=floor(t/P);
  float m=ph<3.?0.:ph<10.5?smoothstep(3.,10.5,ph):1.-smoothstep(10.5,14.,ph);
  m=pow(m,1.35)*on;
  float regen=ph>10.5?smoothstep(10.5,11.5,ph)*(1.-smoothstep(13.,15.,ph)):0.;
  float s=cyc*7.31;
  float wob=sin(v*11.+t*2.6)*.012+sin(v*23.-t*3.7)*.005;
  float xx=x+wob*m*(1.+lo*.8)+sin(v*26.-t*9.)*.006*regen;
  float D=(.12+.55*n1(xx*8.+s)+.55*pow(n1(xx*21.+s*1.7),3.)+.25*pow(n1(xx*47.+s*3.1),6.))*m*(1.+bt*.12);
  float sm=smoothstep(-.05,1.,v);
  float vv=v-D*sm;
  vec2 uv=vec2(xx,vv);
  vec2 q=abs(uv-.5)-.5+rad;
  float box=length(max(q,0.))+min(max(q.x,q.y),0.)-rad;
  float a=1.-smoothstep(-.004,.002,box);
  a*=step(0.,xx)*step(xx,1.);
  vec3 col=texture2D(tex,clamp(uv,0.,1.)).rgb;
  float e=.004;
  float g=(.55*n1((xx+e)*8.+s)-.55*n1((xx-e)*8.+s))*m*40.;
  col*=1.+clamp(g,-1.,1.)*.12*sm;
  col+=vec3(1.)*pow(max(0.,1.-abs(g-.6)),6.)*.12*m*sm;
  col=mix(col,col*1.08+.02,m*sm*.5);
  gl_FragColor=vec4(col*a,a);
}`

  $effect(() => {
    const url = src
    shown = false
    failed = false
    if (!url || !canvas) return
    const gl = canvas.getContext('webgl', { premultipliedAlpha: true, antialias: false, alpha: true })
    if (!gl) {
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
      failed = true
      return
    }
    gl.useProgram(pr)
    const U = {}
    for (const k of ['tex', 'r', 't', 'bt', 'lo', 'rad', 'on']) U[k] = gl.getUniformLocation(pr, k)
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
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img)
        ready = true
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
    const fit = () => {
      const k = Math.min(window.devicePixelRatio || 1, 2)
      canvas.width = Math.max(2, Math.round(canvas.clientWidth * k))
      canvas.height = Math.max(2, Math.round(canvas.clientHeight * k))
    }
    const ro = new ResizeObserver(fit)
    ro.observe(canvas)
    fit()
    const stop = untrack(useLevels)
    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
    const t0 = performance.now() - 2000
    let raf
    let lo = 0
    const draw = (now) => {
      raf = requestAnimationFrame(draw)
      if (!ready) return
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
      gl.drawArrays(gl.TRIANGLES, 0, 3)
    }
    raf = requestAnimationFrame(draw)
    return () => {
      dead = true
      cancelAnimationFrame(raf)
      ro.disconnect()
      stop()
      gl.getExtension('WEBGL_lose_context')?.loseContext()
    }
  })
</script>

<div class="melt" style={`width:${size};height:${size}`}>
  {#if failed || !src}
    <Cover {src} {size} {radius} />
  {:else}
    {#if !shown}<Cover {src} {size} {radius} />{/if}
    {#key src}
      <canvas class="melt-c" class:on={shown} bind:this={canvas} aria-hidden="true"></canvas>
    {/key}
  {/if}
</div>
