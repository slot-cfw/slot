mod common;

use std::path::{Path, PathBuf};

use slot_retro::{ButtonMask, LibretroCore, RetroCore};

fn vendored() -> Option<PathBuf> {
    let dylib = common::vendored_core();
    if dylib.is_none() {
        eprintln!("no vendored mGBA core on this host, skipping");
    }
    dylib
}

fn rom(name: &str, bytes: Vec<u8>) -> PathBuf {
    let p = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&p, bytes).expect("write rom");
    p
}

fn keys_rom() -> Vec<u8> {
    let mut rom = common::gba_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(5, 0xe2805c01);
    set(9, 0xe1d533b0);
    rom
}

fn transfer_rom() -> Vec<u8> {
    let mut rom = common::gba_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(5, 0xea000008);
    set(9, 0xea00000b);
    set(15, 0xe2805c01);
    set(16, 0xe3a06000);
    set(17, 0xe1c563b4);
    set(18, 0xe3a06a02);
    set(19, 0xe1c562b8);
    set(20, 0xe3866080);
    set(21, 0xeaffffef);
    set(22, 0xe1c562b8);
    set(23, 0xe1d533b0);
    set(24, 0xeafffff0);
    rom
}

fn dma_rom() -> Vec<u8> {
    let mut rom = common::gba_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(5, 0xea000008);
    set(9, 0xe1d533b0);
    set(15, 0xe2805c01);
    set(16, 0xe3a06408);
    set(17, 0xe58060d4);
    set(18, 0xe3a06402);
    set(19, 0xe58060d8);
    set(20, 0xe3a06484);
    set(21, 0xe58060dc);
    set(22, 0xeaffffee);
    rom
}

fn multiplayer_rom() -> Vec<u8> {
    let mut rom = common::gba_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(5, 0xea000008);
    set(9, 0xea00000a);
    set(15, 0xe2805c01);
    set(16, 0xe3a06000);
    set(17, 0xe1c563b4);
    set(18, 0xe3a06a02);
    set(19, 0xe1c562b8);
    set(20, 0xeafffff0);
    set(21, 0xe1d532b8);
    set(22, 0xe1c230b2);
    set(23, 0xe1d532b0);
    set(24, 0xe1c230b4);
    set(25, 0xe1d532b2);
    set(26, 0xe1c230b6);
    set(27, 0xe1c562b8);
    set(28, 0xe1d532b8);
    set(29, 0xe2033030);
    set(30, 0xe3833a01);
    set(31, 0xe1c532ba);
    set(32, 0xe3863080);
    set(33, 0xe1c532b8);
    set(34, 0xeaffffe7);
    rom
}

fn probe_rom() -> Vec<u8> {
    let mut rom = transfer_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(7, 0xe354008c);
    set(12, 0xe354008c);
    set(22, 0xe1d543b0);
    set(23, 0xe3140001);
    set(24, 0x01c562ba);
    set(25, 0xe1d532b2);
    set(26, 0xe1c562b8);
    set(27, 0xeaffffed);
    rom
}

fn dma_a_rom() -> Vec<u8> {
    let mut rom = dma_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(10, 0xea00000b);
    set(21, 0xeaffffef);
    set(23, 0xe3130001);
    set(24, 0x058060dc);
    set(25, 0xe1c230b0);
    set(26, 0xeaffffef);
    rom
}

fn normal_rom() -> Vec<u8> {
    let mut rom = common::gba_rom();
    let mut set = |index: usize, word: u32| {
        let o = 0xc0 + index * 4;
        rom[o..o + 4].copy_from_slice(&word.to_le_bytes());
    };
    set(5, 0xea000008);
    set(9, 0xea00000b);
    set(15, 0xe2805c01);
    set(16, 0xe3a06000);
    set(17, 0xe1c563b4);
    set(18, 0xe1c562b8);
    set(19, 0xe3a06001);
    set(20, 0xeafffff0);
    set(22, 0xe1c562ba);
    set(23, 0xe1d533b0);
    set(24, 0xeafffff0);
    rom
}

fn painted(picture: &[u8], x: usize) -> u16 {
    let pixel = &picture[x * 4..x * 4 + 4];
    u16::from(pixel[2] >> 3) | u16::from(pixel[1] >> 3) << 5 | u16::from(pixel[0] >> 3) << 10
}

