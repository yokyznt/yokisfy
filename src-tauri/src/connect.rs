use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use yokisfy_core::{Core, Track};

#[derive(Default)]
struct Link {
    active: String,
    peer: Option<Value>,
    peer_at: Option<Instant>,
    peer_name: String,
    peer_id: String,
    peer_queue: Option<Value>,
    peer_qv: u64,
    cmds: Vec<Value>,
    claim_at: Option<Instant>,
}

static LINK: Mutex<Option<Link>> = Mutex::new(None);
pub static QVER: AtomicU64 = AtomicU64::new(1);
static WAS_ON: AtomicBool = AtomicBool::new(false);
pub static FOREGROUND: AtomicBool = AtomicBool::new(true);
static KICK: tokio::sync::Notify = tokio::sync::Notify::const_new();

fn with<T>(f: impl FnOnce(&mut Link) -> T) -> T {
    let mut g = LINK.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Default::default))
}

fn stale() -> Duration {
    if cfg!(mobile) { Duration::from_secs(8) } else { Duration::from_secs(12) }
}

pub fn remote_on() -> bool {
    with(|l| !l.active.is_empty() && l.peer_at.map(|t| t.elapsed() < stale()).unwrap_or(false))
}

fn playing(s: &Option<Value>) -> bool {
    s.as_ref().map(|s| s.get("playing").and_then(|v| v.as_bool()).unwrap_or(false) && s.get("track").map(|t| !t.is_null()).unwrap_or(false)).unwrap_or(false)
}

fn local_status() -> Option<Value> {
    crate::LAST_STATUS.lock().ok().and_then(|g| g.clone())
}

fn local_queue() -> Option<Value> {
    crate::LAST_QUEUE.lock().ok().and_then(|g| g.clone())
}

pub fn local_view(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("device".into(), Value::Null);
    }
    v
}

fn peer_view() -> Option<Value> {
    with(|l| {
        let mut s = l.peer.clone()?;
        let el = l.peer_at.map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0);
        let on = s.get("playing").and_then(|v| v.as_bool()).unwrap_or(false) && !s.get("loading").and_then(|v| v.as_bool()).unwrap_or(false);
        let d = s.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let p = s.get("position").and_then(|v| v.as_f64()).unwrap_or(0.0) + if on { el } else { 0.0 };
        let o = s.as_object_mut()?;
        o.insert("position".into(), json!(if d > 0.0 { p.min(d) } else { p }));
        o.insert("device".into(), json!(if l.peer_name.is_empty() { "otro dispositivo".to_string() } else { l.peer_name.clone() }));
        Some(s)
    })
}

fn show(app: &AppHandle) {
    if remote_on() {
        if let Some(v) = peer_view() {
            let _ = app.emit("player", v);
        }
        if let Some(q) = with(|l| l.peer_queue.clone()) {
            let _ = app.emit("queue", q);
        }
        WAS_ON.store(true, Ordering::SeqCst);
    } else if WAS_ON.swap(false, Ordering::SeqCst) {
        if let Some(s) = local_status() {
            let _ = app.emit("player", local_view(s));
        }
        if let Some(q) = local_queue() {
            let _ = app.emit("queue", q);
        }
    }
}

fn snap_from_peer() -> Option<Value> {
    let s = peer_view()?;
    let track = s.get("track").cloned().filter(|t| !t.is_null())?;
    let mut tracks = vec![track];
    if let Some(q) = with(|l| l.peer_queue.clone()) {
        let i = q.get("index").and_then(|v| v.as_u64()).map(|v| v as usize);
        if let Some(i) = i {
            tracks.extend(q.get("tracks").and_then(|v| v.as_array()).cloned().unwrap_or_default().into_iter().skip(i + 1).take(200));
        }
    }
    Some(json!({ "tracks": tracks, "position": s.get("position").cloned().unwrap_or(json!(0.0)), "playing": s.get("playing").cloned().unwrap_or(json!(true)), "ts": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }))
}

fn core(app: &AppHandle) -> Arc<Core> {
    app.state::<Arc<Core>>().inner().clone()
}

