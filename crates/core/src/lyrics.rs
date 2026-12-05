use crate::{Result, Track};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<(f64, String)>,
    pub exact: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub synced: Vec<(f64, String)>,
    pub lines: Vec<Line>,
    pub plain: Option<String>,
    pub instrumental: bool,
    #[serde(default)]
    pub auto: bool,
    #[serde(default)]
    pub dur: f64,
    #[serde(default)]
    pub ldur: f64,
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.len() >= 2 && v.starts_with('\'') && v.ends_with('\'') {
        v[1..v.len() - 1].replace("''", "'")
    } else if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        serde_json::from_str::<String>(v).unwrap_or_else(|_| v[1..v.len() - 1].to_string())
    } else {
        v.to_string()
    }
}

fn parse_file(f: &str) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut in_lines = false;
    for raw in f.lines() {
        if raw.starts_with("lines:") {
            in_lines = true;
            continue;
        }
        if !in_lines {
            continue;
        }
        if !raw.starts_with(' ') && !raw.starts_with('-') {
            break;
        }
        let t = raw.trim_start();
        let indent = raw.len() - t.len();
        if indent == 0 {
            if let Some(v) = t.strip_prefix("- text:") {
                lines.push(Line { text: unquote(v), exact: true, ..Default::default() });
            }
            continue;
        }
        let Some(l) = lines.last_mut() else { continue };
        if indent == 2 {
            if let Some(v) = t.strip_prefix("start_ms:") {
                l.start = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            } else if let Some(v) = t.strip_prefix("end_ms:") {
                l.end = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            } else if let Some(v) = t.strip_prefix("- text:") {
                l.words.push((0.0, unquote(v)));
            }
        } else if let Some(v) = t.strip_prefix("start_ms:") {
            if let Some(w) = l.words.last_mut() {
                w.0 = v.trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
            }
        }
    }
    lines.retain(|l| !l.text.trim().is_empty() || !l.words.is_empty());
    lines
}

