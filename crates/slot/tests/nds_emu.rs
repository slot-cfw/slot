use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use slot::audio::{AudioSink, StubSink};
use slot::emu::{CoreState, EmuHandle, Speed};
use slot_retro::{AvInfo, ButtonMask, CoreError, MockCore, RetroCore};

fn wait_for(cond: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

fn spawn(core: Box<dyn RetroCore>) -> EmuHandle {
    let mut sink = StubSink::new();
    sink.open(32_768).expect("the stub refused to open");
    let drain = sink.clone();
    std::thread::spawn(move || loop {
        drain.device_drain();
        std::thread::sleep(Duration::from_millis(2));
    });
    let emu = EmuHandle::spawn(core, PathBuf::from("mock"), sink.ring(), None, None);
    emu.set_speed(Speed::Normal);
    assert!(wait_for(|| emu.state() == CoreState::Ready));
    emu
}

struct Counted(MockCore, Arc<Mutex<u32>>);

impl RetroCore for Counted {
    fn load(&mut self, rom: &Path) -> Result<(), CoreError> {
        self.0.load(rom)
    }
    fn run_frame(&mut self, input: ButtonMask) {
        let mut n = self.1.lock().unwrap();
        *n += 1;
        let slow = n.is_multiple_of(5);
        drop(n);
        std::thread::sleep(Duration::from_millis(if slow { 40 } else { 2 }));
        self.0.run_frame(input)
    }
    fn video_size(&self) -> (u32, u32) {
        self.0.video_size()
    }
    fn video_xrgb8888(&self) -> &[u8] {
        self.0.video_xrgb8888()
    }
    fn take_audio(&mut self) -> Vec<i16> {
        self.0.take_audio()
    }
    fn serialize(&mut self) -> Result<Vec<u8>, CoreError> {
        self.0.serialize()
    }
    fn unserialize(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.0.unserialize(data)
    }
    fn save_ram(&self) -> Option<Vec<u8>> {
        self.0.save_ram()
    }
    fn load_save_ram(&mut self, data: &[u8]) -> Result<(), CoreError> {
        self.0.load_save_ram(data)
    }
    fn av_info(&self) -> AvInfo {
        self.0.av_info()
    }
}

#[test]
fn a_locked_core_that_falls_behind_runs_every_frame_it_was_ticked_for() {
    let frames = Arc::new(Mutex::new(0u32));
    let emu = spawn(Box::new(Counted(
        MockCore::with_size(256, 384),
        frames.clone(),
    )));
    emu.set_driven(true);
    let present = Duration::from_nanos(16_666_667);
    assert!(wait_for(|| emu.locked()));
    emu.step_ahead(present, Duration::from_millis(100));
    assert!(emu.wait_frame(Duration::from_millis(200)));
    let before = *frames.lock().unwrap();
    let ticks = 60;
    for _ in 0..ticks {
        emu.tick(present);
        std::thread::sleep(Duration::from_millis(16));
    }
    assert!(emu.wait_frame(Duration::from_millis(300)));
    let ran = *frames.lock().unwrap() - before;
    assert!(ran + 1 >= ticks, "{ticks} ticks ran {ran} frames: the ones it fell behind on were dropped, and their sound with them");
}
