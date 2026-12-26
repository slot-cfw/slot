mod common;

use common::{app_playing_with_card_log, tmp_root_with_carts};
use slot::card_log::CARD_LOG_NAME;

fn lock_the_card(root: &std::path::Path) {
    let states = root.join("States");
    let _ = std::fs::remove_dir_all(&states);
    std::fs::write(&states, b"").unwrap();
}

#[test]
fn a_settings_write_that_lands_does_not_hide_a_save_that_failed() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let off_card = tempfile::tempdir().unwrap();
    let log = off_card.path().join(CARD_LOG_NAME);
    let (mut a, _) = app_playing_with_card_log(d.path(), "Emerald", Some(log));
    lock_the_card(d.path());
    a.tick_ms(300_000);
    a.settle_saves();
    a.tick_ms(300_010);
    assert!(a.card_alarm());
    a.apply(slot_input::Action::BrightnessDown);
    a.tick_ms(310_000);
    a.flush_state();
    a.tick_ms(312_100);
    assert!(
        a.card_alarm(),
        "slot.state writing fine cleared the alarm for a save that still is not"
    );
}
