use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use slot::romm::jobs::{Runner, Work};
use slot::romm::{
    Engine, GroutError, Protocol, Reply, RommConf, RommEvent, RommIssue, RommJob, SyncAsk,
    SyncPhase,
};
use slot_store::Cart;

#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<(i64, String, Value)>>,
    replies: Mutex<HashMap<String, Reply>>,
    held: Mutex<HashMap<i64, Sender<Reply>>>,
    cancelled: Mutex<Vec<i64>>,
    hold: Mutex<Vec<String>>,
}

const HELD: [&str; 2] = ["installs.watch", "sync.run"];

impl Engine for Fake {
    fn call(&self, id: i64, method: &str, args: &Value) -> Reply {
        self.calls
            .lock()
            .unwrap()
            .push((id, method.to_string(), args.clone()));
        if let Some(reply) = self.replies.lock().unwrap().get(method) {
            return reply.clone();
        }
        if HELD.contains(&method) || self.hold.lock().unwrap().iter().any(|m| m == method) {
            let (tx, rx) = channel();
            self.held.lock().unwrap().insert(id, tx);
            return rx.recv().unwrap_or(Err(GroutError::new("cancelled", "")));
        }
        Ok(json!({}))
    }

    fn cancel(&self, id: i64) {
        self.cancelled.lock().unwrap().push(id);
        if let Some(tx) = self.held.lock().unwrap().remove(&id) {
            let _ = tx.send(Err(GroutError::new("cancelled", "")));
        }
    }
}

impl Fake {
    fn reply(&self, method: &str, reply: Reply) {
        self.replies
            .lock()
            .unwrap()
            .insert(method.to_string(), reply);
    }

    fn signed_in(&self) {
        self.reply(
            "settings.get",
            Ok(json!({ "hosts": [{ "has_token": true, "device_id": "d1" }] })),
        );
    }

    fn last(&self, method: &str) -> Option<(i64, Value)> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|(_, m, _)| m == method)
            .map(|(id, _, args)| (*id, args.clone()))
    }

    fn finish(&self, id: i64, reply: Reply) {
        if let Some(tx) = self.held.lock().unwrap().remove(&id) {
            let _ = tx.send(reply);
        }
    }
}

struct Rig {
    runner: Runner,
    back: Receiver<Work>,
    events: Receiver<RommEvent>,
    fake: Arc<Fake>,
    _root: tempfile::TempDir,
}

fn no_label(_: &Path, _: &Cart) -> bool {
    false
}

fn rig() -> Rig {
    let fake = Arc::new(Fake::default());
    let root = tempfile::tempdir().unwrap();
    let (back_tx, back) = channel();
    let (tx, events) = channel();
    let engine = fake.clone();
    let runner = Runner::new(
        root.path().to_path_buf(),
        no_label,
        Box::new(move |_| Ok(engine as Arc<dyn Engine>)),
        back_tx,
        tx,
    );
    Rig {
        runner,
        back,
        events,
        fake,
        _root: root,
    }
}

fn conf() -> RommConf {
    RommConf {
        protocol: Protocol::Http,
        server: "romm.local".into(),
        port: Some(8080),
        self_signed: true,
        device_id: None,
    }
}

impl Rig {
    fn pump(&mut self) {
        while let Ok(work) = self.back.recv_timeout(Duration::from_millis(150)) {
            match work {
                Work::Job(job) => self.runner.job(job),
                Work::Event(id, event) => self.runner.event(id, event),
                Work::Done(id, reply) => self.runner.done(id, reply),
            }
        }
    }

    fn ask(&mut self, job: RommJob) {
        self.runner.job(job);
        self.pump();
    }

    fn events(&self) -> Vec<RommEvent> {
        std::iter::from_fn(|| self.events.try_recv().ok()).collect()
    }

    fn watching(&mut self) -> i64 {
        self.fake.signed_in();
        let paired = RommConf {
            device_id: Some("d1".into()),
            ..conf()
        };
        self.ask(RommJob::Start(paired));
        self.ask(RommJob::Claim);
        self.fake.last("installs.watch").expect("no watch").0
    }
}

#[test]
fn pairing_sets_the_host_and_shows_the_code() {
    let mut r = rig();
    r.fake.reply(
        "auth.pair_start",
        Ok(json!({ "user_code": "ABCD2345", "verification_url": "http://romm.local:8080/pair" })),
    );
    r.fake.reply(
        "auth.pair_wait",
        Ok(json!({ "outcome": "approved", "device_id": "dev-9" })),
    );
    r.ask(RommJob::Pair(conf()));
    let (_, host) = r.fake.last("settings.set_host").unwrap();
    assert_eq!(host["root_uri"], "http://romm.local:8080");
    assert_eq!(host["insecure_skip_verify"], true);
    let (_, update) = r.fake.last("settings.update").unwrap();
    assert_eq!(update["download_art"], false);
    for slug in ["gb", "gbc", "gba", "nds"] {
        assert!(r.fake.calls.lock().unwrap().iter().any(|(_, m, a)| {
            m == "settings.set_directory_mapping" && a["fs_slug"] == slug && a["enabled"] == true
        }));
    }
    assert_eq!(
        r.events(),
        [
            RommEvent::PairShow {
                url: "http://romm.local:8080/pair".into(),
                code: "ABCD2345".into(),
            },
            RommEvent::Paired {
                device_id: "dev-9".into()
            },
        ]
    );
}