pub fn exec(app: &AppHandle, c: &str, arg: &Value) -> bool {
    let core = core(app);
    let v = arg.get("v").and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0.0);
    let tracks = || -> Vec<Track> { serde_json::from_value(arg.get("tracks").cloned().unwrap_or_default()).unwrap_or_default() };
    match c {
        "toggle" => core.player.toggle(),
        "play" => core.player.set_playing(true),
        "pause" => core.player.set_playing(false),
        "next" => {
            crate::taste::user_next(app);
            core.player.next()
        }
        "prev" => core.player.prev(),
        "seek" => core.player.seek(v),
        "volume" => {
            core.player.volume(v as f32);
            let _ = core.lib.set_setting("volume", &v.to_string());
        }
        "jump" => core.player.jump(v as usize),
        "remove" => core.player.remove(v as usize),
        "shuffle" => core.player.shuffle(arg.get("on").and_then(|v| v.as_bool()).unwrap_or(false)),
        "repeat" => core.player.repeat(arg.get("mode").and_then(|v| v.as_str()).unwrap_or("off").to_string()),
        "tracks" => {
            crate::taste::set_radio(false);
            core.play(tracks(), arg.get("start").and_then(|v| v.as_u64()).unwrap_or(0) as usize)
        }
        "enqueue" => {
            let t = if arg.get("radio").and_then(|v| v.as_bool()) == Some(true) {
                crate::taste::set_radio(true);
                crate::taste::filter(&core, tracks())
            } else {
                tracks()
            };
            core.player.enqueue(core.lib.resolve(t))
        }
        "play_next" => {
            if let Some(t) = core.lib.resolve(tracks()).pop() {
                core.player.play_next(t)
            }
        }
        "output" => {
            let (id, name) = (arg.get("id").and_then(|v| v.as_str()).map(String::from), arg.get("name").and_then(|v| v.as_str()).map(String::from));
            let c2 = core.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::set_output(&c2, id, name).await;
            });
        }
        "take" => {
            let snap = arg.get("snap").cloned().unwrap_or_default();
            tauri::async_runtime::spawn(async move {
                crate::take_over(core, snap).await;
            });
        }
        _ => return false,
    }
    true
}

fn starts(c: &str) -> bool {
    matches!(c, "toggle" | "play" | "tracks")
}

pub fn route(app: &AppHandle, c: &str, arg: Value) -> bool {
    if !remote_on() {
        if cfg!(desktop) && starts(c) {
            with(|l| l.active.clear());
        }
        return false;
    }
    let peer_playing = with(|l| playing(&l.peer));
    let take_here = starts(c) && !peer_playing;
    if take_here {
        if c == "toggle" || c == "play" {
            claim_here(app, true, true);
            return true;
        }
        claim_here(app, false, false);
        return false;
    }
    let arg = {
        let mut a = arg;
        if let Some(o) = a.as_object_mut() {
            o.insert("c".into(), json!(c));
        }
        a
    };
    if cfg!(mobile) {
        let core = core(app);
        tauri::async_runtime::spawn(async move {
            let _ = core.pc_call("cmd", arg).await;
            KICK.notify_one();
        });
    } else {
        with(|l| l.cmds.push(arg));
    }
    true
}

fn claim_here(app: &AppHandle, resume: bool, play_now: bool) {
    let core = core(app);
    if cfg!(mobile) {
        with(|l| l.active.clear());
        WAS_ON.store(true, Ordering::SeqCst);
        let app = app.clone();
        let dev = device_id(&core);
        tauri::async_runtime::spawn(async move {
            if resume {
                if let Ok(mut r) = core.pc_call("give", json!({ "dev": dev })).await {
                    if play_now && r.get("tracks").is_some() {
                        r["playing"] = json!(true);
                    }
                    if r.get("tracks").is_some() {
                        crate::take_over(core.clone(), r).await;
                    }
                }
            } else {
                let _ = core.pc_call("claim", json!({ "dev": dev })).await;
            }
            show(&app);
            KICK.notify_one();
        });
    } else {
        let snap = if resume {
            snap_from_peer().map(|mut s| {
                if play_now {
                    s["playing"] = json!(true);
                }
                s
            })
        } else {
            None
        };
        with(|l| {
            l.active.clear();
            l.claim_at = Some(Instant::now());
            l.cmds.clear();
            l.cmds.push(json!({ "c": "pause" }));
        });
        show(app);
        if let Some(s) = snap {
            tauri::async_runtime::spawn(async move {
                crate::take_over(core, s).await;
            });
        }
    }
}