#[test]
fn a_pair_restored_in_multiplayer_mode_talks_from_the_first_transfer() {
    let _g = common::core_lock();
    let Some(dylib) = vendored() else { return };
    let rom = rom("mgba-link-multiplayer.gba", multiplayer_rom());

    let alone = single_state(&dylib, &rom, 20);
    let mut pair = link_core(&dylib, 0);
    pair.load(&rom).expect("link mode refused the rom");
    for _ in 0..30 {
        pair.run_frame_linked(ButtonMask::default(), ButtonMask::default());
    }
    let transferring = pair.serialize().expect("no link state");
    drop(pair);

    let mut deaf = Vec::new();
    for (what, container) in [
        ("two one-GBA states", slk1([&alone, &alone])),
        ("a link state of a pair that was transferring", transferring),
    ] {
        let pictures = linked_pictures(&dylib, &rom, Some(&container), 10, |_| {
            ButtonMask::default()
        });
        for (player, frames) in pictures.iter().enumerate() {
            let heard = frames.iter().enumerate().skip(1).find_map(|(frame, picture)| {
                let (siocnt, from_0, from_1) =
                    (painted(picture, 1), painted(picture, 2), painted(picture, 3));
                (siocnt & 0x0008 == 0 || from_0 != 0x1000 || from_1 != 0x1010).then(|| {
                    format!(
                        "{what}: player {player}'s GBA, first on frame {frame}: SIOCNT {siocnt:04x}, \
                         SIOMULTI0 {from_0:04x}, SIOMULTI1 {from_1:04x}"
                    )
                })
            });
            deaf.extend(heard);
        }
    }
    assert!(
        deaf.is_empty(),
        "a pair restored in multiplayer mode was not ready or did not hear each other: {deaf:#?}"
    );
}

fn single_core(dylib: &Path) -> LibretroCore {
    LibretroCore::open(dylib).expect("vendored core is present but would not open")
}

fn link_core(dylib: &Path, player: u8) -> LibretroCore {
    let mut core = single_core(dylib);
    core.set_option("mgba_link", "on");
    core.set_option("mgba_link_player", &player.to_string());
    core
}

fn slk1(states: [&[u8]; 2]) -> Vec<u8> {
    let mut out = b"SLK1".to_vec();
    for state in states {
        out.extend_from_slice(&(state.len() as u32).to_le_bytes());
        out.extend_from_slice(state);
    }
    out
}

fn split_slk1(container: &[u8]) -> [Vec<u8>; 2] {
    assert_eq!(
        &container[..4],
        b"SLK1",
        "not a link state. A vendored core built before link mode ignores the option: run `task core`"
    );
    let mut rest = &container[4..];
    let mut take = || {
        let len = u32::from_le_bytes(rest[..4].try_into().unwrap()) as usize;
        let state = rest[4..4 + len].to_vec();
        rest = &rest[4 + len..];
        state
    };
    let states = [take(), take()];
    assert!(
        rest.is_empty(),
        "{} bytes after player 1's state",
        rest.len()
    );
    states
}

