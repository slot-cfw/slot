mod common;

use common::{app_in_switcher, tmp_root_with_carts};
use slot::app::Phase;
use slot_input::{Action, Btn};
use slot_store::{Core, Platform, StateRing};

fn delete(a: &mut slot::app::App) {
    a.apply(Action::GbaDown(Btn::Y));
    assert!(a.delete_prompt(), "Y did not ask first");
    a.apply(Action::GbaDown(Btn::X));
    assert!(!a.delete_prompt(), "X did not close the prompt");
}

#[test]
fn y_asks_first_and_only_x_deletes() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    r.push(&[0u8; 64], b"png", "2026-08-09_00-00-00").unwrap();
    let mut a = app_in_switcher(d.path(), "Emerald");
    a.apply(Action::GbaDown(Btn::Y));
    assert!(a.delete_prompt());
    for btn in [Btn::A, Btn::Y, Btn::Left, Btn::Right, Btn::Start] {
        a.apply(Action::GbaDown(btn));
        assert!(a.delete_prompt(), "{btn:?} closed the prompt");
        assert_eq!(r.list().unwrap().len(), 1, "{btn:?} deleted the state");
    }
    a.apply(Action::GbaDown(Btn::B));
    assert!(!a.delete_prompt(), "B did not back out");
    assert_eq!(r.list().unwrap().len(), 1, "backing out deleted the state");
    assert!(
        matches!(a.phase(), Phase::Polaroids { .. }),
        "B left the switcher too"
    );
    delete(&mut a);
    assert!(r.list().unwrap().is_empty(), "X did not delete");
}

#[test]
fn y_deletes_the_selected_state_and_nothing_else() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let r = StateRing::new(d.path(), Platform::Gba, Core::Mgba, "Emerald");
    for i in 0..3 {
        r.push(&[i as u8; 64], b"png", &format!("2026-08-09_00-00-{i:02}"))
            .unwrap();
    }
    let mut a = app_in_switcher(d.path(), "Emerald");
    a.apply(Action::ShelfRight);
    delete(&mut a);
    let left = r.list().unwrap();
    assert_eq!(left.len(), 2, "delete removed the wrong number of states");
    assert!(
        !left.iter().any(|e| e.stamp == "2026-08-09_00-00-01"),
        "the wrong one went"
    );
}
