mod common;

use common::{app_playing_in, boot, tmp_root_with_carts, StubSnapshot};
use slot::app::Phase;
use slot::persist::eject;
use slot_input::Action;
use slot_store::{read_slot_state, write_slot_state, Core, Platform, SlotState, StateRing};

fn seated(cart: &str) -> SlotState {
    SlotState {
        cart: Some(cart.into()),
        clock_set: true,
        ..Default::default()
    }
}

#[test]
fn eject_clears_the_slot_only_after_the_state_is_durable() {
    let d = tmp_root_with_carts(&["Emerald"]);
    write_slot_state(
        d.path(),
        &SlotState {
            cart: Some("Emerald".into()),
            ..Default::default()
        },
    )
    .unwrap();
    eject(
        d.path(),
        Platform::Gba,
        Core::Mgba,
        "Emerald",
        Some(&[9u8; 1024]),
        Some(b"savdata"),
        &read_slot_state(d.path()),
    )
    .unwrap();
    assert_eq!(read_slot_state(d.path()).cart, None);
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    assert_eq!(r.read_resume().unwrap().unwrap().len(), 1024);
    assert_eq!(
        std::fs::read(d.path().join("Saves/GBA/Emerald.sav")).unwrap(),
        b"savdata"
    );
    assert!(
        r.list().unwrap().is_empty(),
        "eject must not create a polaroid"
    );
}

#[test]
fn a_resume_that_cannot_be_written_leaves_the_cart_in_the_slot() {
    let d = tmp_root_with_carts(&["Emerald"]);
    write_slot_state(d.path(), &seated("Emerald")).unwrap();
    std::fs::create_dir_all(d.path().join("States/GBA")).unwrap();
    std::fs::write(d.path().join("States/GBA/mgba"), b"in the way").unwrap();
    assert!(eject(
        d.path(),
        Platform::Gba,
        Core::Mgba,
        "Emerald",
        Some(&[9u8; 1024]),
        None,
        &read_slot_state(d.path()),
    )
    .is_err());
    assert_eq!(read_slot_state(d.path()).cart, Some("Emerald".into()));
}

#[test]
fn ejecting_a_playing_cart_is_durable_before_the_cart_is_out() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.apply(Action::Eject);
    assert!(matches!(a.phase(), Phase::Ejecting { .. }));
    for _ in 0..600 {
        if !matches!(a.phase(), Phase::Ejecting { .. }) {
            break;
        }
        a.update(1.0 / 60.0);
    }
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    a.settle_saves();
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    assert_eq!(
        r.read_resume().unwrap().expect("nothing was flushed").len(),
        1024
    );
    assert_eq!(read_slot_state(d.path()).cart, None);
}

#[test]
fn a_refused_cart_writes_no_resume() {
    let d = tmp_root_with_carts(&["Emerald"]);
    write_slot_state(d.path(), &seated("Emerald")).unwrap();
    let mut a = boot(d.path());
    a.set_snapshot(StubSnapshot::boxed());
    a.on_core_failed();
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    assert!(
        StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald")
            .read_resume()
            .unwrap()
            .is_none()
    );
    assert_eq!(read_slot_state(d.path()).cart, None);
}

#[test]
fn an_eject_the_card_refuses_puts_up_a_banner() {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    let states = d.path().join("States");
    let _ = std::fs::remove_dir_all(&states);
    std::fs::write(&states, b"").unwrap();
    a.apply(Action::Eject);
    a.settle_saves();
    a.tick_ms(10);
    assert!(a.card_alarm(), "a refused eject raised no alarm");
}
