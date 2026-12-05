use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::RwLock;

pub const FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Config {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub gains: [f32; 10],
    #[serde(default)]
    pub preamp: f32,
    #[serde(default)]
    pub karaoke: bool,
    #[serde(default = "def_kamt")]
    pub kamt: f32,
}

fn def_kamt() -> f32 {
    0.9
}

impl Default for Config {
    fn default() -> Self {
        Config { enabled: false, gains: [0.0; 10], preamp: 0.0, karaoke: false, kamt: 0.9 }
    }
}

static CFG: RwLock<Config> = RwLock::new(Config { enabled: false, gains: [0.0; 10], preamp: 0.0, karaoke: false, kamt: 0.9 });
static VER: AtomicU64 = AtomicU64::new(1);
static BOOST: AtomicU32 = AtomicU32::new(0x3f80_0000);
static NORM: AtomicBool = AtomicBool::new(true);
const TARGET: f32 = 0.2;

pub fn set_normalize(on: bool) {
    NORM.store(on, Ordering::Relaxed);
}

pub fn set_boost(db: f32) {
    let g = 10f32.powf(db.clamp(0.0, 20.0) / 20.0);
    BOOST.store(g.to_bits(), Ordering::Relaxed);
}

pub fn boost() -> f32 {
    f32::from_bits(BOOST.load(Ordering::Relaxed))
}

pub fn set(c: Config) {
    if let Ok(mut g) = CFG.write() {
        *g = c;
    }
    VER.fetch_add(1, Ordering::Relaxed);
}

pub fn get() -> Config {
    CFG.read().map(|g| g.clone()).unwrap_or_default()
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Biquad {
    fn peak(f: f32, fs: f32, gain: f32, q: f32) -> Biquad {
        let a = 10f32.powf(gain / 40.0);
        let w = 2.0 * std::f32::consts::PI * f / fs;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        let a0 = 1.0 + al / a;
        Biquad { b0: (1.0 + al * a) / a0, b1: (-2.0 * c) / a0, b2: (1.0 - al * a) / a0, a1: (-2.0 * c) / a0, a2: (1.0 - al / a) / a0 }
    }

    fn shelf(f: f32, fs: f32, gain: f32, high: bool) -> Biquad {
        let a = 10f32.powf(gain / 40.0);
        let w = 2.0 * std::f32::consts::PI * f / fs;
        let (s, c) = w.sin_cos();
        let al = s / 2.0 * std::f32::consts::SQRT_2;
        let sa = 2.0 * a.sqrt() * al;
        if high {
            let a0 = (a + 1.0) - (a - 1.0) * c + sa;
            Biquad {
                b0: a * ((a + 1.0) + (a - 1.0) * c + sa) / a0,
                b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * c) / a0,
                b2: a * ((a + 1.0) + (a - 1.0) * c - sa) / a0,
                a1: 2.0 * ((a - 1.0) - (a + 1.0) * c) / a0,
                a2: ((a + 1.0) - (a - 1.0) * c - sa) / a0,
            }
        } else {
            let a0 = (a + 1.0) + (a - 1.0) * c + sa;
            Biquad {
                b0: a * ((a + 1.0) - (a - 1.0) * c + sa) / a0,
                b1: 2.0 * a * ((a - 1.0) - (a + 1.0) * c) / a0,
                b2: a * ((a + 1.0) - (a - 1.0) * c - sa) / a0,
                a1: -2.0 * ((a - 1.0) + (a + 1.0) * c) / a0,
                a2: ((a + 1.0) + (a - 1.0) * c - sa) / a0,
            }
        }
    }

    fn highpass(f: f32, fs: f32) -> Biquad {
        let w = 2.0 * std::f32::consts::PI * f / fs;
        let (s, c) = w.sin_cos();
        let al = s / std::f32::consts::SQRT_2;
        let a0 = 1.0 + al;
        Biquad { b0: (1.0 + c) / 2.0 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - al) / a0 }
    }

    fn lowpass(f: f32, fs: f32) -> Biquad {
        let w = 2.0 * std::f32::consts::PI * f / fs;
        let (s, c) = w.sin_cos();
        let al = s / std::f32::consts::SQRT_2;
        let a0 = 1.0 + al;
        Biquad { b0: (1.0 - c) / 2.0 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - al) / a0 }
    }

    #[inline]
    fn run(&self, x: f32, z: &mut [f32; 2]) -> f32 {
        let y = self.b0 * x + z[0];
        z[0] = self.b1 * x - self.a1 * y + z[1];
        z[1] = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Default)]
pub struct Chain {
    ver: u64,
    rate: u32,
    ch: usize,
    on: bool,
    karaoke: bool,
    pre: f32,
    filters: Vec<Biquad>,
    state: Vec<[f32; 2]>,
    lp: Biquad,
    lp_state: [f32; 2],
    lp2_state: [f32; 2],
    hp: Biquad,
    hp_state: [f32; 2],
    hp2_state: [f32; 2],
    kmix: f32,
    kwant: f32,
    kamt: f32,
    env: f32,
    ms: f32,
    ng: f32,
    seen: f32,
}

