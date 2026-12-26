mod common;

use std::time::{Duration, Instant};

use common::core_lock;
use slot::app::Phase;
use slot::core::apply_core_options;
use slot::session::Session;
use slot_input::{Btn, RawEvent};
use slot_retro::{ButtonMask, LibretroCore, RetroCore};
use slot_store::{Core, Platform};

#[test]
fn a_cart_the_real_core_refuses_comes_back_out_of_the_slot() {
    let _g = core_lock();
    let Some(dylib) = common::vendored_core() else {
        return;
    };
    std::env::set_var("SLOT_CORE", dylib);
    let d = common::tmp_root_with_carts(&["Broken"]);
    common::clocked(d.path());
    let mut s = Session::boot(d.path().to_path_buf());
    s.feed([RawEvent::Down(Btn::A)], 16);
    s.update(1.0 / 60.0);
    assert!(matches!(s.app().phase(), Phase::Inserting { .. }));

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut now = 16;
    while !matches!(s.app().phase(), Phase::Shelf) {
        assert!(
            Instant::now() < deadline,
            "the refused cart never came back out"
        );
        now += 16;
        s.feed([], now);
        s.update(1.0 / 60.0);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn formatting_presses(frame: u32) -> ButtonMask {
    ButtonMask(match (frame / 15) % 4 {
        0 if frame > 120 => ButtonMask::START,
        2 if frame > 120 => ButtonMask::A,
        _ => 0,
    })
}

#[test]
fn on_mgba_loading_a_state_while_the_game_writes_its_second_flash_bank_keeps_the_save_whole() {
    let _g = core_lock();
    let rom = common::repo_root().join(
        "sdcard/Games/GBA/Super Mario Advance 4 - Super Mario Bros. 3 (USA, Australia) (Rev 1).gba",
    );
    let Some(dylib) = common::vendored_core().filter(|_| rom.exists()) else {
        eprintln!("no vendored mGBA core or no Super Mario Advance 4 under sdcard/Games, skipping");
        return;
    };
    let save_after_formatting = |reload: bool| {
        let mut core =
            LibretroCore::open(&dylib).expect("vendored core is present but would not open");
        apply_core_options(
            &mut core,
            Core::Mgba,
            Platform::Gba,
            "auto",
            false,
            false,
            None,
        );
        core.load(&rom).expect("mGBA refused the rom");
        for frame in 0..900 {
            core.run_frame(formatting_presses(frame));
            let _ = core.take_audio();
            if reload {
                let state = core.serialize().expect("mGBA would not save");
                core.unserialize(&state)
                    .expect("mGBA would not load its own state");
            }
        }
        core.save_ram().expect("mGBA gave no save")
    };
    let played = save_after_formatting(false);
    assert!(
        played[..8] == *b"SMA4MWE0",
        "the game never formatted its save, so this test proves nothing"
    );
    let reloaded = save_after_formatting(true);
    let wrong = reloaded.iter().zip(&played).filter(|(a, b)| a != b).count();
    assert_eq!(
        wrong, 0,
        "loading a state on every frame of the format left {wrong} bytes of the save different \
         from playing straight through"
    );
}