fn estimate(synced: &[(f64, String)], total: f64) -> Vec<Line> {
    let mut out = Vec::new();
    for (i, (start, text)) in synced.iter().enumerate() {
        let next = synced.get(i + 1).map(|n| n.0).unwrap_or(if total > *start { total } else { start + 5.0 });
        let span = (next - start).min(1.0 + text.chars().count() as f64 * 0.09).max(0.4);
        let parts: Vec<String> = text.split_inclusive(' ').map(String::from).collect();
        let chars: f64 = parts.iter().map(|p| p.trim().chars().count().max(1) as f64).sum::<f64>().max(1.0);
        let mut acc = 0.0;
        let words = parts
            .iter()
            .map(|p| {
                let w = (start + span * acc / chars, p.clone());
                acc += p.trim().chars().count().max(1) as f64;
                w
            })
            .collect();
        out.push(Line { start: *start, end: start + span, text: text.clone(), words, exact: false });
    }
    out
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn artists(a: &str) -> Vec<String> {
    let mut l = a.to_string();
    for sep in [" & ", " feat. ", " feat ", " ft. ", " ft ", " x ", " con ", " y ", ";", "/"] {
        l = l.replace(sep, ",");
    }
    let mut out: Vec<String> = l
        .split(',')
        .map(|s| s.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO").trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    out.dedup();
    out
}

fn clean_title(t: &str, artist: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    let mut buf = String::new();
    let junk = ["video", "oficial", "official", "audio", "lyric", "letra", "en vivo", "live", "visualizer", "remaster", "feat", "ft.", "con ", "from", "prod", "explicit", "clip", "4k", "hd"];
    for c in t.chars() {
        match c {
            '(' | '[' => {
                depth += 1;
                buf.clear();
            }
            ')' | ']' if depth > 0 => {
                depth -= 1;
                let b = buf.to_lowercase();
                if !junk.iter().any(|j| b.contains(j)) {
                    out.push_str(&format!("({buf})"));
                }
                buf.clear();
            }
            _ if depth > 0 => buf.push(c),
            _ => out.push(c),
        }
    }
    let mut title = out.replace('"', "").replace('“', "").replace('”', "");
    if let Some((a, b)) = title.split_once(" - ") {
        let na = norm(a);
        if artists(artist).iter().any(|x| na.contains(&norm(x))) || na.split(' ').count() <= 6 && !b.trim().is_empty() && norm(b).len() > 1 {
            title = b.to_string();
        }
    }
    for cut in [" feat", " ft.", " ft ", " Feat", " Ft.", " | "] {
        if let Some(i) = title.find(cut) {
            title.truncate(i);
        }
    }
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn spread(plain: &str, total: f64) -> Vec<(f64, String)> {
    let lines: Vec<&str> = plain.lines().map(str::trim).filter(|l| !l.is_empty() && !(l.starts_with('[') && l.ends_with(']'))).collect();
    if lines.is_empty() || total <= 20.0 {
        return vec![];
    }
    let start = (total * 0.07).clamp(6.0, 22.0);
    let end = total - (total * 0.06).clamp(4.0, 15.0);
    let w: Vec<f64> = lines.iter().map(|l| l.chars().count() as f64 + 10.0).collect();
    let sum: f64 = w.iter().sum();
    let mut acc = 0.0;
    lines
        .iter()
        .zip(w)
        .map(|(l, wi)| {
            let t = start + (end - start) * acc / sum;
            acc += wi;
            (t, l.to_string())
        })
        .collect()
}

fn parse(v: &Value) -> Lyrics {
    let mut synced = Vec::new();
    for line in v["syncedLyrics"].as_str().unwrap_or("").lines() {
        let mut rest = line;
        let mut stamps = Vec::new();
        while let Some(s) = rest.strip_prefix('[') {
            let Some(end) = s.find(']') else { break };
            let tag = &s[..end];
            let mut p = tag.split(':');
            if let (Some(m), Some(sec)) = (p.next().and_then(|m| m.parse::<f64>().ok()), p.next().and_then(|s| s.parse::<f64>().ok())) {
                stamps.push(m * 60.0 + sec);
            }
            rest = &s[end + 1..];
        }
        for t in stamps {
            synced.push((t, rest.trim().to_string()));
        }
    }
    synced.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let total = v["duration"].as_f64().unwrap_or(0.0);
    let mut auto = false;
    if synced.is_empty() && !v["instrumental"].as_bool().unwrap_or(false) {
        if let Some(p) = v["plainLyrics"].as_str() {
            synced = spread(p, total);
            auto = !synced.is_empty();
        }
    }
    let mut lines = v["lyricsfile"].as_str().map(parse_file).unwrap_or_default();
    if lines.is_empty() || lines.iter().all(|l| l.words.is_empty()) {
        lines = estimate(&synced, total);
    } else {
        for l in lines.iter_mut() {
            if l.words.is_empty() {
                l.words = vec![(l.start, l.text.clone())];
            }
            if l.end <= l.start {
                l.end = l.start + 3.0;
            }
        }
    }
    Lyrics {
        synced,
        lines,
        plain: v["plainLyrics"].as_str().filter(|s| !s.trim().is_empty()).map(String::from),
        instrumental: v["instrumental"].as_bool().unwrap_or(false),
        auto,
        dur: total,
        ldur: total,
    }
}

fn cache_path(dir: &std::path::Path, t: &Track) -> std::path::PathBuf {
    use md5::Digest;
    let h = md5::Md5::digest(t.id.as_bytes());
    dir.join(format!("{}.json", h.iter().map(|b| format!("{b:02x}")).collect::<String>()))
}

pub fn cached(dir: &std::path::Path, t: &Track) -> Option<Lyrics> {
    let mut l: Lyrics = serde_json::from_slice(&std::fs::read(cache_path(dir, t)).ok()?).ok()?;
    if l.lines.is_empty() && !l.instrumental {
        if let Some(p) = &l.plain {
            l.synced = spread(p, t.duration);
            l.lines = estimate(&l.synced, t.duration);
            l.auto = !l.lines.is_empty();
        }
    }
    Some(l)
}

pub fn store(dir: &std::path::Path, t: &Track, l: &Lyrics) {
    if l.lines.is_empty() && l.plain.is_none() && !l.instrumental {
        return;
    }
    let _ = std::fs::create_dir_all(dir);
    if let Ok(b) = serde_json::to_vec(l) {
        let _ = std::fs::write(cache_path(dir, t), b);
    }
}

pub async fn find_cached(client: &Client, dir: &std::path::Path, t: &Track) -> Result<Option<Lyrics>> {
    let old = cached(dir, t);
    if let Some(l) = &old {
        let off = t.duration > 0.0 && !l.synced.is_empty() && !l.auto && (l.dur <= 0.0 || l.ldur <= 0.0 || (l.dur - t.duration).abs() > 4.0);
        if !off {
            return Ok(old);
        }
    }
    let r = match find(client, t).await {
        Ok(Some(mut l)) => {
            if t.duration > 0.0 {
                l.dur = t.duration;
            }
            Some(l)
        }
        _ if old.is_some() => {
            let mut l = old.unwrap();
            l.dur = t.duration;
            store(dir, t, &l);
            return Ok(Some(l));
        }
        Ok(None) => None,
        Err(e) => return Err(e),
    };
    if let Some(l) = &r {
        store(dir, t, l);
    }
    Ok(r)
}

const UA: &str = "Yokisfy/0.9 (https://github.com/yokyznt/yokisfy)";

fn good(l: &Lyrics) -> bool {
    !l.synced.is_empty() || l.plain.is_some() || l.instrumental
}

fn pick(list: &[Value], title: &str, names: &[String], dur: f64, need_artist: bool) -> Option<Lyrics> {
    let nt = norm(title);
    let na: Vec<String> = names.iter().map(|n| norm(n)).filter(|n| !n.is_empty()).collect();
    list.iter()
        .filter_map(|v| {
            let vt = norm(v["trackName"].as_str().unwrap_or(""));
            let va = norm(v["artistName"].as_str().unwrap_or(""));
            let t_ok = !nt.is_empty() && (vt == nt || vt.starts_with(&nt) || nt.starts_with(&vt) && vt.len() > 2);
            if !t_ok {
                return None;
            }
            let a_ok = na.iter().any(|a| va.contains(a) || a.contains(&va) && va.len() > 2);
            if need_artist && !a_ok {
                return None;
            }
            let d = v["duration"].as_f64().unwrap_or(0.0);
            let dd = if dur > 0.0 && d > 0.0 { (d - dur).abs() } else { 5.0 };
            let longer = dur > 0.0 && d > 0.0 && dur > d;
            if dur > 0.0 && dd > if longer { 90.0 } else { 15.0 } {
                return None;
            }
            let dd = if longer { dd.min(15.0) * 0.5 + (dd - 15.0).max(0.0) * 0.2 } else { dd };
            let score = (if v["syncedLyrics"].as_str().map(|s| !s.is_empty()).unwrap_or(false) { 40.0 } else { 0.0 }) + (if a_ok { 30.0 } else { 0.0 }) + (if vt == nt { 10.0 } else { 0.0 }) - dd;
            Some((score, v))
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, v)| parse(v))
        .filter(good)
}

async fn search(client: &Client, q: &[(&str, &str)]) -> Vec<Value> {
    match client.get("https://lrclib.net/api/search").query(q).header("User-Agent", UA).timeout(std::time::Duration::from_secs(8)).send().await {
        Ok(r) if r.status().is_success() => r.json().await.unwrap_or_default(),
        _ => vec![],
    }
}

pub async fn find(client: &Client, t: &Track) -> Result<Option<Lyrics>> {
    let names = artists(&t.artist);
    let title = clean_title(&t.title, &t.artist);
    if title.is_empty() {
        return Ok(None);
    }
    for artist in names.iter().take(2) {
        let mut q: Vec<(&str, String)> = vec![("artist_name", artist.clone()), ("track_name", title.clone())];
        if t.duration > 0.0 {
            q.push(("duration", format!("{}", t.duration.round() as i64)));
        }
        if let Ok(r) = client.get("https://lrclib.net/api/get").query(&q).header("User-Agent", UA).timeout(std::time::Duration::from_secs(8)).send().await {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    let l = parse(&v);
                    if good(&l) {
                        return Ok(Some(l));
                    }
                }
            }
        }
    }
    if let Some(a) = names.first() {
        let list = search(client, &[("track_name", title.as_str()), ("artist_name", a.as_str())]).await;
        if let Some(l) = pick(&list, &title, &names, t.duration, false) {
            return Ok(Some(l));
        }
        let q = format!("{a} {title}");
        let list = search(client, &[("q", q.as_str())]).await;
        if let Some(l) = pick(&list, &title, &names, t.duration, true) {
            return Ok(Some(l));
        }
    }
    let list = search(client, &[("track_name", title.as_str())]).await;
    Ok(pick(&list, &title, &names, t.duration, true))
}