impl Chain {
    fn rebuild(&mut self, rate: u32, ch: usize) {
        let c = get();
        self.ver = VER.load(Ordering::Relaxed);
        self.rate = rate;
        self.ch = ch;
        self.on = c.enabled;
        self.karaoke = ch == 2 && (c.karaoke || self.kmix > 0.0001);
        self.kwant = if c.karaoke && ch == 2 { 1.0 } else { 0.0 };
        self.kamt = c.kamt.clamp(0.0, 1.0);
        self.pre = if c.enabled { 10f32.powf(c.preamp.clamp(-12.0, 12.0) / 20.0) } else { 1.0 };
        self.filters.clear();
        let fs = rate as f32;
        if c.enabled {
            for (i, f) in FREQS.iter().enumerate() {
                let g = c.gains[i].clamp(-12.0, 12.0);
                if g.abs() < 0.05 || *f >= fs * 0.45 {
                    continue;
                }
                self.filters.push(match i {
                    0 => Biquad::shelf(*f * 1.6, fs, g, false),
                    9 => Biquad::shelf(*f * 0.7, fs, g, true),
                    _ => Biquad::peak(*f, fs, g, 1.05),
                });
            }
        }
        self.state = vec![[0.0; 2]; self.filters.len() * ch.max(1)];
        self.lp = Biquad::lowpass(160.0, fs);
        self.hp = Biquad::highpass((fs * 0.45).min(7000.0), fs);
    }

    fn level(&mut self, buf: &[f32], ch: usize) -> f32 {
        if self.ng <= 0.0 {
            self.ng = 1.0;
        }
        if buf.is_empty() {
            return self.ng;
        }
        let e = buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32;
        let secs = (buf.len() / ch.max(1)) as f32 / self.rate.max(1) as f32;
        if e > 1e-5 {
            self.seen += secs;
            let tau = if self.seen < 2.0 { 0.5 } else { 8.0 };
            self.ms = if self.ms <= 0.0 { e } else { self.ms + (e - self.ms) * (1.0 - (-secs / tau).exp()) };
        }
        if self.ms > 0.0 {
            let want = (TARGET / self.ms.sqrt()).clamp(0.35, 3.0);
            let tau = if self.seen < 2.0 { 0.3 } else if want < self.ng { 0.8 } else { 4.0 };
            self.ng += (want - self.ng) * (1.0 - (-secs / tau).exp());
        }
        self.ng
    }

    pub fn process(&mut self, buf: &mut [f32], ch: usize, rate: u32) {
        if self.ver != VER.load(Ordering::Relaxed) || self.rate != rate || self.ch != ch {
            self.rebuild(rate, ch);
        }
        let norm = if NORM.load(Ordering::Relaxed) { self.level(buf, ch) } else { 1.0 };
        let amp = boost() * norm;
        if !self.on && !self.karaoke && (amp - 1.0).abs() <= 0.0001 {
            return;
        }
        let ch = ch.max(1);
        if self.karaoke {
            let step = 1.0 / (self.rate.max(1) as f32 * 0.25);
            let keep = 1.0 - self.kamt;
            for fr in buf.chunks_exact_mut(2) {
                self.kmix = if self.kmix < self.kwant { (self.kmix + step).min(self.kwant) } else { (self.kmix - step).max(self.kwant) };
                let (l, r) = (fr[0], fr[1]);
                let mid = (l + r) * 0.5;
                let side = (l - r) * 0.5;
                let low = self.lp.run(self.lp.run(mid, &mut self.lp_state), &mut self.lp2_state);
                let high = self.hp.run(self.hp.run(mid, &mut self.hp_state), &mut self.hp2_state);
                let kept = low + high + (mid - low - high) * keep;
                let k = self.kmix;
                fr[0] = l * (1.0 - k) + (side * 1.25 + kept) * k;
                fr[1] = r * (1.0 - k) + (-side * 1.25 + kept) * k;
            }
            if self.kmix <= 0.0001 && self.kwant == 0.0 {
                self.karaoke = false;
            }
        }
        if !self.filters.is_empty() {
            for fr in buf.chunks_exact_mut(ch) {
                for (c, s) in fr.iter_mut().enumerate() {
                    let mut x = *s;
                    for (k, f) in self.filters.iter().enumerate() {
                        x = f.run(x, &mut self.state[k * ch + c]);
                    }
                    *s = x;
                }
            }
        }
        let pre = self.pre * amp;
        if amp > 1.0001 {
            for fr in buf.chunks_exact_mut(ch) {
                let peak = fr.iter().fold(0.0f32, |m, s| m.max((s * pre).abs()));
                self.env = if peak > self.env { self.env + (peak - self.env) * 0.5 } else { self.env * 0.9985 + peak * 0.0015 };
                let g = if self.env > 1.5 { 1.5 / self.env } else { 1.0 };
                for s in fr.iter_mut() {
                    *s = soft(*s * pre * g);
                }
            }
            return;
        }
        let boosting = self.on && (pre > 1.0 || !self.filters.is_empty());
        for s in buf.iter_mut() {
            let x = *s * pre;
            *s = if boosting { soft(x) } else { x };
        }
    }
}

#[inline]
fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.85 {
        x
    } else {
        x.signum() * (0.85 + 0.15 * ((a - 0.85) / 0.15).tanh())
    }
}
