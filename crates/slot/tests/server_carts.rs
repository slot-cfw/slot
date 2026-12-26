use slot::server::Server;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

const AUTH: &str = "c2xvdDoxMjM0";
fn start() -> (tempfile::TempDir, Server) {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(dir.path().to_path_buf(), 0, "1234".to_string()).unwrap();
    (dir, server)
}

fn get_with(port: u16, target: &str, auth: bool) -> (u16, String, Vec<u8>) {
    let line = if auth {
        format!("Authorization: Basic {AUTH}\r\n")
    } else {
        String::new()
    };
    let raw = format!("GET {target} HTTP/1.1\r\nHost: x\r\n{line}\r\n");
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let split = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&out[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    (status, head, out[split + 4..].to_vec())
}

fn get(port: u16, target: &str) -> (u16, String, Vec<u8>) {
    get_with(port, target, true)
}

fn put(root: &Path, rel: &str, data: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

#[test]
fn v_cannot_reach_outside_the_cache() {
    let (dir, server) = start();
    put(dir.path(), "Games/GBA/Alpha.gba", b"rom");
    put(dir.path(), "Secret.webp", b"secret");
    let (status, _, body) = get(
        server.port(),
        "/api/games/GBA/0/cart?v=..%2F..%2F..%2FSecret",
    );
    assert_eq!(status, 200);
    assert_ne!(body, b"secret");
    server.stop();
}
