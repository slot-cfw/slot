use std::time::{Duration, Instant};

use slot::audio::{ring_capacity, AudioSink, Ring, OUTPUT_HZ};

fn ramp(frames: usize, from: i16) -> Vec<i16> {
    (0..frames * 2)
        .map(|i| from.wrapping_add(i as i16))
        .collect()
}

#[test]
fn push_blocking_waits_instead_of_discarding() {
    let r = std::sync::Arc::new(Ring::new(64));
    let w = r.clone();
    let h = std::thread::spawn(move || w.push_blocking(&[7i16; 256]));
    let mut out = vec![0i16; 64];
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        r.fill(&mut out);
    }
    h.join().unwrap();
    assert_eq!(r.overruns(), 0, "push_blocking dropped rather than waited");
}

#[test]
fn a_device_that_stopped_draining_does_not_freeze_the_emulator() {
    let r = Ring::new(8);
    r.push_blocking(&[1i16; 32]);
    let start = std::time::Instant::now();
    for _ in 0..20 {
        r.push_blocking(&[1i16; 32]);
    }
    assert!(
        start.elapsed() < std::time::Duration::from_millis(500),
        "twenty frames took {:?} against a dead device",
        start.elapsed()
    );
    assert!(r.overruns() > 0, "the drops went uncounted");
}

#[test]
fn samples_come_back_in_order_across_the_wrap() {
    let r = Ring::new(8);
    r.push(&ramp(6, 1));

    let mut out = vec![0i16; 8];
    r.fill(&mut out);
    assert_eq!(out, ramp(6, 1)[..8]);

    r.push(&ramp(5, 100));
    let mut rest = vec![0i16; 14];
    r.fill(&mut rest);
    let mut want = ramp(6, 1)[8..].to_vec();
    want.extend(ramp(5, 100));
    assert_eq!(rest, want);
}

#[test]
fn a_ring_that_ran_dry_rebuilds_its_cushion_before_playing_again() {
    let r = Ring::new(ring_capacity(48_000));
    let target = r.capacity_frames() / 2;
    let mut out = vec![0i16; 512 * 2];
    r.fill(&mut out);
    assert!(
        r.underruns() > 0,
        "a dry ring with a producer is an underrun"
    );

    r.push(&ramp(200, 1));
    r.fill(&mut out);
    assert!(
        out.iter().all(|s| *s == 0),
        "a fragment was played before the cushion was back"
    );
    assert_eq!(
        r.queued_frames(),
        200,
        "the fragment was drained rather than held"
    );

    r.push(&ramp(target, 1));
    r.fill(&mut out);
    assert!(
        out.iter().any(|s| *s != 0),
        "the cushion was full and still nothing played"
    );
}

#[test]
fn the_cushion_at_an_odd_capacity_still_ends_on_a_frame() {
    assert_eq!(
        ring_capacity(32_768) % 2,
        1,
        "this rate no longer has an odd capacity, so it no longer exercises the bug"
    );
    let r = Ring::new(ring_capacity(32_768));
    r.reopen(32_768);

    let mut cushion = vec![1i16; r.queued_frames() * 2];
    r.fill(&mut cushion);
    assert!(
        cushion.iter().all(|s| *s == 0),
        "the cushion was not silence"
    );
    let block: Vec<i16> = (0..64i16).flat_map(|k| [1000 + k, -1000 - k]).collect();
    r.push(&block);
    let mut out = vec![0i16; block.len()];
    r.fill(&mut out);
    assert_eq!(
        out, block,
        "the cushion ended mid frame, so left and right came back swapped"
    );
}

#[test]
fn silence_gives_the_device_up_and_sound_takes_it() {
    {
        let mut s = slot::audio::Silence::new(Duration::from_secs(3));
        let period = Duration::from_millis(500);
        let quiet = [0i16; 64];
        for _ in 0..5 {
            assert!(s.hear(&quiet, period));
        }
        assert!(!s.hear(&quiet, period), "still holding after 3s of silence");
        assert!(
            s.hear(&[0, 0, 3, 0], period),
            "sound did not reclaim the device"
        );
        assert!(s.hear(&quiet, period), "one sound did not restart the wait");
    }
    {
        let mut s = slot::audio::Silence::quiet(Duration::from_secs(3));
        let period = Duration::from_millis(500);
        let quiet = [0i16; 64];
        for _ in 0..10 {
            assert!(
                !s.hear(&quiet, period),
                "silence claimed the device at boot"
            );
        }
        assert!(
            s.hear(&[0, 0, 3, 0], period),
            "the first sound did not claim the device"
        );
    }
}

