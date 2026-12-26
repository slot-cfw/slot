use std::io;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use slot::link_net::{Cancel, TcpLink};
use slot::link_radio::{LinkRole, RadioFail};
use slot::link_start::{LinkFail, LinkProgress, LinkStarter};

const BAIL: Duration = Duration::from_secs(5);

fn drain(starter: &mut LinkStarter) -> LinkProgress {
    let deadline = Instant::now() + BAIL;
    loop {
        match starter.poll() {
            Some(LinkProgress::At(_)) => {}
            Some(outcome) => return outcome,
            None => std::thread::sleep(Duration::from_millis(2)),
        }
        assert!(
            Instant::now() < deadline,
            "the worker never reached an outcome"
        );
    }
}

#[test]
fn a_failed_link_takes_the_radio_down_once() {
    {
        let tried_socket = Arc::new(AtomicBool::new(false));
        let seen = tried_socket.clone();
        let downs = Arc::new(AtomicUsize::new(0));
        let count = downs.clone();
        let mut starter = LinkStarter::spawn_with(
            Box::new(|_role, _| Err(RadioFail::Radio("no ap".into()))),
            Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }),
            LinkRole::Host,
            0,
            Box::new(move |_, _| {
                seen.store(true, Ordering::SeqCst);
                Err(io::Error::other("must not be reached"))
            }),
        );
        let outcome = drain(&mut starter);
        assert!(matches!(outcome, LinkProgress::Failed(LinkFail::Radio)));
        assert!(
            !tried_socket.load(Ordering::SeqCst),
            "opened a socket on a network that never came up"
        );
        assert_eq!(
            downs.load(Ordering::SeqCst),
            1,
            "a radio that only half came up must still be taken down"
        );
    }
    {
        let downs = Arc::new(AtomicUsize::new(0));
        let count = downs.clone();
        let mut starter = LinkStarter::spawn_with(
            Box::new(|_, _| Ok(())),
            Box::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            }),
            LinkRole::Host,
            0,
            Box::new(|_, _| Err(io::Error::new(io::ErrorKind::TimedOut, "nobody"))),
        );
        let outcome = drain(&mut starter);
        assert!(matches!(
            outcome,
            LinkProgress::Failed(LinkFail::NobodyCame)
        ));
        assert_eq!(
            downs.load(Ordering::SeqCst),
            1,
            "a failed link must never leave the radio up"
        );
        assert!(
            starter.poll().is_none(),
            "the worker said how it ended; there is nothing after that"
        );
    }
}

#[test]
fn a_link_that_comes_up_leaves_the_radio_up() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let downs = Arc::new(AtomicUsize::new(0));
    let count = downs.clone();
    let peer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        TcpLink::join("127.0.0.1", port)
    });
    let mut starter = LinkStarter::spawn_with(
        Box::new(|_, _| Ok(())),
        Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }),
        LinkRole::Host,
        port,
        Box::new(|port, cancel: &Cancel| {
            TcpLink::host_until("127.0.0.1", port, Duration::from_secs(10), cancel)
        }),
    );
    let outcome = drain(&mut starter);
    assert!(
        matches!(outcome, LinkProgress::Ready(_)),
        "the peer arrived inside the bound, so this is a link"
    );
    let _joiner = peer.join().unwrap().expect("joiner connected");
    assert_eq!(
        downs.load(Ordering::SeqCst),
        0,
        "tearing the radio down on success kills the session it was brought up for"
    );
    assert!(
        starter.poll().is_none(),
        "a worker that has handed over its link must not then invent a failure"
    );
}

#[test]
fn a_worker_that_dies_is_reported_rather_than_polled_forever() {
    let mut starter = LinkStarter::spawn_with(
        Box::new(|_, _| panic!("the radio call blew up")),
        Box::new(|| {}),
        LinkRole::Host,
        0,
        Box::new(|_, _| Err(io::Error::other("must not be reached"))),
    );
    assert!(matches!(
        drain(&mut starter),
        LinkProgress::Failed(LinkFail::PeerVanished)
    ));
}

#[test]
fn a_link_that_comes_up_after_the_player_left_puts_the_radio_back() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let accepted = listener.accept();
        std::thread::sleep(Duration::from_millis(300));
        drop(accepted);
    });

    let downs = Arc::new(AtomicUsize::new(0));
    let count = downs.clone();
    let gate = Arc::new(AtomicBool::new(false));
    let open = gate.clone();

    let starter = LinkStarter::spawn_with(
        Box::new(|_, _| Ok(())),
        Box::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
        }),
        LinkRole::Join,
        port,
        Box::new(move |p, _| {
            while !open.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            TcpLink::join("127.0.0.1", p)
        }),
    );

    drop(starter);
    gate.store(true, Ordering::SeqCst);

    let deadline = Instant::now() + Duration::from_secs(5);
    while downs.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        downs.load(Ordering::SeqCst),
        1,
        "a link nobody was left to receive must still put the radio back"
    );
    let _ = peer.join();
}
