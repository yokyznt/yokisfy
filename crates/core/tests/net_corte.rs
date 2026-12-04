use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use yokisfy_core::net::HttpReader;

fn serve(data: Arc<Vec<u8>>, ranges: bool) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let data = data.clone();
            let n = hits.fetch_add(1, Ordering::SeqCst);
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let k = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..k]).to_lowercase();
                let from = req.lines().find_map(|l| l.strip_prefix("range: bytes=")).and_then(|v| v.trim_end_matches('-').trim().trim_end_matches('-').parse::<usize>().ok()).unwrap_or(0);
                let (status, start) = if ranges && from > 0 { ("206 Partial Content", from) } else { ("200 OK", 0) };
                let body = &data[start..];
                let extra = if status.starts_with("206") { format!("Content-Range: bytes {}-{}/{}\r\n", start, data.len() - 1, data.len()) } else { String::new() };
                let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nAccept-Ranges: {}\r\n{extra}Connection: close\r\n\r\n", body.len(), if ranges { "bytes" } else { "none" });
                let _ = s.write_all(head.as_bytes());
                let cut = if n == 0 { body.len() / 3 } else { body.len() };
                let _ = s.write_all(&body[..cut]);
            });
        }
    });
    format!("http://{addr}/a.mp3")
}

fn check(ranges: bool) {
    let data: Arc<Vec<u8>> = Arc::new((0..900_000u32).map(|i| (i % 251) as u8).collect());
    let url = serve(data.clone(), ranges);
    let mut r = HttpReader::open(&url).unwrap();
    let mut out = Vec::new();
    r.read_to_end(&mut out).unwrap();
    assert_eq!(out.len(), data.len());
    assert!(out == *data);
}

#[test]
fn reanuda_con_rangos() {
    check(true);
}

#[test]
fn reanuda_sin_rangos() {
    check(false);
}
