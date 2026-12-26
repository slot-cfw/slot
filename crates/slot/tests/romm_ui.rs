mod common;

use common::{app_booting_at, tmp_root_with_carts, CLOCK_IS_SET};
use slot::app::{App, Phase};
use slot::romm::{RommEvent, RommJob, RommJobs, SyncAsk, SyncPhase};
use slot_input::{Action, Millis};
use slot_store::{write_slot_state, SlotState};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;

fn booted() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    write_slot_state(
        d.path(),
        &SlotState {
            clock_set: true,
            ..SlotState::default()
        },
    )
    .unwrap();
    let (mut a, _clock) = app_booting_at(d.path(), CLOCK_IS_SET);
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    common::connect(&mut a);
    (d, a)
}

fn pair(a: &mut App) {
    a.romm.server = "romm.local".into();
    a.romm.device_id = Some("d1".into());
}

#[derive(Clone, Default)]
struct Script {
    asked: Arc<Mutex<Vec<RommJob>>>,
    events: Arc<Mutex<Vec<RommEvent>>>,
}

impl RommJobs for Script {
    fn ask(&mut self, job: RommJob) {
        self.asked.lock().unwrap().push(job);
    }

    fn take(&mut self) -> Option<RommEvent> {
        let mut events = self.events.lock().unwrap();
        match events.is_empty() {
            true => None,
            false => Some(events.remove(0)),
        }
    }
}

fn pump(a: &mut App) {
    let now = a.now();
    a.tick_ms(now + 1);
}

fn scripted(a: &mut App) -> Script {
    let script = Script::default();
    a.set_romm_jobs(Box::new(script.clone()));
    script
}

fn advance(a: &mut App, ms: u64) {
    let now = a.now();
    a.tick_ms(now + ms as Millis);
}

fn paired_on_the_shelf() -> (TempDir, App, Script) {
    let (d, mut a) = booted();
    pair(&mut a);
    a.romm.save(d.path()).unwrap();
    let script = scripted(&mut a);
    (d, a, script)
}

fn synced(script: &Script, phase: SyncPhase) -> Option<SyncAsk> {
    script.asked.lock().unwrap().iter().find_map(|j| match j {
        RommJob::Sync(ask) if ask.phase == phase => Some(ask.clone()),
        _ => None,
    })
}

#[test]
fn insert_holds_the_core_for_the_sync_but_not_forever() {
    {
        let (d, mut a, script) = paired_on_the_shelf();
        a.apply(Action::Insert);
        let pre = synced(&script, SyncPhase::Pre).expect("no pre sync");
        assert!(pre.rom.starts_with(d.path()), "{:?}", pre.rom);
        assert_eq!(pre.core, "mgba");
        assert!(a.sync_holds());
        script.events.lock().unwrap().push(RommEvent::Synced {
            rom: pre.rom.clone(),
        });
        pump(&mut a);
        assert!(!a.sync_holds());
    }
    {
        let (_d, mut a, script) = paired_on_the_shelf();
        a.apply(Action::Insert);
        advance(&mut a, 4_000);
        assert!(a.sync_holds());
        advance(&mut a, 1_500);
        assert!(!a.sync_holds());
        assert!(script
            .asked
            .lock()
            .unwrap()
            .contains(&RommJob::SyncTimedOut));
    }
}

#[test]
fn eject_pushes_the_game_after_its_save_is_written() {
    let (_d, mut a, script) = paired_on_the_shelf();
    a.apply(Action::Insert);
    let pre = synced(&script, SyncPhase::Pre).unwrap();
    a.apply(Action::Eject);
    assert!(!a.sync_holds());
    let post = synced(&script, SyncPhase::Post).expect("no post sync");
    assert_eq!(post.rom, pre.rom);
}
