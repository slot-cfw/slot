mod common;

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::App;
use slot_store::{write_slot_state, SlotState};
use tempfile::TempDir;

fn booted(wifi: bool) -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    if wifi {
        std::fs::write(d.path().join("Config/wifi.conf"), b"network={}\n").unwrap();
    }
    let (a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    (d, a)
}

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use slot::art::jobs::{ArtEvent, ArtJob, ArtJobs};
use slot::fetch_art::{FetchArt, SCENE_MS};
use slot::update::UpdateFail;
use slot_input::{Action, Btn};
use slot_store::Platform;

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

impl FakeArt {
    fn asked(&self) -> Vec<ArtJob> {
        self.0.lock().unwrap().asked.clone()
    }

    fn send(&self, a: &mut App, event: ArtEvent) {
        self.0.lock().unwrap().events.push_back(event);
        a.tick_ms(a.now() + 1);
    }
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn advance(a: &mut App, ms: f64) {
    let end = a.now() as f64 + ms;
    while (a.now() as f64) < end {
        a.tick_ms(a.now() + 25);
    }
}

fn landed(stem: &str) -> ArtEvent {
    ArtEvent::Landed {
        stem: stem.into(),
        platform: Platform::Gba,
        path: PathBuf::from(format!("Labels/GBA/{stem}.png")),
    }
}

fn choosing() -> (TempDir, App, FakeArt) {
    let (d, mut a) = booted(true);
    let art = FakeArt::default();
    a.set_art_jobs(Box::new(art.clone()));
    a.open_fetch_art();
    assert!(matches!(a.fetch_art(), Some(FetchArt::Choice { .. })));
    (d, a, art)
}

fn running() -> (TempDir, App, FakeArt) {
    let (d, mut a, art) = choosing();
    press(&mut a, Btn::A);
    (d, a, art)
}

#[test]
fn the_fetch_screen_always_reaches_its_summary() {
    {
        let (_d, mut a, art) = running();
        art.send(&mut a, ArtEvent::Counted(1));
        art.send(&mut a, landed("Ghost"));
        art.send(
            &mut a,
            ArtEvent::Done {
                landed: 1,
                missed: vec![],
            },
        );
        advance(&mut a, 200.0);
        assert!(
            matches!(a.fetch_art(), Some(FetchArt::Summary { .. })),
            "{:?}",
            a.fetch_art()
        );
    }
    {
        let (_d, mut a, art) = running();
        art.send(&mut a, ArtEvent::Counted(1));
        art.send(&mut a, landed("Emerald"));
        press(&mut a, Btn::X);
        a.require_fetch_faces();
        art.send(
            &mut a,
            ArtEvent::Done {
                landed: 1,
                missed: vec![],
            },
        );
        assert!(
            matches!(a.fetch_art(), Some(FetchArt::Running(_))),
            "the summary opened without its cart"
        );
        assert_eq!(a.fetch_wanted()[0].stem, "Emerald");
        assert_eq!(
            a.fetch_art_lines(),
            vec!["Applying Labels".to_string(), "1 of 1".to_string()]
        );
        a.tick_ms(a.now() + 500);
        assert!(matches!(a.fetch_art(), Some(FetchArt::Running(_))));
        a.tick_ms(a.now() + 1500);
        assert!(matches!(a.fetch_art(), Some(FetchArt::Summary { .. })));
    }
    {
        let (_d, mut a, art) = running();
        art.send(&mut a, ArtEvent::Counted(2));
        art.send(&mut a, landed("A"));
        art.send(&mut a, ArtEvent::Failed(UpdateFail::Offline));
        advance(&mut a, SCENE_MS + 100.0);
        match a.fetch_art() {
            Some(FetchArt::Summary { failed, landed, .. }) => {
                assert_eq!(failed, &Some(UpdateFail::Offline));
                assert_eq!(*landed, 1);
            }
            other => panic!("{other:?}"),
        }
    }
    {
        let (_d, mut a, art) = running();
        art.send(&mut a, ArtEvent::Counted(3));
        press(&mut a, Btn::B);
        assert_eq!(art.asked().last(), Some(&ArtJob::Cancel));
        advance(&mut a, 100.0);
        assert!(
            matches!(a.fetch_art(), Some(FetchArt::Running(_))),
            "{:?}",
            a.fetch_art()
        );
        art.send(&mut a, landed("A"));
        art.send(
            &mut a,
            ArtEvent::Done {
                landed: 1,
                missed: vec![],
            },
        );
        advance(&mut a, 100.0);
        match a.fetch_art() {
            Some(FetchArt::Summary { landed, .. }) => assert_eq!(*landed, 1),
            other => panic!("{other:?}"),
        }
        assert!(a.fetch_landed().iter().any(|l| l.stem == "A"));
    }
}
