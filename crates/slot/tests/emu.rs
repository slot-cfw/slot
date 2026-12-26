use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use slot::audio::{AudioSink, StubSink};
use slot::emu::{CoreState, EmuHandle, Speed, FAST_STEPS_MAX};
use slot::persist::Snapshot;
use slot_retro::{AvInfo, ButtonMask, CoreError, LinkChannel, MockCore, RetroCore};

fn spawn() -> EmuHandle {
    spawn_with(None)
}

fn spawn_with(sav: Option<Vec<u8>>) -> EmuHandle {
    spawn_into(StubSink::new(), sav)
}

fn drain(sink: StubSink) {
    std::thread::spawn(move || loop {
        sink.device_drain();
        std::thread::sleep(Duration::from_millis(2));
    });
}

fn spawn_into(mut sink: StubSink, sav: Option<Vec<u8>>) -> EmuHandle {
    sink.open(32_768).expect("the stub refused to open");
    drain(sink.clone());
    let emu = EmuHandle::spawn(
        Box::new(MockCore::new()),
        PathBuf::from("mock"),
        sink.ring(),
        sav,
        None,
    );
    emu.set_speed(Speed::Normal);
    assert!(
        wait_for(|| emu.state() != CoreState::Loading),
        "the core never finished loading"
    );
    assert_eq!(emu.state(), CoreState::Ready);
    emu
}

