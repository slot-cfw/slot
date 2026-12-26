mod common;

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::{write_slot_state, SlotState};
use tempfile::TempDir;

fn on_shelf() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    std::fs::write(d.path().join("Config/wifi.conf"), b"network={}\n").unwrap();
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf));
    common::connect(&mut a);
    (d, a)
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

mod radio {
    use super::*;
    use slot::art::jobs::{ArtEvent, ArtJob, ArtJobs, StudioArt};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Log {
        asked: Vec<ArtJob>,
        events: VecDeque<ArtEvent>,
    }

    #[derive(Clone, Default)]
    struct FakeArt(Arc<Mutex<Log>>);

    impl ArtJobs for FakeArt {
        fn ask(&mut self, job: ArtJob) {
            self.0.lock().unwrap().asked.push(job);
        }

        fn take(&mut self) -> Option<ArtEvent> {
            self.0.lock().unwrap().events.pop_front()
        }
    }

    #[test]
    fn the_studio_waits_for_its_own_save() {
        let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
        write_slot_state(
            d.path(),
            &SlotState {
                clock_set: true,
                ..SlotState::default()
            },
        )
        .unwrap();
        std::fs::write(d.path().join("Config/wifi.conf"), b"network={}\n").unwrap();
        let (mut first, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
        common::connect(&mut first);
        first.set_art_jobs(Box::new(FakeArt::default()));
        first.apply(Action::SelectTap);
        let cart = first.studio().unwrap().cart.clone();
        let logo = slot_ui::house_label::Label::from_png(
            &{
                let mut out = Vec::new();
                let mut enc = png::Encoder::new(&mut out, 8, 4);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                enc.write_header()
                    .unwrap()
                    .write_image_data(&[255; 8 * 4 * 4])
                    .unwrap();
                out
            },
            [60, 20, 90],
            slot_store::Platform::Gba,
            None,
        )
        .unwrap()
        .png();
        let label = slot::art::make::label_path(d.path(), &cart);
        std::fs::create_dir_all(label.parent().unwrap()).unwrap();
        std::fs::write(&label, logo).unwrap();
        let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
        let art = FakeArt::default();
        a.set_art_jobs(Box::new(art.clone()));
        a.apply(Action::SelectTap);
        art.0
            .lock()
            .unwrap()
            .events
            .push_back(ArtEvent::StudioArt(StudioArt {
                stem: cart.stem.clone(),
                wheel: Some("w.png".into()),
                ..StudioArt::default()
            }));
        a.tick_ms(a.now() + 400);
        assert!(a
            .studio()
            .unwrap()
            .rows()
            .contains(&slot::studio::Row::LabelColor));
        while a.studio().unwrap().row() != Some(slot::studio::Row::LabelColor) {
            press(&mut a, Btn::Down);
        }
        press(&mut a, Btn::A);
        press(&mut a, Btn::Down);
        press(&mut a, Btn::B);
        assert!(a.studio().unwrap().recolored());
        a.close_studio();
        a.apply(Action::SelectTap);
        assert!(a.studio().is_none(), "opened over an unfinished save");
        art.0
            .lock()
            .unwrap()
            .events
            .push_back(ArtEvent::StudioSaved(cart.stem.clone()));
        a.tick_ms(a.now() + 1);
        a.apply(Action::SelectTap);
        assert!(a.studio().is_some());
    }
}

mod reopening {
    use super::*;
    use slot::art::jobs::{ArtEvent, ArtJob, ArtJobs, StudioArt};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<VecDeque<ArtEvent>>>);

    impl ArtJobs for Fake {
        fn ask(&mut self, _job: ArtJob) {}

        fn take(&mut self) -> Option<ArtEvent> {
            self.0.lock().unwrap().pop_front()
        }
    }

    fn art() -> ArtEvent {
        ArtEvent::StudioArt(StudioArt {
            stem: "Emerald".into(),
            real: Some("old-real.png".into()),
            ..StudioArt::default()
        })
    }

    #[test]
    fn a_late_fetch_does_not_land_in_the_next_visit() {
        let (_d, mut a) = on_shelf();
        let jobs = Fake::default();
        a.set_art_jobs(Box::new(jobs.clone()));
        a.apply(Action::SelectTap);
        press(&mut a, Btn::B);
        a.tick_ms(a.now() + 400);
        a.apply(Action::SelectTap);
        jobs.0.lock().unwrap().push_back(art());
        a.tick_ms(a.now() + 1);
        assert!(!a.studio().unwrap().art_ready());
        jobs.0.lock().unwrap().push_back(art());
        a.tick_ms(a.now() + 1);
        assert!(a.studio().unwrap().art_ready());
    }
}

#[test]
fn holding_a_on_the_shelf_does_not_launch_behind_the_studio() {
    let (_d, mut a) = on_shelf();
    a.apply(Action::GbaDown(Btn::A));
    a.apply(Action::SelectTap);
    assert!(a.studio().is_some());
    a.apply(Action::GbaUp(Btn::A));
    let t = a.now();
    a.tick_ms(t + 800);
    assert!(
        a.seated_cart().is_none(),
        "a game started behind the studio"
    );
}

#[test]
fn powering_off_keeps_studio_edits() {
    let (d, mut a) = on_shelf();
    a.apply(Action::SelectTap);
    press(&mut a, Btn::Down);
    press(&mut a, Btn::Down);
    press(&mut a, Btn::Right);
    a.apply(Action::PowerHold);
    let text = std::fs::read_to_string(d.path().join("Labels/cart_shell.txt")).unwrap_or_default();
    assert!(text.contains("Emerald"), "{text:?}");
}