#[test]
fn a_released_device_keeps_audio_time() {
    {
        let span = Duration::from_secs_f64(512.0 / OUTPUT_HZ as f64);
        let mut pace = slot::audio::Pacer::new(span);
        let start = Instant::now();
        let mut now = start;
        let periods = 1_000u32;
        for _ in 0..periods {
            now += Duration::from_micros(200);
            now += pace.wait(now) + Duration::from_micros(500);
        }
        let drift = (now - start).abs_diff(span * periods);
        assert!(
            drift < span,
            "{periods} periods took {drift:?} longer than the audio they drained"
        );
    }
    {
        let span = Duration::from_millis(10);
        let mut pace = slot::audio::Pacer::new(span);
        let start = Instant::now();
        assert_eq!(pace.wait(start), span);
        assert_eq!(
            pace.wait(start + span * 2),
            Duration::ZERO,
            "a short lag was not caught up"
        );
        assert_eq!(
            pace.wait(start + Duration::from_secs(2)),
            span,
            "a stall was paid back by draining without sleeping"
        );
    }
    {
        let span = Duration::from_millis(10);
        let mut pace = slot::audio::Pacer::new(span);
        let start = Instant::now();
        pace.wait(start);
        pace.reset();
        assert_eq!(pace.wait(start + span * 3), span);
    }
}

struct ClosingSink {
    ring: std::sync::Arc<Ring>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl AudioSink for ClosingSink {
    fn open(&mut self, sample_rate: u32) -> Result<(), slot::audio::AudioError> {
        self.ring.reopen(sample_rate);
        Ok(())
    }

    fn ring(&self) -> std::sync::Arc<Ring> {
        self.ring.clone()
    }

    fn close(&mut self) {
        self.closed
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

struct PowerCut(slot_power::SimPlatform);

impl slot_power::Platform for PowerCut {
    fn set_backlight(&mut self, step: u8) {
        self.0.set_backlight(step);
    }

    fn battery(&self) -> Option<slot_power::Battery> {
        self.0.battery()
    }

    fn charge(&self) -> slot_power::Charge {
        self.0.charge()
    }

    fn set_led(&mut self, state: slot_power::LedState) {
        self.0.set_led(state);
    }

    fn poweroff(&mut self) -> ! {
        panic!("power cut")
    }

    fn restart(&mut self) -> ! {
        panic!("restarted")
    }

    fn root(&self) -> &std::path::Path {
        self.0.root()
    }

    fn now(&self) -> i64 {
        self.0.now()
    }

    fn set_clock(&mut self, secs: i64) {
        self.0.set_clock(secs);
    }

    fn set_rumble(&mut self, strength: u16) {
        self.0.set_rumble(strength);
    }
}

#[test]
fn the_speaker_is_let_go_before_the_power_is_cut() {
    type Cut = fn(&mut slot::frontend::Frontend);
    let cuts: [(&str, Cut); 2] = [
        ("power off", |f| f.poweroff()),
        ("restart", |f| f.restart()),
    ];
    for (what, cut) in cuts {
        let d = tempfile::tempdir().unwrap();
        let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let sink = ClosingSink {
            ring: std::sync::Arc::new(Ring::new(ring_capacity(OUTPUT_HZ))),
            closed: closed.clone(),
        };
        let mut f = slot::frontend::Frontend::boot_with(
            Box::new(PowerCut(slot_power::SimPlatform::at(
                d.path().to_path_buf(),
            ))),
            Box::new(sink),
        );
        let reached = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cut(&mut f)));
        assert!(reached.is_err(), "{what} never reached the platform");
        assert!(
            closed.load(std::sync::atomic::Ordering::Relaxed),
            "{what}: the audio device was still open when the power was cut, which pops the RG SP's speaker (#142)"
        );
    }
}