fn wait_for(cond: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if cond() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn frame_count(emu: &EmuHandle) -> u64 {
    let bytes = emu
        .request_state()
        .recv_timeout(Duration::from_secs(2))
        .expect("the worker never answered a state request");
    u64::from_le_bytes(bytes.try_into().expect("mock state is a u64 counter"))
}

#[test]
fn a_worker_that_stops_while_muted_leaves_the_sink_audible() {
    let sink = StubSink::new();
    let emu = spawn_into(sink.clone(), None);
    emu.set_speed(Speed::Fast);
    assert!(wait_for(|| sink.muted()), "fast forward did not mute");
    drop(emu);
    assert!(!sink.muted(), "the sink stayed muted after the cart left");
}

fn held_counts(emu: &EmuHandle) -> (u64, u64) {
    emu.set_speed(Speed::Paused);
    assert!(
        wait_for(|| emu.observed_speed() == Speed::Paused),
        "the worker never saw the pause"
    );
    (frame_count(emu), emu.published_count())
}

struct Probe {
    inner: MockCore,
    cost: Duration,
    skip: bool,
    log: Arc<Mutex<Vec<bool>>>,
}

impl Probe {
    fn new(cost: Duration) -> (Box<Probe>, Arc<Mutex<Vec<bool>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let probe = Box::new(Probe {
            inner: MockCore::new(),
            cost,
            skip: false,
            log: log.clone(),
        });
        (probe, log)
    }
}

impl RetroCore for Probe {
    fn load(&mut self, rom: &Path) -> Result<(), CoreError> {
        self.inner.load(rom)
    }
    fn run_frame(&mut self, input: ButtonMask) {
        self.log.lock().expect("the skip log").push(self.skip);
        if !self.cost.is_zero() {
            std::thread::sleep(self.cost);
        }
        self.inner.run_frame(input);
    }
    fn set_frame_skip(&mut self, skip: bool) {
        self.skip = skip;
        self.inner.set_frame_skip(skip);
    }
    fn video_xrgb8888(&self) -> &[u8] {
        self.inner.video_xrgb8888()
    }
    fn take_audio(&mut self) -> Vec<i16> {
        self.inner.take_audio()
    }
    fn serialize(&mut self) -> Result<Vec<u8>, CoreError> {
        self.inner.serialize()
    }
    fn unserialize(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.inner.unserialize(data)
    }
    fn save_ram(&self) -> Option<Vec<u8>> {
        self.inner.save_ram()
    }
    fn load_save_ram(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.inner.load_save_ram(data)
    }
    fn av_info(&self) -> AvInfo {
        self.inner.av_info()
    }
}

fn spawn_probe(cost: Duration) -> (EmuHandle, Arc<Mutex<Vec<bool>>>) {
    let mut sink = StubSink::new();
    sink.open(32_768).expect("the stub refused to open");
    drain(sink.clone());
    let (core, log) = Probe::new(cost);
    let emu = EmuHandle::spawn(core, PathBuf::from("mock"), sink.ring(), None, None);
    assert!(
        wait_for(|| emu.state() == CoreState::Ready),
        "the core never finished loading"
    );
    (emu, log)
}

#[test]
fn every_speed_publishes_the_frame_the_core_last_ran() {
    let emu = spawn();
    for ceiling in [2, 3, 4, FAST_STEPS_MAX] {
        emu.set_fast_quarters(ceiling * 4);
        emu.set_speed(Speed::Fast);
        std::thread::sleep(Duration::from_millis(120));
        let (frames, _) = held_counts(&emu);
        let shown = emu.latest_frame().expect("nothing was ever published");

        let mut reference = MockCore::new();
        reference
            .unserialize(&frames.to_le_bytes())
            .expect("the reference core refused the frame count");
        assert_eq!(
            &shown[..],
            reference.video_xrgb8888(),
            "at a ceiling of {ceiling} the picture shown is not frame {frames}"
        );
    }
}

#[test]
fn battery_save_ram_reaches_the_core_and_comes_back() {
    let mut sav = vec![0u8; 8 * 1024];
    sav[7] = 0xab;
    let emu = spawn_with(Some(sav.clone()));
    let got = emu
        .snapshot()
        .save_ram()
        .expect("the core reported no save ram");
    assert_eq!(got, sav);
}

struct PairedLink {
    tx: mpsc::Sender<Vec<u8>>,
    rx: mpsc::Receiver<Vec<u8>>,
}

fn paired_links() -> (PairedLink, PairedLink) {
    let (tx_a, rx_b) = mpsc::channel();
    let (tx_b, rx_a) = mpsc::channel();
    (
        PairedLink { tx: tx_a, rx: rx_a },
        PairedLink { tx: tx_b, rx: rx_b },
    )
}

impl LinkChannel for PairedLink {
    fn send(&mut self, _flags: i32, buf: &[u8]) {
        let _ = self.tx.send(buf.to_vec());
    }

    fn try_recv(&mut self) -> Option<Vec<u8>> {
        self.rx.try_recv().ok()
    }
}

struct ClosingLink {
    closed: Arc<AtomicBool>,
}

impl LinkChannel for ClosingLink {
    fn send(&mut self, _flags: i32, _buf: &[u8]) {}
    fn try_recv(&mut self) -> Option<Vec<u8>> {
        None
    }
    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

#[test]
fn a_link_that_ends_or_drops_is_noticed_and_then_forgotten() {
    {
        let emu = spawn();
        let closed = Arc::new(AtomicBool::new(false));
        emu.begin_link(
            0,
            Box::new(ClosingLink {
                closed: closed.clone(),
            }),
        );
        assert!(wait_for(|| emu.net().is_active()));
        assert!(!emu.link_lost(), "lost before the far end went");
        closed.store(true, Ordering::SeqCst);
        assert!(
            wait_for(|| emu.link_lost()),
            "the closed transport was never noticed"
        );
    }
    {
        let emu = spawn();
        let closed = Arc::new(AtomicBool::new(true));
        emu.begin_link(0, Box::new(ClosingLink { closed }));
        assert!(wait_for(|| emu.link_lost()));
        emu.end_link();
        assert!(
            wait_for(|| !emu.link_lost()),
            "the flag outlived the session"
        );
        emu.begin_link(
            0,
            Box::new(ClosingLink {
                closed: Arc::new(AtomicBool::new(false)),
            }),
        );
        assert!(wait_for(|| emu.net().is_active()));
        assert!(!emu.link_lost(), "a new session started already lost");
    }
    {
        struct EndedLink {
            ended: Arc<AtomicBool>,
        }
        impl LinkChannel for EndedLink {
            fn send(&mut self, _flags: i32, _buf: &[u8]) {}
            fn try_recv(&mut self) -> Option<Vec<u8>> {
                None
            }
            fn peer_ended(&self) -> bool {
                self.ended.load(Ordering::SeqCst)
            }
        }

        let emu = spawn();
        let ended = Arc::new(AtomicBool::new(false));
        emu.begin_link(
            0,
            Box::new(EndedLink {
                ended: ended.clone(),
            }),
        );
        assert!(wait_for(|| emu.net().is_active()), "begin_link never took");
        assert!(!emu.peer_ended(), "ended before the peer said anything");

        ended.store(true, Ordering::SeqCst);
        assert!(
            wait_for(|| emu.peer_ended()),
            "the peer's ending was never noticed"
        );

        emu.end_link();
        assert!(
            wait_for(|| !emu.peer_ended()),
            "the flag outlived the session it belonged to"
        );
    }
}

#[test]
fn beginning_a_link_clears_what_the_last_session_left_behind() {
    let emu = spawn();
    let (_here, there) = paired_links();
    emu.begin_link(0, Box::new(there));
    assert!(wait_for(|| emu.net().is_active()), "begin_link never took");

    emu.end_link();
    assert!(wait_for(|| !emu.net().is_active()), "end_link never took");

    emu.net()
        .push_outbound(b"the core did not hear the session end".to_vec());
    emu.net().push_inbound(b"and neither did this".to_vec());

    let (mut here, there) = paired_links();
    emu.begin_link(1, Box::new(there));
    assert!(
        wait_for(|| emu.net().is_active()),
        "the second begin_link never took"
    );
    std::thread::sleep(Duration::from_millis(100));

    assert_eq!(
        here.try_recv(),
        None,
        "the last session's traffic opened this one, to a peer that never asked for it"
    );
    assert_eq!(
        emu.net().take_inbound(),
        None,
        "a packet from before this session was waiting for its core"
    );
}

#[test]
fn an_ending_asked_for_in_the_last_present_still_reaches_the_peer() {
    struct Bye {
        order: Arc<Mutex<Vec<&'static str>>>,
    }
    impl LinkChannel for Bye {
        fn send(&mut self, _flags: i32, _buf: &[u8]) {}
        fn try_recv(&mut self) -> Option<Vec<u8>> {
            None
        }
        fn send_end(&mut self) {
            self.order.lock().expect("order").push("bye");
        }
    }
    impl Drop for Bye {
        fn drop(&mut self) {
            self.order.lock().expect("order").push("drop");
        }
    }

    let (emu, _log) = spawn_probe(Duration::from_millis(400));
    emu.set_speed(Speed::Normal);
    let order = Arc::new(Mutex::new(Vec::new()));
    emu.begin_link(
        0,
        Box::new(Bye {
            order: order.clone(),
        }),
    );
    assert!(wait_for(|| emu.net().is_active()), "begin_link never took");

    emu.end_link();
    drop(emu);

    assert_eq!(
        *order.lock().expect("order"),
        vec!["bye", "drop"],
        "the cart leaving took the goodbye with it: the peer was never told the link ended"
    );
}

#[test]
fn a_state_asked_for_in_the_last_present_is_still_answered() {
    let (emu, _log) = spawn_probe(Duration::from_millis(400));
    emu.set_speed(Speed::Normal);
    std::thread::sleep(Duration::from_millis(100));

    let state = emu.request_state();
    drop(emu);

    assert!(
        state.recv_timeout(Duration::from_secs(2)).is_ok(),
        "a flush racing the cart out of the slot was never answered"
    );
}

const PANEL: Duration = Duration::from_micros(16_760);

#[test]
fn a_driven_worker_runs_one_frame_per_tick() {
    let emu = spawn();
    emu.set_driven(true);
    assert!(
        wait_for(|| emu.locked()),
        "the worker never locked to the display"
    );
    emu.tick(PANEL);
    emu.wait_frame(Duration::from_millis(100));
    let before = emu.published_count();
    for _ in 0..20 {
        emu.tick(PANEL);
        assert!(
            emu.wait_frame(Duration::from_millis(100)),
            "a tick's frame never arrived"
        );
        std::thread::sleep(Duration::from_millis(8));
    }
    assert_eq!(emu.published_count(), before + 20, "not one frame per tick");
}

#[test]
fn a_core_stuck_in_a_frame_does_not_hold_the_caller_past_two_seconds() {
    let (emu, _) = spawn_probe(Duration::from_secs(4));
    emu.set_speed(Speed::Normal);
    std::thread::sleep(Duration::from_millis(200));
    let snapshot = emu.snapshot();
    let asked = Instant::now();
    let state = snapshot.state();
    let waited = asked.elapsed();
    assert!(
        state.is_none(),
        "a state came back from a core that was stuck"
    );
    assert!(
        waited < Duration::from_secs(3),
        "the caller waited {waited:?} on a stuck core"
    );
}
