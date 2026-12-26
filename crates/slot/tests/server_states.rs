use slot::server::Server;
use slot_store::{Core, Platform, StateRing};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

const AUTH: &str = "c2xvdDoxMjM0";
const A: &str = "2026-10-01_10-00-00";
const OTHER: &str = "2026-10-02_10-00-00";
fn start() -> (tempfile::TempDir, Server) {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::start(dir.path().to_path_buf(), 0, "1234".to_string()).unwrap();
    (dir, server)
}

fn call(port: u16, method: &str, target: &str) -> (u16, String) {
    let raw = format!(
        "{method} {target} HTTP/1.1\r\nHost: x\r\nAuthorization: Basic {AUTH}\r\nContent-Length: 0\r\n\r\n"
    );
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    s.write_all(raw.as_bytes()).unwrap();
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).into_owned();
    let status = text
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let body = text
        .split_once("\r\n\r\n")
        .map(|(_, b)| b.to_string())
        .unwrap_or_default();
    (status, body)
}

fn library(root: &Path) {
    std::fs::create_dir_all(root.join("Games/GBA")).unwrap();
    std::fs::write(root.join("Games/GBA/Alpha.gba"), b"rom").unwrap();
}

fn ring(root: &Path, core: Core) -> StateRing {
    StateRing::new(root, Platform::Gba, core, "Alpha")
}

#[test]
fn delete_removes_the_named_state_or_resume() {
    {
        let (d, server) = start();
        library(d.path());
        let states = ring(d.path(), Core::Mgba);
        states.push(b"one", b"png1", A).unwrap();
        states.push(b"two", b"png2", OTHER).unwrap();
        let p = server.port();
        let (status, body) = call(p, "DELETE", &format!("/api/games/GBA/0/states/mgba/{A}"));
        assert_eq!(status, 200, "{body}");
        let dir = d.path().join("States/GBA/mgba/Alpha");
        assert!(!dir.join(format!("0_{A}.state")).exists());
        assert!(!dir.join(format!("0_{A}.png")).exists());
        assert_eq!(
            std::fs::read(dir.join(format!("1_{OTHER}.state"))).unwrap(),
            b"two",
            "deleting one state took another with it"
        );
        assert_eq!(
            call(p, "DELETE", &format!("/api/games/GBA/0/states/mgba/{A}")).0,
            404
        );
        server.stop();
    }
    {
        let (d, server) = start();
        library(d.path());
        ring(d.path(), Core::Mgba).write_resume(b"r").unwrap();
        let p = server.port();
        assert_eq!(
            call(p, "DELETE", "/api/games/GBA/0/states/mgba/resume").0,
            200
        );
        assert!(!ring(d.path(), Core::Mgba).has_resume());
        server.stop();
    }
}

#[test]
fn bad_stamp_is_refused() {
    let (d, server) = start();
    library(d.path());
    let p = server.port();
    assert_eq!(call(p, "GET", "/api/games/GBA/0/states/mgba/..").0, 400);
    assert_eq!(call(p, "DELETE", "/api/games/GBA/0/states/mgba/..").0, 400);
    assert_eq!(
        call(p, "GET", "/api/games/GBA/0/states/mgba/x.state").0,
        400
    );
    server.stop();
}
