mod common;

use common::{app_booting_at, tmp_root_with_carts, Clock, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot_store::{write_slot_state, SlotState};
use slot_ui::QuickRow;
use tempfile::TempDir;

fn on_carousel_with(state: SlotState) -> (TempDir, App, Clock) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..state
        },
    )
    .expect("write slot.state");
    let (a, clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(
        matches!(a.phase(), Phase::Shelf),
        "not on the carousel: {:?}",
        a.phase()
    );
    (d, a, clock)
}

fn on_carousel() -> (TempDir, App, Clock) {
    on_carousel_with(SlotState::default())
}

#[test]
fn the_network_row_waits_for_wlan0() {
    let (d, mut a, _) = on_carousel();
    let wlan0 = d.path().join("net/wlan0");
    a.set_wifi_probe(wlan0.clone());
    a.tick_ms(a.now() + 1);
    assert!(a.hidden_rows().contains(&QuickRow::Network));
    std::fs::create_dir_all(&wlan0).unwrap();
    a.tick_ms(a.now() + 1100);
    assert!(!a.hidden_rows().contains(&QuickRow::Network));
    std::fs::remove_dir(&wlan0).unwrap();
    a.tick_ms(a.now() + 1100);
    assert!(!a.hidden_rows().contains(&QuickRow::Network));
}