pub fn device_id(core: &Core) -> String {
    if let Some(id) = core.lib.setting("device_id").filter(|s| s.len() >= 8) {
        return id;
    }
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("{:x}", n ^ (std::process::id() as u128) << 40);
    let _ = core.lib.set_setting("device_id", &id);
    id
}

#[cfg(mobile)]
fn device_name(core: &Core) -> String {
    core.lib.setting("device_name").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "Tu celular".into())
}

pub fn on_connect(app: &AppHandle, arg: &Value) -> Value {
    let core = core(app);
    let dev = arg.get("dev").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    if dev.is_empty() {
        return json!({ "error": "sin dispositivo" });
    }
    let status = arg.get("status").cloned().filter(|v| !v.is_null());
    let phone_playing = playing(&status);
    let pc_status = local_status();
    let pc_playing = playing(&pc_status);
    let (active_phone, cmds) = with(|l| {
        l.peer_id = dev.clone();
        l.peer_name = arg.get("name").and_then(|v| v.as_str()).unwrap_or("Tu celular").to_string();
        l.peer_at = Some(Instant::now());
        l.peer = status.clone();
        if let Some(q) = arg.get("queue").filter(|q| !q.is_null()) {
            l.peer_queue = Some(q.clone());
            l.peer_qv = arg.get("qv").and_then(|v| v.as_u64()).unwrap_or(0);
        }
        let grace = l.claim_at.map(|t| t.elapsed() < Duration::from_secs(5)).unwrap_or(false);
        if l.active != dev && phone_playing && !grace {
            l.active = dev.clone();
            l.cmds.clear();
        }
        let a = l.active == dev;
        let cmds: Vec<Value> = if a || !l.cmds.is_empty() && l.cmds.iter().any(|c| c.get("c").and_then(|v| v.as_str()) == Some("pause")) { std::mem::take(&mut l.cmds) } else { vec![] };
        (a, cmds)
    });
    if active_phone && pc_playing {
        core.player.set_playing(false);
    }
    show(app);
    let qv = QVER.load(Ordering::SeqCst);
    let known = arg.get("kq").and_then(|v| v.as_u64()).unwrap_or(0);
    let mut r = json!({ "active": if active_phone { "you" } else { "pc" }, "name": yokisfy_core::server::host_name(), "cmds": cmds, "qv": qv });
    if !active_phone {
        r["status"] = pc_status.map(|s| json!(s)).unwrap_or(Value::Null);
        if let Some(o) = r["status"].as_object_mut() {
            o.insert("position".into(), json!(crate::now_position(&local_status())));
        }
        if known != qv {
            r["queue"] = local_queue().unwrap_or(Value::Null);
        }
    }
    r
}

pub fn on_claim(app: &AppHandle, dev: &str) {
    let core = core(app);
    with(|l| {
        l.active = dev.to_string();
        l.peer_at = Some(Instant::now());
        l.cmds.clear();
    });
    core.player.set_playing(false);
}

pub fn on_take(app: &AppHandle) {
    with(|l| {
        l.active.clear();
        l.claim_at = Some(Instant::now());
        l.cmds.clear();
        l.cmds.push(json!({ "c": "pause" }));
    });
    show(app);
}

#[cfg(mobile)]
fn apply_phone(app: &AppHandle, r: &Value) {
    let core = core(app);
    let pc_active = r.get("active").and_then(|v| v.as_str()) == Some("pc");
    let cmds = r.get("cmds").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    with(|l| {
        l.peer_at = Some(Instant::now());
        l.peer_name = r.get("name").and_then(|v| v.as_str()).unwrap_or("Tu PC").to_string();
        if pc_active {
            l.active = "pc".into();
            l.peer = r.get("status").cloned().filter(|v| !v.is_null());
            if let Some(q) = r.get("queue").filter(|q| !q.is_null()) {
                l.peer_queue = Some(q.clone());
            }
            l.peer_qv = r.get("qv").and_then(|v| v.as_u64()).unwrap_or(l.peer_qv);
        } else {
            l.active.clear();
        }
    });
    if pc_active && playing(&local_status()) {
        core.player.set_playing(false);
    }
    for c in cmds {
        let name = c.get("c").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        exec(app, &name, &c);
    }
    show(app);
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(1000)).await;
            show(&app);
        }
    });
}

