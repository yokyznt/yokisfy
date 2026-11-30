use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};
use yokisfy_core::{Core, Track};

static RADIO: AtomicBool = AtomicBool::new(false);
static NEAR_END: Mutex<String> = Mutex::new(String::new());
static PLAYED: Mutex<Vec<String>> = Mutex::new(Vec::new());
static DISLIKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn set_radio(on: bool) {
    RADIO.store(on, Ordering::SeqCst);
    if !on {
        if let Ok(mut g) = DISLIKED.lock() {
            g.clear();
        }
    }
}

pub fn main_artist(a: &str) -> String {
    let l = a.to_lowercase();
    let mut cut = l.len();
    for sep in [",", " & ", " feat", " ft.", " ft ", " x ", " con ", " with ", "(", " - topic"] {
        if let Some(i) = l.find(sep) {
            cut = cut.min(i);
        }
    }
    l[..cut].trim().to_string()
}

fn artists_of(a: &str) -> Vec<String> {
    let l = a.to_lowercase().replace(" & ", ",").replace(" feat. ", ",").replace(" feat ", ",").replace(" ft. ", ",").replace(" x ", ",").replace(" con ", ",");
    l.split(',').map(|s| s.trim().trim_end_matches(" - topic").to_string()).filter(|s| !s.is_empty()).collect()
}

fn same_artist(a: &str, b: &str) -> bool {
    let x = artists_of(a);
    artists_of(b).iter().any(|y| x.contains(y))
}

fn scores(core: &Core) -> HashMap<String, f64> {
    core.lib.setting("taste").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn bump(core: &Core, artist: &str, d: f64) {
    let mut m = scores(core);
    for a in artists_of(artist) {
        let v = m.entry(a).or_insert(0.0);
        *v = (*v + d).clamp(-6.0, 12.0);
    }
    if m.len() > 600 {
        let mut v: Vec<(String, f64)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap_or(std::cmp::Ordering::Equal));
        v.truncate(500);
        m = v.into_iter().collect();
    }
    let _ = core.lib.set_setting("taste", &json!(m).to_string());
}

fn score_of(m: &HashMap<String, f64>, artist: &str) -> f64 {
    let v: Vec<f64> = artists_of(artist).iter().filter_map(|a| m.get(a)).copied().collect();
    if v.is_empty() {
        0.0
    } else if v.iter().any(|x| *x > 0.0) {
        v.iter().copied().fold(f64::MIN, f64::max)
    } else {
        v.iter().copied().fold(f64::MAX, f64::min)
    }
}

pub fn filter(core: &Core, tracks: Vec<Track>) -> Vec<Track> {
    let m = scores(core);
    let bad: Vec<String> = DISLIKED.lock().map(|g| g.clone()).unwrap_or_default();
    let played: HashSet<String> = PLAYED.lock().map(|g| g.iter().cloned().collect()).unwrap_or_default();
    let mut v: Vec<(f64, usize, Track)> = tracks
        .into_iter()
        .filter(|t| score_of(&m, &t.artist) > -3.0 && bad.iter().filter(|b| same_artist(b, &t.artist)).count() < 2 && !played.contains(&t.id))
        .enumerate()
        .map(|(i, t)| (score_of(&m, &t.artist), i, t))
        .collect();
    v.sort_by(|a, b| {
        let ka = a.1 as f64 - a.0.max(0.0) * 1.5;
        let kb = b.1 as f64 - b.0.max(0.0) * 1.5;
        ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
    });
    v.into_iter().map(|x| x.2).collect()
}

fn status() -> Option<Value> {
    crate::LAST_STATUS.lock().ok().and_then(|g| g.clone())
}

fn upcoming_tracks() -> Vec<Track> {
    crate::upcoming().into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect()
}

fn current() -> Option<(Track, f64, f64)> {
    let s = status()?;
    let t: Track = serde_json::from_value(s.get("track")?.clone()).ok()?;
    let pos = crate::now_position(&Some(s.clone()));
    let dur = s.get("duration").and_then(|v| v.as_f64()).filter(|d| *d > 0.0).unwrap_or(t.duration);
    Some((t, pos, dur))
}