#[test]
fn link_mode_refuses_anything_but_a_whole_link_state() {
    let _g = common::core_lock();
    let Some(dylib) = vendored() else { return };
    let rom = rom("mgba-link-malformed.gba", common::gba_rom());

    let mut core = link_core(&dylib, 0);
    core.load(&rom).expect("link mode refused the rom");
    core.run_frame_linked(ButtonMask::default(), ButtonMask::default());
    let good = core.serialize().expect("no link state");
    let [player_0, _] = split_slk1(&good);

    let mut wrong_magic = good.clone();
    wrong_magic[3] = b'2';
    let mut long_length = good.clone();
    long_length[4..8].copy_from_slice(&(good.len() as u32).to_le_bytes());
    let mut trailing = good.clone();
    trailing.push(0);
    let empty = slk1([&[], &[]]);
    let short = slk1([&player_0, &player_0[..100]]);

    for (what, bytes) in [
        ("a one-GBA state", player_0.as_slice()),
        ("a different magic", wrong_magic.as_slice()),
        ("a length past the end", long_length.as_slice()),
        ("bytes after player 1", trailing.as_slice()),
        ("the magic alone", b"SLK1".as_slice()),
        ("player 1 missing", &good[..8 + player_0.len()]),
        ("two empty states", empty.as_slice()),
        ("a player 1 state too short to be one", short.as_slice()),
    ] {
        assert!(core.unserialize(bytes).is_err(), "link mode took {what}");
    }
    core.unserialize(&good)
        .expect("link mode refused its own link state");
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn script(frame: usize) -> (ButtonMask, ButtonMask) {
    let p0 = if frame.is_multiple_of(3) {
        ButtonMask::A
    } else {
        ButtonMask::RIGHT
    };
    let p1 = if frame % 5 < 2 {
        ButtonMask::B | ButtonMask::L
    } else {
        0
    };
    (ButtonMask(p0), ButtonMask(p1))
}

#[test]
fn both_players_devices_compute_the_same_machines() {
    let _g = common::core_lock();
    let Some(dylib) = vendored() else { return };
    let rom = rom("mgba-link-lockstep.gba", keys_rom());

    let mut single = single_core(&dylib);
    single.load(&rom).expect("load");
    let mut starts = Vec::new();
    for frames in [20, 45] {
        for _ in 0..frames {
            single.run_frame(ButtonMask::default());
        }
        starts.push(single.serialize().expect("no state"));
    }
    drop(single);
    let container = slk1([&starts[0], &starts[1]]);

    let mut hashes = Vec::new();
    for player in [0u8, 1, 0] {
        let mut core = link_core(&dylib, player);
        core.load(&rom).expect("link mode refused the rom");
        core.unserialize(&container)
            .expect("link mode refused the link state");
        for frame in 0..600 {
            let (p0, p1) = script(frame);
            core.run_frame_linked(p0, p1);
        }
        hashes.push(fnv1a(&core.serialize().expect("no link state")));
    }
    assert_eq!(
        hashes[0], hashes[2],
        "the same device computed two different machines"
    );
    assert_eq!(
        hashes[0], hashes[1],
        "player 0's and player 1's devices computed different machines"
    );
}

fn shared_script(frame: usize) -> ButtonMask {
    let mut keys = 0;
    if (10..40).contains(&frame) {
        keys |= ButtonMask::A;
    }
    if (50..53).contains(&frame) || frame == 70 {
        keys |= ButtonMask::B;
    }
    if (80..120).contains(&frame) && frame % 7 < 3 {
        keys |= ButtonMask::RIGHT;
    }
    ButtonMask(keys)
}

fn dma_script(frame: usize) -> ButtonMask {
    let mut keys = 0;
    if frame == 3 {
        keys |= ButtonMask::A;
    }
    if (60..63).contains(&frame) || frame == 70 {
        keys |= ButtonMask::RIGHT;
    }
    if (80..84).contains(&frame) {
        keys |= ButtonMask::B;
    }
    ButtonMask(keys)
}

fn linked_pictures(
    dylib: &Path,
    rom: &Path,
    container: Option<&[u8]>,
    frames: usize,
    buttons: fn(usize) -> ButtonMask,
) -> [Vec<Vec<u8>>; 2] {
    [0u8, 1].map(|player| {
        let mut core = link_core(dylib, player);
        core.load(rom).expect("link mode refused the rom");
        if let Some(container) = container {
            core.unserialize(container)
                .expect("link mode refused the link state");
        }
        (0..frames)
            .map(|frame| {
                let keys = buttons(frame);
                core.run_frame_linked(keys, keys);
                core.video_xrgb8888().to_vec()
            })
            .collect()
    })
}

fn differing_frames(pictures: &[Vec<Vec<u8>>; 2]) -> Vec<usize> {
    (0..pictures[0].len())
        .filter(|&frame| pictures[0][frame] != pictures[1][frame])
        .collect()
}

fn single_state(dylib: &Path, rom: &Path, frames: usize) -> Vec<u8> {
    let mut single = single_core(dylib);
    single.load(rom).expect("load");
    for _ in 0..frames {
        single.run_frame(ButtonMask::default());
    }
    single.serialize().expect("no state")
}

type Start = (
    &'static str,
    PathBuf,
    Option<Vec<u8>>,
    fn(usize) -> ButtonMask,
);

fn every_start(dylib: &Path) -> Vec<Start> {
    let transfers = rom("mgba-link-starts.gba", transfer_rom());
    let blocked = rom("mgba-link-starts-dma.gba", dma_rom());
    let blocked_late = rom("mgba-link-starts-dma-a.gba", dma_a_rom());
    let normal = rom("mgba-link-starts-normal.gba", normal_rom());
    let end = single_state(dylib, &transfers, 20);
    let reset = single_state(dylib, &transfers, 0);
    let normal_end = single_state(dylib, &normal, 20);
    vec![
        ("a fresh load", transfers.clone(), None, shared_script),
        (
            "[end, end]",
            transfers.clone(),
            Some(slk1([&end, &end])),
            shared_script,
        ),
        (
            "[end, reset]",
            transfers.clone(),
            Some(slk1([&end, &reset])),
            shared_script,
        ),
        (
            "[reset, end]",
            transfers.clone(),
            Some(slk1([&reset, &end])),
            shared_script,
        ),
        (
            "[reset, reset]",
            transfers,
            Some(slk1([&reset, &reset])),
            shared_script,
        ),
        (
            "a fresh load blocked by a DMA",
            blocked,
            None,
            shared_script,
        ),
        (
            "a DMA started mid-session, on frame 3",
            blocked_late,
            None,
            dma_script,
        ),
        (
            "[end, end] in normal serial mode",
            normal,
            Some(slk1([&normal_end, &normal_end])),
            shared_script,
        ),
    ]
}

#[test]
fn every_start_gives_both_gbas_the_same_buttons_on_the_same_frame() {
    let _g = common::core_lock();
    let Some(dylib) = vendored() else { return };

    let mut late = Vec::new();
    for (what, rom, container, buttons) in every_start(&dylib) {
        let pictures = linked_pictures(&dylib, &rom, container.as_deref(), 120, buttons);
        let differing = differing_frames(&pictures);
        if !differing.is_empty() {
            late.push(format!("{what}: frames {differing:?}"));
        }
    }
    assert!(
        late.is_empty(),
        "two GBAs given the same buttons painted different buttons: {late:#?}"
    );
}

#[test]
fn a_restore_does_not_depend_on_what_the_cores_ran_before_it() {
    let _g = common::core_lock();
    let Some(dylib) = vendored() else { return };
    let rom = rom("mgba-link-probe.gba", probe_rom());

    let alone = single_state(&dylib, &rom, 20);
    let container = slk1([&alone, &alone]);

    let mut seen = Vec::new();
    for player in [0u8, 1] {
        for ran_first in [false, true] {
            let mut core = link_core(&dylib, player);
            core.load(&rom).expect("link mode refused the rom");
            if ran_first {
                let a = ButtonMask(ButtonMask::A);
                for _ in 0..30 {
                    core.run_frame_linked(a, a);
                }
            }
            core.unserialize(&container)
                .expect("link mode refused the link state");
            let at_restore = fnv1a(&core.serialize().expect("no link state"));
            for _ in 0..10 {
                core.run_frame_linked(ButtonMask::default(), ButtonMask::default());
            }
            let ten_frames_on = fnv1a(&core.serialize().expect("no link state"));
            let cores = if ran_first {
                "cores that ran 30 linked frames first"
            } else {
                "freshly loaded cores"
            };
            seen.push((
                format!("player {player}'s device, {cores}"),
                at_restore,
                ten_frames_on,
            ));
        }
    }

    let (_, want_at_restore, want_ten_on) = &seen[0];
    let differing: Vec<String> = seen
        .iter()
        .filter(|(_, at_restore, ten_on)| at_restore != want_at_restore || ten_on != want_ten_on)
        .map(|(what, at_restore, ten_on)| {
            format!("{what}: {at_restore:016x} at the restore, {ten_on:016x} ten frames on")
        })
        .collect();
    assert!(
        differing.is_empty(),
        "the same link state computed different machines depending on what the cores ran before \
         it. Wanted {want_at_restore:016x} then {want_ten_on:016x}, as {} gave: {differing:#?}",
        seen[0].0
    );
}

fn ready(emu: &slot::emu::EmuHandle) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while emu.state() == slot::emu::CoreState::Loading {
        assert!(
            std::time::Instant::now() < deadline,
            "the core never settled"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(emu.state(), slot::emu::CoreState::Ready);
}

#[test]
fn a_solo_state_survives_linking_and_leaving() {
    (|| {
        use slot::audio::AudioSink;
        use slot::persist::Snapshot;
        let _g = common::core_lock();
        let Some(dylib) = vendored() else { return };
        let rom = rom("mgba-link-resume.gba", common::gba_rom());
        let one = single_state(&dylib, &rom, 30);

        let emu = slot::emu::EmuHandle::spawn_linked(
            Box::new(link_core(&dylib, 0)),
            rom,
            slot::audio::StubSink::new().ring(),
            None,
            Some(one),
            0,
        );
        ready(&emu);
        assert!(
            emu.snapshot().resume_trusted(),
            "link mode refused the one-GBA resume"
        );
    })();
    (|| {
        use slot::audio::AudioSink;
        use slot::persist::Snapshot;
        let _g = common::core_lock();
        let Some(dylib) = vendored() else { return };
        let rom = rom("mgba-link-leave.gba", common::gba_rom());

        let emu = slot::emu::EmuHandle::spawn_linked(
            Box::new(link_core(&dylib, 1)),
            rom.clone(),
            slot::audio::StubSink::new().ring(),
            None,
            None,
            1,
        );
        ready(&emu);
        let state = emu.snapshot().state().expect("no state");
        drop(emu);
        assert_ne!(&state[..4], b"SLK1");

        let mut single = single_core(&dylib);
        single.load(&rom).expect("load");
        single
            .unserialize(&state)
            .expect("a single GBA refused the link-mode worker's state");
    })();
}
