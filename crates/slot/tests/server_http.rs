use slot::server::{Reply, Server};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

fn start(pin: &str) -> (tempfile::TempDir, Server) {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(dir.path().to_path_buf(), 0, pin.to_string()).unwrap();
    (dir, server)
}

fn request(port: u16, raw: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    out
}

fn b64(input: &str) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.as_bytes().chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |a, (i, b)| a | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[test]
fn api_needs_the_pin() {
    let (_d, server) = start("1234");
    let p = server.port();
    let r = request(p, "GET /api/anything HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.starts_with("HTTP/1.1 401"), "{r}");
    let bad = format!(
        "GET /api/anything HTTP/1.1\r\nAuthorization: Basic {}\r\n\r\n",
        b64("slot:0000")
    );
    assert!(request(p, &bad).starts_with("HTTP/1.1 401"));
    let wrong_user = format!(
        "GET /api/anything HTTP/1.1\r\nAuthorization: Basic {}\r\n\r\n",
        b64("nonna:1234")
    );
    assert!(request(p, &wrong_user).starts_with("HTTP/1.1 401"));
    let good = format!(
        "GET /api/anything HTTP/1.1\r\nAuthorization: Basic {}\r\n\r\n",
        b64("slot:1234")
    );
    assert!(!request(p, &good).starts_with("HTTP/1.1 401"));
    server.stop();
}

#[test]
fn stop_returns_while_a_transfer_is_stalled() {
    {
        let dir = tempfile::tempdir().unwrap();
        let handler: slot::server::Handler =
            std::sync::Arc::new(|root, req| match req.body.save_to(&root.join("up.bin")) {
                Ok(()) => Reply::json(serde_json::json!({})),
                Err(_) => Reply::error(500, "failed"),
            });
        let server =
            Server::start_with(dir.path().to_path_buf(), 0, "1234".into(), handler).unwrap();
        let auth = b64("slot:1234");
        let mut s = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        write!(
        s,
        "POST /api/upload/x HTTP/1.1\r\nAuthorization: Basic {auth}\r\nContent-Length: 1000\r\n\r\nhalf"
    )
    .unwrap();
        let part = dir.path().join("up.bin.part");
        let t = Instant::now();
        while !part.exists() && t.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(part.exists());
        let t = Instant::now();
        server.stop();
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        assert!(!part.exists());
        assert!(!dir.path().join("up.bin").exists());
    }
    {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.bin");
        std::fs::write(&big, vec![7u8; 64 * 1024 * 1024]).unwrap();
        let target = big.clone();
        let handler: slot::server::Handler =
            std::sync::Arc::new(move |_, _| Reply::file(target.clone()));
        let server =
            Server::start_with(dir.path().to_path_buf(), 0, "1234".into(), handler).unwrap();
        let auth = b64("slot:1234");
        let mut s = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        write!(
            s,
            "GET /api/file HTTP/1.1\r\nAuthorization: Basic {auth}\r\n\r\n"
        )
        .unwrap();
        let mut first = [0u8; 16];
        s.read_exact(&mut first).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let t = Instant::now();
        server.stop();
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        drop(s);
    }
}

fn with_web() -> (tempfile::TempDir, Server) {
    let (d, server) = start("1234");
    let web = d.path().join("System").join("web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "<html>slot</html>").unwrap();
    std::fs::write(web.join("assets").join("app.js"), "let a = 1;").unwrap();
    std::fs::write(d.path().join("System").join("secret.txt"), "hidden").unwrap();
    (d, server)
}

#[test]
fn static_paths_cannot_leave_the_web_folder() {
    let (_d, server) = with_web();
    let p = server.port();
    for target in [
        "/..%2Fsecret.txt",
        "/../secret.txt",
        "/assets/%2e%2e/%2e%2e/secret.txt",
        "/assets/..%5C..%5Csecret.txt",
        "/..%20/secret.txt",
        "/.../secret.txt",
        "/.. /secret.txt",
    ] {
        let r = request(p, &format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n"));
        assert!(!r.contains("hidden"), "{target}: {r}");
        assert!(!r.starts_with("HTTP/1.1 200"), "{target}: {r}");
    }
    server.stop();
}