fn ask(rom: &Path, phase: SyncPhase) -> SyncAsk {
    SyncAsk {
        phase,
        rom: rom.to_path_buf(),
        core: "gpsp".into(),
    }
}

#[test]
fn a_pre_sync_names_the_game_and_its_core() {
    let mut r = rig();
    r.watching();
    let rom = PathBuf::from("/card/Games/GBA/Emerald.gba");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
    let (id, args) = r.fake.last("sync.run").unwrap();
    assert_eq!(args["rom_path"], "/card/Games/GBA/Emerald.gba");
    assert_eq!(args["phase"], "pre");
    assert_eq!(args["source"], "launch");
    let game = &args["games"]["/card/Games/GBA/Emerald.gba"];
    assert_eq!(game["core"], "gpsp");
    assert_eq!(game["emulator"], "slot");
    assert!(r.events().is_empty(), "synced before the sync ended");
    r.fake.finish(id, Ok(json!({ "lines": [] })));
    r.pump();
    assert_eq!(r.events(), [RommEvent::Synced { rom }]);
}

#[test]
fn a_cancelled_pre_sync_never_runs_under_the_game() {
    {
        let mut r = rig();
        r.watching();
        let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
        r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
        let (id, _) = r.fake.last("sync.run").unwrap();
        r.ask(RommJob::CancelSync);
        assert!(r.fake.cancelled.lock().unwrap().contains(&id));
        assert_eq!(r.events(), [RommEvent::Synced { rom }]);
    }
    {
        let mut r = rig();
        r.fake.hold.lock().unwrap().push("library.refresh".into());
        r.watching();
        let (refresh, _) = r.fake.last("library.refresh").unwrap();
        let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
        r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
        r.ask(RommJob::CancelSync);
        assert_eq!(r.events(), [RommEvent::Synced { rom }]);
        r.fake.finish(refresh, Ok(json!({})));
        r.pump();
        assert!(
            r.fake.last("sync.run").is_none(),
            "the dropped pre sync ran late"
        );
    }
}

#[test]
fn a_sync_waits_for_a_running_refresh_without_cancelling_it() {
    let mut r = rig();
    r.fake.hold.lock().unwrap().push("library.refresh".into());
    r.watching();
    let (refresh, _) = r.fake.last("library.refresh").unwrap();
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Post)));
    assert!(r.fake.last("sync.run").is_none(), "synced during a refresh");
    assert!(!r.fake.cancelled.lock().unwrap().contains(&refresh));
    r.fake.finish(refresh, Ok(json!({})));
    r.pump();
    assert_eq!(r.fake.last("sync.run").unwrap().1["phase"], "post");
}

fn issues(events: &[RommEvent]) -> Option<Vec<RommIssue>> {
    events.iter().rev().find_map(|e| match e {
        RommEvent::Issues(i) => Some(i.clone()),
        _ => None,
    })
}

#[test]
fn failed_syncs_and_conflicts_are_reported_until_fixed() {
    {
        let mut r = rig();
        r.watching();
        let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
        r.ask(RommJob::Sync(ask(&rom, SyncPhase::Post)));
        let (id, _) = r.fake.last("sync.run").unwrap();
        let failed =
            json!({ "lines": [{ "rom_path": "/card/Games/GB/Tetris.gb", "outcome": "failed" }] });
        r.fake.finish(id, Ok(failed));
        r.pump();
        assert_eq!(issues(&r.events()).unwrap()[0].why, "Sync failed");
        r.ask(RommJob::Sync(ask(&rom, SyncPhase::Post)));
        let (id, _) = r.fake.last("sync.run").unwrap();
        let done =
            json!({ "lines": [{ "rom_path": "/card/Games/GB/Tetris.gb", "outcome": "done" }] });
        r.fake.finish(id, Ok(done));
        r.pump();
        assert_eq!(issues(&r.events()), Some(Vec::new()));
    }
    {
        let mut r = rig();
        r.fake.reply(
            "sync.conflicts",
            Ok(json!([{
                "game": "Pokemon Emerald",
                "rom_path": "/card/Games/GBA/Emerald.gba",
                "reason": "conflict-moved"
            }])),
        );
        r.watching();
        assert_eq!(
            issues(&r.events()),
            Some(vec![RommIssue {
                what: "Pokemon Emerald".into(),
                why: "Save conflict".into(),
                detail: "Another device saved first.".into(),
            }])
        );
        r.fake.reply("sync.conflicts", Ok(json!([])));
        let rom = PathBuf::from("/card/Games/GBA/Emerald.gba");
        r.ask(RommJob::Sync(ask(&rom, SyncPhase::Post)));
        let (id, _) = r.fake.last("sync.run").unwrap();
        r.fake.finish(id, Ok(json!({ "lines": [] })));
        r.pump();
        assert_eq!(issues(&r.events()), Some(Vec::new()));
    }
}
