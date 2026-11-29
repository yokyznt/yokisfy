<script>
  import { outputMenu } from '../lib/actions.js'
  import { getVersion } from '@tauri-apps/api/app'
  import { checkUpdate } from '../lib/update.js'
  import Icon from '../components/Icon.svelte'
  import { api } from '../lib/api.js'
  import { ui, setTheme, toast, THEMES, look, setLook, resetLook, ACCENTS, BACKGROUNDS, FONTS } from '../lib/state.svelte.js'
  import { open } from '@tauri-apps/plugin-dialog'
  import { openUrl } from '@tauri-apps/plugin-opener'

  let jid = $state(ui.settings.jamendo_client_id || '')
  let saved = $state('')
  let timer

  async function save(key, value) {
    await api.setSetting(key, value)
    ui.settings = await api.settings()
    saved = 'Guardado'
    clearTimeout(timer)
    timer = setTimeout(() => (saved = ''), 1600)
  }

  function saveJid() {
    clearTimeout(timer)
    timer = setTimeout(async () => {
      await save('jamendo_client_id', jid.trim())
      ui.homeCache = null
    }, 800)
  }

  async function pickDir() {
    const d = await open({ directory: true, defaultPath: ui.settings.download_dir_effective })
    if (d) {
      await save('download_dir', d)
      toast('Carpeta de descargas cambiada')
    }
  }

  let hq = $derived((ui.settings.stream_quality || 'alta') !== 'normal')
  let fmt = $derived(ui.settings.download_format || 'ask')
  let auto = $derived(ui.settings.autoplay !== 'off')
  let xf = $derived(Number(ui.settings.crossfade ?? 5))
  let autosync = $derived(ui.settings.autosync !== 'off')
  let lastSync = $derived.by(() => {
    try {
      return ui.settings.last_sync ? JSON.parse(ui.settings.last_sync) : null
    } catch {
      return null
    }
  })
  let syncing = $state(false)
  let acUser = $state('')
  let acPass = $state('')
  let acBusy = $state(false)
  let account = $derived(ui.settings.account_user || '')
  async function login(e) {
    e.preventDefault()
    acBusy = true
    try {
      const r = await api.accountLogin(acUser, acPass)
      acPass = ''
      ui.settings = await api.settings()
      loadSrv()
      toast(r.linked ? `Sesión iniciada · ${r.user}` : `Sesión iniciada · PC sin conexión`)
    } catch (err) {
      toast(String(err))
    }
    acBusy = false
  }
  async function logout() {
    await api.accountLogout()
    ui.settings = await api.settings()
    loadSrv()
    toast('Sesión cerrada')
  }
  function ago(s) {
    const m = Math.round((Date.now() / 1000 - s) / 60)
    return m < 1 ? 'hace un momento' : m < 60 ? `hace ${m} min` : `hace ${Math.round(m / 60)} h`
  }
  async function syncNow() {
    syncing = true
    try {
      const r = await api.pcSync()
      const n = (r.missing?.length || 0) + (r.theirs || 0)
      toast(`Listo con ${r.name}: ${r.received + r.sent} cambios${n ? `, ${n} descargas en camino` : ''}`)
      ui.settings.last_sync = JSON.stringify({ name: r.name, at: Math.floor(Date.now() / 1000) })
    } catch (e) {
      toast(String(e))
    }
    syncing = false
  }
  let srv = $state({ on: false })
  let srvT
  async function loadSrv() {
    srv = await api.serverInfo()
    clearTimeout(srvT)
    if (srv.on && !srv.public && !ui.settings.mobile && ui.settings.internet !== 'off') srvT = setTimeout(loadSrv, 3000)
  }
  loadSrv()
  $effect(() => () => clearTimeout(srvT))
  let saver = $derived(ui.settings.data_saver === 'on')
  let dinfo = $state({ saved: 0, ready: 0 })
  async function loadData() {
    dinfo = await api.dataInfo().catch(() => dinfo)
  }
  loadData()
  async function toggleSaver() {
    await save('data_saver', saver ? 'off' : 'on')
    if (!saver) return
    toast(ui.metered ? 'Con datos: solo descargado' : 'Descargando favoritas y mixes')
    setTimeout(loadData, 4000)
  }
  function size(b) {
    return b >= 1e9 ? `${(b / 1e9).toFixed(2)} GB` : `${Math.round(b / 1e6)} MB`
  }
  function copy(v) {
    navigator.clipboard.writeText(v)
    toast('Copiado')
  }
  let version = $state('')
  getVersion().then((v) => (version = v))
  function report() {
    const body = `**Qué pasó:**\n\n**Qué esperabas:**\n\n---\nYokisfy ${version} · ${ui.settings.mobile ? 'Android' : 'Windows'} · ${navigator.userAgent}`
    openUrl(`https://github.com/yokyznt/yokisfy/issues/new?body=${encodeURIComponent(body)}`)
  }
