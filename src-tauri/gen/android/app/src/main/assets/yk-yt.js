(function () {
  if (!/youtube/.test(location.hostname) || window.__ykHook) return
  window.__ykHook = 1
  var css = '.ytp-caption-window-container,.caption-window,.ytp-caption-segment{display:none!important}video{object-fit:cover!important;width:100%!important;height:100%!important;left:0!important;top:0!important}.html5-video-container,.html5-video-player{width:100%!important;height:100%!important}'
  function addCss() {
    var p = document.head || document.documentElement
    if (!p) return setTimeout(addCss, 50)
    var s = document.createElement('style')
    s.textContent = css
    p.appendChild(s)
  }
  addCss()
  var want = 1
  var eq = { enabled: false, gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], preamp: 0, karaoke: false, kamt: 0.9 }
  var FQ = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]
  var ctx, gain, comp, post, node, el, bands, pre, dry, wet, voc
  function need() {
    return want > 1.001 || (eq.enabled && (eq.preamp !== 0 || eq.gains.some(function (g) { return Math.abs(g) > 0.01 }))) || eq.karaoke
  }
  function filt(type, f) {
    var b = ctx.createBiquadFilter()
    b.type = type
    b.frequency.value = f
    b.Q.value = 0.7071
    return b
  }
  function chain(v) {
    if (el === v && ctx) return
    try {
      ctx = ctx || new (window.AudioContext || window.webkitAudioContext)({ latencyHint: 'playback' })
      node = ctx.createMediaElementSource(v)
      el = v
      pre = ctx.createGain()
      bands = FQ.map(function (f, k) {
        var b = ctx.createBiquadFilter()
        b.type = k === 0 ? 'lowshelf' : k === FQ.length - 1 ? 'highshelf' : 'peaking'
        b.frequency.value = f
        b.Q.value = 1.1
        b.gain.value = 0
        return b
      })
      dry = ctx.createGain()
      wet = ctx.createGain()
      wet.gain.value = 0
      gain = ctx.createGain()
      comp = ctx.createDynamicsCompressor()
      post = ctx.createGain()
      node.connect(pre)
      var last = pre
      bands.forEach(function (b) {
        last.connect(b)
        last = b
      })
      last.connect(dry)
      dry.connect(gain)
      var split = ctx.createChannelSplitter(2)
      last.connect(split)
      var mid = ctx.createGain()
      mid.gain.value = 0.5
      mid.channelCount = 1
      mid.channelCountMode = 'explicit'
      split.connect(mid, 0)
      split.connect(mid, 1)
      var negR = ctx.createGain()
      negR.gain.value = -1
      split.connect(negR, 1)
      var side = ctx.createGain()
      side.gain.value = 0.625
      side.channelCount = 1
      side.channelCountMode = 'explicit'
      split.connect(side, 0)
      negR.connect(side)
      var sideN = ctx.createGain()
      sideN.gain.value = -1
      side.connect(sideN)
      var lo1 = filt('lowpass', 160), lo2 = filt('lowpass', 160), hi1 = filt('highpass', 7000), hi2 = filt('highpass', 7000)
      mid.connect(lo1)
      lo1.connect(lo2)
      mid.connect(hi1)
      hi1.connect(hi2)
      var band = ctx.createGain()
      mid.connect(band)
      var nl = ctx.createGain()
      nl.gain.value = -1
      lo2.connect(nl)
      nl.connect(band)
      var nh = ctx.createGain()
      nh.gain.value = -1
      hi2.connect(nh)
      nh.connect(band)
      voc = ctx.createGain()
      voc.gain.value = 0.1
      band.connect(voc)
      var kept = ctx.createGain()
      kept.channelCount = 1
      kept.channelCountMode = 'explicit'
      lo2.connect(kept)
      hi2.connect(kept)
      voc.connect(kept)
      var merge = ctx.createChannelMerger(2)
      side.connect(merge, 0, 0)
      sideN.connect(merge, 0, 1)
      kept.connect(merge, 0, 0)
      kept.connect(merge, 0, 1)
      merge.connect(wet)
      wet.connect(gain)
      gain.connect(comp)
      comp.connect(post)
      post.connect(ctx.destination)
    } catch (e) {}
  }
  function apply() {
    var v = document.querySelector('video')
    if (!v) return
    if (need()) chain(v)
    if (!gain) return
    if (ctx.state === 'suspended') ctx.resume()
    var t = ctx.currentTime
    var on = eq.enabled
    bands.forEach(function (b, k) {
      b.gain.setTargetAtTime(on ? Math.max(-12, Math.min(12, eq.gains[k] || 0)) : 0, t, 0.06)
    })
    pre.gain.setTargetAtTime(on ? Math.pow(10, Math.max(-6, Math.min(12, eq.preamp || 0)) / 20) : 1, t, 0.06)
    dry.gain.setTargetAtTime(eq.karaoke ? 0 : 1, t, 0.08)
    wet.gain.setTargetAtTime(eq.karaoke ? 1 : 0, t, 0.08)
    voc.gain.setTargetAtTime(1 - Math.max(0, Math.min(1, eq.kamt)), t, 0.08)
    var loud = want > 1.001 || (on && (eq.preamp > 0 || eq.gains.some(function (g) { return g > 0.5 })))
    gain.gain.setTargetAtTime(want, t, 0.05)
    comp.threshold.setTargetAtTime(loud ? -14 : 0, t, 0.05)
    comp.knee.value = loud ? 6 : 0
    comp.ratio.setTargetAtTime(loud ? 12 : 1, t, 0.05)
    comp.attack.value = 0.002
    comp.release.value = 0.09
    post.gain.setTargetAtTime(want > 1.001 ? Math.sqrt(want) : 1, t, 0.05)
    v.dataset.ykEq = (on ? eq.gains.map(Math.round).join(',') : 'off') + (eq.karaoke ? ':k' + Math.round(eq.kamt * 100) : '') + ':' + ctx.state
  }
  window.addEventListener('message', function (e) {
    var d = e.data
    if (typeof d === 'string' && (d.indexOf('ykBoost') >= 0 || d.indexOf('ykEq') >= 0)) {
      try {
        d = JSON.parse(d)
      } catch (x) {
        return
      }
    }
    if (!d) return
    if (typeof d.ykBoost === 'number') want = Math.pow(10, Math.max(0, Math.min(20, d.ykBoost)) / 20)
    if (d.ykEq && typeof d.ykEq === 'object') {
      eq = { enabled: !!d.ykEq.enabled, gains: Array.isArray(d.ykEq.gains) && d.ykEq.gains.length === 10 ? d.ykEq.gains.map(Number) : eq.gains, preamp: Number(d.ykEq.preamp) || 0, karaoke: !!d.ykEq.karaoke, kamt: typeof d.ykEq.kamt === 'number' ? d.ykEq.kamt : 0.9 }
    }
    if (typeof d.ykBoost === 'number' || d.ykEq) apply()
  })
  setInterval(function () {
    if (need() || gain) apply()
  }, 1500)
})()
