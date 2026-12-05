use yokisfy_core::dsp::{self, Chain, Config};

fn tone(f: f32, l: f32, r: f32, rate: u32, secs: f32) -> Vec<f32> {
    let n = (rate as f32 * secs) as usize;
    let mut v = Vec::with_capacity(n * 2);
    for i in 0..n {
        let s = (2.0 * std::f32::consts::PI * f * i as f32 / rate as f32).sin();
        v.push(s * l);
        v.push(s * r);
    }
    v
}

fn rms(v: &[f32]) -> f32 {
    let tail = &v[v.len() / 2..];
    (tail.iter().map(|x| x * x).sum::<f32>() / tail.len() as f32).sqrt()
}

fn run(f: f32, l: f32, r: f32, amt: f32) -> f32 {
    dsp::set_normalize(false);
    dsp::set_boost(0.0);
    dsp::set(Config { enabled: false, gains: [0.0; 10], preamp: 0.0, karaoke: true, kamt: amt });
    let mut c = Chain::default();
    let mut b = tone(f, l, r, 48000, 2.0);
    for ch in b.chunks_mut(4096) {
        c.process(ch, 2, 48000);
    }
    rms(&b) / rms(&tone(f, l, r, 48000, 2.0))
}

#[test]
fn karaoke() {
    let voz = run(1000.0, 1.0, 1.0, 1.0);
    let bajo = run(60.0, 1.0, 1.0, 1.0);
    let lado = run(1000.0, 1.0, 0.0, 1.0);
    let media = run(1000.0, 1.0, 1.0, 0.5);
    println!("voz {voz:.3} bajo {bajo:.3} lado {lado:.3} media {media:.3}");
    assert!(voz < 0.1);
    assert!(bajo > 0.8);
    assert!(lado > 0.5);
    assert!(media > 0.35 && media < 0.65);
}
