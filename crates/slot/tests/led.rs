mod common;

use std::sync::atomic::Ordering;

use common::{app_playing_with_charge, tmp_root_with_carts};

#[test]
fn the_slow_tick_actually_runs_the_power_off_policy_on_what_it_reads() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let (mut a, charge, percent) = app_playing_with_charge(d.path(), "Emerald");
    charge.store(1, Ordering::Relaxed);
    percent.store(3, Ordering::Relaxed);
    a.tick_ms(10_000);
    assert!(
        a.powering_off(),
        "the slow tick read a critical battery but never ran the power-off policy on it"
    );
}