</script>

<div class="page narrow stg">
  <div class="sec-head">
    <h1 class="h1">Ajustes</h1>
    <span class="saved mono" class:show={saved}>{saved}</span>
  </div>

  <section class="stg-card stg-acct">
    {#if account}
      <div class="acct-row">
        <span class="acct-av">{account.slice(0, 1).toUpperCase()}</span>
        <span class="acct-id">
          <b>{account}</b>
          <small class:ok={ui.settings.mobile ? !!lastSync : srv.public}>
            {#if ui.settings.mobile}{lastSync ? `Sincronizado ${ago(lastSync.at)}` : 'Esperando a la PC'}{:else}{srv.public ? 'En línea · PC y celular unidos' : 'Conectando…'}{/if}
          </small>
        </span>
        <button class="icon-btn" onclick={syncNow} disabled={syncing} aria-label="Sincronizar" title="Sincronizar"><Icon name="sync" size={18} /></button>
        <button class="btn ghost sm" onclick={logout}>Salir</button>
      </div>
      <div class="stg-row">
        <span class="stg-n">Sincronizar me gusta, playlists y descargas</span>
        <button class="switch" role="switch" aria-checked={autosync} aria-label="Sincronizar" onclick={() => save('autosync', autosync ? 'off' : 'on')}><i></i></button>
      </div>
    {:else}
      <div class="acct-head">
        <span class="acct-av ghost"><Icon name="sync" size={20} /></span>
        <span class="acct-id"><b>Cuenta Yokisfy</b><small>Misma cuenta en PC y celular · biblioteca y reproductor compartidos</small></span>
      </div>
      <form class="acct-form" onsubmit={login}>
        <input class="field" bind:value={acUser} placeholder="Usuario" aria-label="Usuario" autocapitalize="off" spellcheck="false" autocomplete="username" />
        <input class="field" type="password" bind:value={acPass} placeholder="Contraseña" aria-label="Contraseña" autocomplete="current-password" />
        <button class="btn primary" disabled={acBusy || acUser.trim().length < 3 || acPass.length < 6}>{acBusy ? 'Entrando…' : 'Entrar'}</button>
      </form>
    {/if}
  </section>

  <h2 class="stg-h">Reproducción</h2>
  <section class="stg-card">
    <div class="stg-row">
      <span class="stg-n">Desvanecer entre canciones</span>
      <span class="stg-inline"><input type="range" class="range" min="0" max="12" step="1" value={xf} style={`--p:${(xf / 12) * 100}%`} oninput={(e) => (ui.settings.crossfade = e.currentTarget.value)} onchange={(e) => save('crossfade', e.currentTarget.value)} aria-label="Segundos de desvanecimiento" /><span class="set-val">{xf ? `${xf} s` : 'no'}</span></span>
    </div>
    <div class="stg-row">
      <span class="stg-n">Volumen parejo</span>
      <button class="switch" role="switch" aria-checked={ui.settings.normalize !== 'off'} aria-label="Volumen parejo" onclick={() => save('normalize', ui.settings.normalize === 'off' ? 'on' : 'off')}><i></i></button>
    </div>
    <div class="stg-row">
      <span class="stg-n">Radio al terminar la cola</span>
      <button class="switch" role="switch" aria-checked={auto} aria-label="Radio automática" onclick={() => save('autoplay', auto ? 'off' : 'on')}><i></i></button>
    </div>
    <div class="stg-row">
      <span class="stg-n">Calidad máxima (FLAC)</span>
      <button class="switch" role="switch" aria-checked={hq} aria-label="Streaming en alta calidad" onclick={() => save('stream_quality', hq ? 'normal' : 'alta')}><i></i></button>
    </div>
    <div class="stg-row">
      <span class="stg-n">Modo sin datos{#if saver}<small>{size(dinfo.saved)} ahorrados · {dinfo.ready} listas sin internet</small>{/if}</span>
      <button class="switch" role="switch" aria-checked={saver} aria-label="Modo sin datos" onclick={toggleSaver}><i></i></button>
    </div>
    {#if !ui.settings.mobile}
      <div class="stg-row">
        <span class="stg-n">Salida de audio</span>
        <button class="btn ghost sm" onclick={outputMenu}><Icon name="output" size={16} /> Elegir</button>
      </div>
    {/if}
  </section>

  <h2 class="stg-h">Descargas</h2>
  <section class="stg-card">
    <div class="stg-row wrap">
      <span class="stg-n">Formato</span>
      <div class="seg">
        {#each [['ask', 'Preguntar'], ['lossless', 'Sin pérdida'], ['high', 'Alta'], ['normal', 'Ligera']] as [k, l]}
          <button class:on={({ flac: 'lossless', mp3: 'high', ogg: 'high' }[fmt] || fmt) === k} onclick={() => save('download_format', k)}>{l}</button>
        {/each}
      </div>
    </div>
    <div class="stg-row">
      <span class="stg-n">Carpeta<small class="mono">{ui.settings.download_dir_effective}</small></span>
      {#if !ui.settings.mobile}<button class="btn ghost sm" onclick={pickDir}><Icon name="folder" size={16} /> Cambiar</button>{/if}
    </div>
  </section>

  <h2 class="stg-h">Apariencia</h2>
  <section class="stg-card">
    <div class="themes" role="radiogroup" aria-label="Tema">
      {#each THEMES as [id, name, bg, tx, ac]}
        <button class="theme-card" class:on={ui.theme === id} role="radio" aria-checked={ui.theme === id} onclick={() => setTheme(id)}>
          <span class="theme-sw" style={`background:${bg}`}><i style={`background:${tx}`}></i><i style={`background:${ac}`}></i></span>
          <span>{name}</span>
        </button>
      {/each}
    </div>
    <div class="stg-row">
      <span class="stg-n">Acento de la portada</span>
      <button class="switch" role="switch" aria-checked={!!look.dynamic} aria-label="Acento de la portada" onclick={() => setLook('dynamic', look.dynamic ? null : true)}><i></i></button>
    </div>
    <div class="stg-row">
      <span class="stg-n">Video de fondo</span>
      <button class="switch" role="switch" aria-checked={ui.settings.yt_video !== 'off'} aria-label="Video de fondo" onclick={() => save('yt_video', ui.settings.yt_video === 'off' ? 'on' : 'off')}><i></i></button>
    </div>
    <details class="stg-more">
      <summary><span>Colores, letra y tamaño</span><Icon name="down" size={16} /></summary>
      <h3 class="set-sub">Acento</h3>
      <div class="swatches">
        <button class="sw sw-auto" class:on={!look.accent && !look.dynamic} onclick={() => { setLook('dynamic', null); setLook('accent', null) }} aria-label="El del tema" title="El del tema">Tema</button>
        {#each ACCENTS as c}
          <button class="sw" class:on={!look.dynamic && look.accent === c} style={`--c:${c}`} onclick={() => { setLook('dynamic', null); setLook('accent', c) }} aria-label={`Acento ${c}`}></button>
        {/each}
        <label class="sw sw-pick" class:on={!look.dynamic && look.accent && !ACCENTS.includes(look.accent)} title="Otro color" style={`--c:${look.accent || '#888888'}`}>
          <input type="color" value={look.accent || '#7a6cff'} oninput={(e) => { setLook('dynamic', null); setLook('accent', e.currentTarget.value) }} aria-label="Otro acento" />
        </label>
      </div>
      <h3 class="set-sub">Fondo</h3>
      <div class="swatches">
        <button class="sw sw-auto" class:on={!look.bg} onclick={() => setLook('bg', null)} aria-label="El del tema" title="El del tema">Tema</button>
        {#each BACKGROUNDS as c}
          <button class="sw" class:on={look.bg === c} style={`--c:${c}`} onclick={() => setLook('bg', c)} aria-label={`Fondo ${c}`}></button>
        {/each}
        <label class="sw sw-pick" class:on={look.bg && !BACKGROUNDS.includes(look.bg)} title="Otro color" style={`--c:${look.bg || '#222222'}`}>
          <input type="color" value={look.bg || '#101018'} oninput={(e) => setLook('bg', e.currentTarget.value)} aria-label="Otro fondo" />
        </label>
      </div>
      <h3 class="set-sub">Tipografía</h3>
      <div class="pt-hosts">
        {#each Object.entries(FONTS) as [k, [name, css]]}
          <button class="chip" class:on={(look.font || 'geist') === k} style={`font-family:${css}`} onclick={() => setLook('font', k === 'geist' ? null : k)}>{name}</button>
        {/each}
      </div>
      <h3 class="set-sub">Tamaño</h3>
      <div class="pt-hosts">
        {#each [[0.9, 'Chico'], [1, 'Normal'], [1.1, 'Grande'], [1.25, 'Muy grande']] as [v, name]}
          <button class="chip" class:on={(look.scale || 1) === v} onclick={() => setLook('scale', v === 1 ? null : v)}>{name}</button>
        {/each}
      </div>
      <button class="link stg-reset" onclick={resetLook}>Restablecer apariencia</button>
    </details>
  </section>

  {#if !ui.settings.mobile}
    <h2 class="stg-h">Integraciones</h2>
    <section class="stg-card">
      <div class="stg-row">
        <span class="stg-n">Estado en Discord<small class:ok={srv.discord_state === 'showing'}>{srv.discord_state === 'showing' ? 'Visible en el perfil' : srv.discord_state === 'no_discord' ? 'Discord cerrado' : '«Escuchando …» con portada'}</small></span>
        <button class="switch" role="switch" aria-checked={ui.settings.discord !== 'off'} aria-label="Estado en Discord" onclick={() => save('discord', ui.settings.discord === 'off' ? 'on' : 'off')}><i></i></button>
      </div>
      {#if ui.settings.discord !== 'off' && srv.discord === false}
        <div class="stg-row">
          <span class="stg-n">ID de app de Discord</span>
          <input class="field mono sm" value={ui.settings.discord_app_id || ''} placeholder="123456789012345678" onchange={async (e) => { await save('discord_app_id', e.currentTarget.value.trim()); loadSrv() }} aria-label="ID de la app de Discord" />
        </div>
      {/if}
      <div class="stg-row">
        <span class="stg-n">Atajos globales<small>Ctrl+Alt+Espacio · ←/→ · ↑/↓ · teclas multimedia</small></span>
        <button class="switch" role="switch" aria-checked={ui.settings.hotkeys !== 'off'} aria-label="Atajos globales" onclick={() => save('hotkeys', ui.settings.hotkeys === 'off' ? 'on' : 'off')}><i></i></button>
      </div>
    </section>
  {/if}

  <h2 class="stg-h">Fuentes</h2>
  <section class="stg-card">
    <div class="stg-chips">
      {#each ['YouTube Music', 'Audius', 'Internet Archive', 'Radios', ...(ui.settings.jamendo_available ? ['Jamendo'] : [])] as n}
        <span class="pill ok">{n}</span>
      {/each}
    </div>
    <details class="stg-more">
      <summary><span>Avanzado</span><Icon name="down" size={16} /></summary>
      <label class="stg-row wrap">
        <span class="stg-n">Client ID de Jamendo</span>
        <input class="field mono sm" bind:value={jid} oninput={saveJid} placeholder="Vacío = el de Yokisfy" spellcheck="false" autocomplete="off" />
      </label>
    </details>
  </section>

  <section class="stg-about">
    <span>Yokisfy {version} · GPL-3.0</span>
    <button class="link" onclick={() => checkUpdate(true)}>Buscar actualizaciones</button>
    <button class="link" onclick={() => openUrl('https://github.com/yokyznt/yokisfy/releases/latest')}>Descargas</button>
    <button class="link" onclick={report}>Reportar problema</button>
  </section>
</div>