pub fn user_next(app: &AppHandle) {
    let Some((t, pos, dur)) = current() else { return };
    if t.live || dur <= 0.0 {
        return;
    }
    let core = app.state::<Arc<Core>>().inner().clone();
    if pos < 30.0 || pos / dur < 0.33 {
        bump(&core, &t.artist, -1.0);
        if !RADIO.load(Ordering::SeqCst) {
            return;
        }
        let strikes = {
            let Ok(mut g) = DISLIKED.lock() else { return };
            g.push(t.artist.clone());
            if g.len() > 30 {
                g.remove(0);
            }
            g.iter().filter(|a| same_artist(a, &t.artist)).count()
        };
        let up = upcoming_tracks();
        let same: Vec<String> = up.iter().filter(|u| u.id != t.id && same_artist(&u.artist, &t.artist)).map(|u| u.id.clone()).collect();
        let g = t.genre.clone().filter(|g| !g.trim().is_empty()).map(|g| g.to_lowercase());
        let same_g: Vec<String> = up.iter().filter(|u| !same.contains(&u.id) && g.is_some() && u.genre.as_deref().map(|x| x.to_lowercase()) == g).map(|u| u.id.clone()).collect();
        let kill: Vec<String> = if strikes >= 2 { same.clone() } else { vec![] };
        let demote: Vec<String> = if strikes >= 2 { same_g } else { same.into_iter().chain(same_g).collect() };
        if !kill.is_empty() {
            core.player.drop_ids(kill.clone());
        }
        if !demote.is_empty() {
            let order: Vec<String> = up.iter().filter(|u| u.id != t.id && !kill.contains(&u.id) && !demote.contains(&u.id)).chain(up.iter().filter(|u| demote.contains(&u.id))).map(|u| u.id.clone()).collect();
            core.player.reorder(order);
        }
        if up.len().saturating_sub(kill.len()) < 6 {
            let seed = up.iter().find(|u| !kill.contains(&u.id) && !demote.contains(&u.id)).cloned();
            refill(core, seed);
        }
    } else if pos / dur > 0.85 || dur - pos < 10.0 {
        bump(&core, &t.artist, 0.5);
    }
}

fn refill(core: Arc<Core>, seed: Option<Track>) {
    let Some(seed) = seed.or_else(|| current().map(|c| c.0)) else { return };
    tauri::async_runtime::spawn(async move {
        let mut ex: Vec<String> = upcoming_tracks().into_iter().map(|t| t.id).collect();
        ex.extend(PLAYED.lock().map(|g| g.clone()).unwrap_or_default());
        let more = filter(&core, core.radio_for(&seed, &ex).await);
        if !more.is_empty() {
            core.player.enqueue(core.lib.resolve(more.into_iter().take(20).collect()));
        }
    });
}

pub fn on_status(app: &AppHandle, s: &Value) {
    let Some(t) = s.get("track").filter(|t| !t.is_null()) else { return };
    let id = t.get("id").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    if let Ok(mut g) = PLAYED.lock() {
        if g.last() != Some(&id) {
            g.retain(|x| x != &id);
            g.push(id.clone());
            if g.len() > 300 {
                g.remove(0);
            }
        }
    }
    if !RADIO.load(Ordering::SeqCst) || t.get("live").and_then(|v| v.as_bool()).unwrap_or(false) {
        return;
    }
    let dur = s.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let pos = s.get("position").and_then(|v| v.as_f64()).unwrap_or(0.0);
    if dur < 40.0 || !(pos / dur > 0.8 || dur - pos < 25.0) {
        return;
    }
    {
        let Ok(mut g) = NEAR_END.lock() else { return };
        if *g == id {
            return;
        }
        *g = id.clone();
    }
    let Ok(track) = serde_json::from_value::<Track>(t.clone()) else { return };
    let core = app.state::<Arc<Core>>().inner().clone();
    bump(&core, &track.artist, 1.0);
    let up = upcoming_tracks();
    if up.first().map(|u| same_artist(&u.artist, &track.artist)).unwrap_or(false) {
        return;
    }
    let order: Vec<String> = {
        let g = track.genre.as_deref().map(|g| g.to_lowercase());
        let mut v: Vec<(u8, usize, String)> = up
            .iter()
            .enumerate()
            .map(|(i, u)| {
                let r = if same_artist(&u.artist, &track.artist) { 0 } else if g.is_some() && u.genre.as_deref().map(|x| x.to_lowercase()) == g { 1 } else { 2 };
                (r, i, u.id.clone())
            })
            .collect();
        v.sort();
        v.into_iter().map(|x| x.2).collect()
    };
    let has_same = up.iter().any(|u| same_artist(&u.artist, &track.artist));
    core.player.reorder(order);
    if has_same {
        return;
    }
    let name = main_artist(&track.artist);
    tauri::async_runtime::spawn(async move {
        let Ok(d) = core.artist(&name).await else { return };
        let queued: HashSet<String> = upcoming_tracks().into_iter().map(|t| t.id).collect();
        let played: HashSet<String> = PLAYED.lock().map(|g| g.iter().cloned().collect()).unwrap_or_default();
        let pick = d.top.into_iter().find(|t| !t.live && !queued.contains(&t.id) && !played.contains(&t.id) && t.id != track.id && t.title.to_lowercase() != track.title.to_lowercase());
        if let Some(p) = pick {
            if current().map(|c| c.0.id == track.id).unwrap_or(false) {
                core.player.play_next(p);
            }
        }
    });
}