#[cfg(mobile)]
pub fn start_phone(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut fails = 0u64;
        let mut sent_q = 0u64;
        tokio::time::sleep(Duration::from_secs(4)).await;
        loop {
            let core = core(&app);
            let linked = core.lib.setting("pc_server").filter(|s| !s.is_empty()).is_some() || core.lib.setting("pc_code").filter(|s| !s.is_empty()).is_some();
            if !linked {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
            let qv = QVER.load(Ordering::SeqCst);
            let known = with(|l| l.peer_qv);
            let mut body = json!({ "dev": device_id(&core), "name": device_name(&core), "status": local_status(), "kq": known });
            if qv != sent_q {
                body["queue"] = local_queue().unwrap_or(Value::Null);
                body["qv"] = json!(qv);
            }
            match tokio::time::timeout(Duration::from_secs(8), core.pc_call("connect", body)).await {
                Ok(Ok(r)) if r.get("active").is_some() => {
                    fails = 0;
                    sent_q = qv;
                    apply_phone(&app, &r);
                }
                _ => {
                    fails += 1;
                    show(&app);
                }
            }
            let busy = remote_on() || playing(&local_status()) || FOREGROUND.load(Ordering::SeqCst);
            let wait = if fails > 0 { Duration::from_secs((fails * 3).min(20)) } else if busy { Duration::from_millis(900) } else { Duration::from_secs(6) };
            let _ = tokio::time::timeout(wait, KICK.notified()).await;
        }
    });
}

pub async fn devices(app: &AppHandle) -> Value {
    let core = core(app);
    let on = remote_on();
    let (peer_name, peer_seen) = with(|l| (l.peer_name.clone(), l.peer_at.map(|t| t.elapsed() < Duration::from_secs(60)).unwrap_or(false)));
    if cfg!(mobile) {
        let pc = match tokio::time::timeout(Duration::from_secs(6), core.pc_call("outputs", Value::Null)).await {
            Ok(Ok(v)) if v.get("list").is_some() => Some(v),
            _ => None,
        };
        json!({ "here": !on, "peer": if pc.is_some() || peer_seen { json!({ "name": if peer_name.is_empty() { "Tu PC".to_string() } else { peer_name }, "active": on }) } else { Value::Null }, "outputs": pc })
    } else {
        json!({ "here": !on, "peer": if peer_seen { json!({ "name": peer_name, "active": on }) } else { Value::Null } })
    }
}

pub async fn switch(app: &AppHandle, to: &str) -> Result<bool, String> {
    let core = core(app);
    let here = to == "here";
    if cfg!(mobile) {
        if here {
            if !remote_on() {
                return Ok(true);
            }
            claim_here(app, true, false);
        } else {
            let snap = crate::play_snap();
            let r = core.pc_call("take", snap.unwrap_or(json!({ "tracks": [] }))).await.map_err(|e| e.to_string())?;
            core.player.set_playing(false);
            with(|l| {
                l.active = "pc".into();
                l.peer_at = Some(Instant::now());
            });
            let _ = r;
            KICK.notify_one();
        }
        return Ok(true);
    }
    if here {
        if remote_on() {
            claim_here(app, true, false);
        }
        return Ok(true);
    }
    let (dev, seen) = with(|l| (l.peer_id.clone(), l.peer_at.map(|t| t.elapsed() < Duration::from_secs(60)).unwrap_or(false)));
    if dev.is_empty() || !seen {
        return Err("Abre Yokisfy en tu celular para poder pasarle la música".into());
    }
    let snap = crate::play_snap();
    with(|l| {
        l.active = dev;
        l.peer_at = Some(Instant::now());
        l.cmds.clear();
        if let Some(s) = snap {
            l.cmds.push(json!({ "c": "take", "snap": s }));
        }
    });
    core.player.set_playing(false);
    Ok(true)
}
