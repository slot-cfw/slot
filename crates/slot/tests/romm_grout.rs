use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use slot::romm::jobs::{Runner, Work};
use slot::romm::{
    Engine, GroutError, PairFail, Protocol, Reply, RommConf, RommEvent, RommIssue, RommJob,
    SyncAsk, SyncPhase,
};
use slot_store::{Cart, Platform};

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

    fn methods(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|(_, m, _)| m.clone())
            .collect()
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
    root: tempfile::TempDir,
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
        root,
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

#[test]
fn a_refused_pairing_says_why() {
    for (wait, fail) in [
        (Ok(json!({ "outcome": "denied" })), PairFail::Denied),
        (Ok(json!({ "outcome": "expired" })), PairFail::Expired),
        (
            Err(GroutError::new("server_unreachable", "")),
            PairFail::Offline,
        ),
    ] {
        let mut r = rig();
        r.fake.reply("auth.pair_start", Ok(json!({})));
        r.fake.reply("auth.pair_wait", wait);
        r.ask(RommJob::Pair(conf()));
        assert_eq!(r.events().last(), Some(&RommEvent::PairFailed(fail)));
    }
    let mut r = rig();
    r.fake.reply(
        "auth.pair_start",
        Err(GroutError::new("server_too_old", "")),
    );
    r.ask(RommJob::Pair(conf()));
    assert_eq!(r.events(), [RommEvent::PairFailed(PairFail::TooOld)]);
}

#[test]
fn a_missing_library_fails_pairing_without_a_crash() {
    let (back_tx, back) = channel();
    let (tx, events) = channel();
    let root = tempfile::tempdir().unwrap();
    let mut runner = Runner::new(
        root.path().to_path_buf(),
        no_label,
        Box::new(|_| Err("libgrout not found".into())),
        back_tx,
        tx,
    );
    runner.job(RommJob::Pair(conf()));
    drop(back);
    let got: Vec<RommEvent> = events.try_iter().collect();
    assert!(matches!(got[0], RommEvent::Note(_)), "{got:?}");
    assert_eq!(got.last(), Some(&RommEvent::PairFailed(PairFail::Offline)));
}

#[test]
fn a_claim_starts_one_live_watch_once_paired() {
    let mut r = rig();
    r.ask(RommJob::Start(conf()));
    r.ask(RommJob::Claim);
    assert!(r.fake.last("installs.watch").is_none());
    let id = r.watching();
    assert_eq!(r.fake.last("installs.watch").unwrap().1["mode"], "live");
    r.ask(RommJob::Claim);
    let watches = r
        .fake
        .methods()
        .iter()
        .filter(|m| *m == "installs.watch")
        .count();
    assert_eq!(watches, 1);
    r.ask(RommJob::Stop);
    assert!(r.fake.cancelled.lock().unwrap().contains(&id));
    r.pump();
    assert!(r.events().is_empty());
}

#[test]
fn a_finished_install_lands_on_the_shelf_as_its_stem() {
    let mut r = rig();
    let id = r.watching();
    let games = r.root.path().join("Games/GBA");
    std::fs::create_dir_all(&games).unwrap();
    let rom = games.join("Emerald.gba");
    std::fs::write(&rom, b"rom").unwrap();
    r.runner.event(
        id,
        json!({ "type": "installs_online", "online": true, "via": "socket" }),
    );
    r.runner.event(
        id,
        json!({ "type": "install", "state": "downloading", "name": "Emerald" }),
    );
    r.runner.event(
        id,
        json!({ "type": "install", "state": "done", "launch_path": rom, "placed": [rom] }),
    );
    std::thread::sleep(Duration::from_millis(300));
    let got = r.events();
    assert_eq!(got[0], RommEvent::Online(true));
    let RommEvent::Installed {
        platform,
        stem,
        carts,
    } = &got[1]
    else {
        panic!("{got:?}");
    };
    assert_eq!((*platform, stem.as_str()), (Platform::Gba, "Emerald"));
    assert!(carts.iter().any(|c| c.stem == "Emerald"));
}

#[test]
fn a_file_outside_the_shelves_is_not_announced() {
    let mut r = rig();
    let id = r.watching();
    let stray = r.root.path().join("Elsewhere/Emerald.gba");
    r.runner.event(
        id,
        json!({ "type": "install", "state": "done", "launch_path": stray }),
    );
    std::thread::sleep(Duration::from_millis(200));
    assert!(r.events().is_empty());
}

#[test]
fn installs_off_notes_once_and_backs_off() {
    let mut r = rig();
    let id = r.watching();
    r.fake
        .finish(id, Err(GroutError::new("installs_disabled", "off")));
    r.pump();
    let got = r.events();
    assert!(got.contains(&RommEvent::Note("Installs off on server".into())));
    r.ask(RommJob::Claim);
    let watches = r
        .fake
        .methods()
        .iter()
        .filter(|m| *m == "installs.watch")
        .count();
    assert_eq!(watches, 1, "it retried at once");
}

#[test]
fn a_rejected_sign_in_unpairs() {
    let mut r = rig();
    let id = r.watching();
    r.fake.finish(id, Err(GroutError::new("unauthorized", "")));
    r.pump();
    assert_eq!(r.events(), [RommEvent::Unpaired]);
}

#[test]
fn a_device_slot_paired_but_grout_does_not_know_is_unpaired() {
    let mut r = rig();
    let paired = RommConf {
        device_id: Some("old".into()),
        ..conf()
    };
    r.ask(RommJob::Start(paired));
    assert_eq!(r.events(), [RommEvent::Unpaired]);
}

#[test]
fn disconnect_logs_out() {
    let mut r = rig();
    r.watching();
    r.ask(RommJob::Disconnect(conf()));
    assert!(r.fake.methods().contains(&"auth.logout".to_string()));
    assert_eq!(r.events().last(), Some(&RommEvent::Unpaired));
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
fn a_failed_pre_sync_still_lets_the_game_start() {
    let mut r = rig();
    r.watching();
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
    let (id, _) = r.fake.last("sync.run").unwrap();
    r.fake
        .finish(id, Err(GroutError::new("server_unreachable", "")));
    r.pump();
    assert_eq!(
        r.events(),
        [
            RommEvent::Issues(vec![RommIssue {
                what: "Tetris".into(),
                why: "Sync failed".into(),
                detail: "The save did not sync. Slot tries again the next time you play it.".into(),
            }]),
            RommEvent::Synced { rom },
        ]
    );
}

#[test]
fn a_cancelled_pre_sync_releases_the_game_at_once() {
    let mut r = rig();
    r.watching();
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
    let (id, _) = r.fake.last("sync.run").unwrap();
    r.ask(RommJob::CancelSync);
    assert!(r.fake.cancelled.lock().unwrap().contains(&id));
    assert_eq!(r.events(), [RommEvent::Synced { rom }]);
}

#[test]
fn an_unpaired_sync_is_skipped() {
    let mut r = rig();
    r.ask(RommJob::Start(conf()));
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
    assert!(r.fake.last("sync.run").is_none());
    assert_eq!(r.events(), [RommEvent::Synced { rom }]);
}

#[test]
fn a_post_sync_runs_without_holding_anything() {
    let mut r = rig();
    r.watching();
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Post)));
    let (id, args) = r.fake.last("sync.run").unwrap();
    assert_eq!(args["phase"], "post");
    r.fake.finish(id, Ok(json!({ "lines": [] })));
    r.pump();
    assert!(r.events().is_empty());
}

#[test]
fn pairing_refreshes_the_library_and_scans_the_card() {
    let mut r = rig();
    r.fake.reply("auth.pair_start", Ok(json!({})));
    r.fake.reply(
        "auth.pair_wait",
        Ok(json!({ "outcome": "approved", "device_id": "dev-9" })),
    );
    r.ask(RommJob::Pair(conf()));
    let (_, args) = r.fake.last("library.refresh").expect("no refresh");
    assert_eq!(args["scan"], true);
    assert_eq!(args["full"], false);
}

#[test]
fn a_paired_start_refreshes_once() {
    let mut r = rig();
    r.watching();
    let refreshes = |r: &Rig| {
        r.fake
            .methods()
            .iter()
            .filter(|m| *m == "library.refresh")
            .count()
    };
    assert_eq!(refreshes(&r), 1);
    r.ask(RommJob::Claim);
    assert_eq!(refreshes(&r), 1);
}

#[test]
fn an_unpaired_start_does_not_refresh() {
    let mut r = rig();
    r.ask(RommJob::Start(conf()));
    assert!(r.fake.last("library.refresh").is_none());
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

#[test]
fn a_pre_sync_stuck_behind_a_refresh_is_released_by_cancel() {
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

#[test]
fn a_rejected_refresh_unpairs() {
    let mut r = rig();
    r.fake
        .reply("library.refresh", Err(GroutError::new("unauthorized", "")));
    r.fake.signed_in();
    r.ask(RommJob::Start(RommConf {
        device_id: Some("d1".into()),
        ..conf()
    }));
    assert_eq!(r.events(), [RommEvent::Unpaired]);
}

#[test]
fn a_failed_refresh_waits_for_romm_to_come_back() {
    let mut r = rig();
    r.fake.reply(
        "library.refresh",
        Err(GroutError::new("server_unreachable", "")),
    );
    let id = r.watching();
    let refreshes = |r: &Rig| {
        r.fake
            .methods()
            .iter()
            .filter(|m| *m == "library.refresh")
            .count()
    };
    assert_eq!(refreshes(&r), 1);
    r.ask(RommJob::Claim);
    assert_eq!(refreshes(&r), 1, "retried on a claim");
    r.fake.reply("library.refresh", Ok(json!({})));
    r.runner.event(
        id,
        json!({ "type": "installs_online", "online": true, "via": "socket" }),
    );
    r.pump();
    assert_eq!(refreshes(&r), 2);
    r.runner.event(
        id,
        json!({ "type": "installs_online", "online": true, "via": "socket" }),
    );
    r.pump();
    assert_eq!(refreshes(&r), 2);
}

#[test]
fn the_start_after_pairing_does_not_queue_a_second_refresh() {
    let mut r = rig();
    r.fake.hold.lock().unwrap().push("library.refresh".into());
    r.fake.reply("auth.pair_start", Ok(json!({})));
    r.fake.reply(
        "auth.pair_wait",
        Ok(json!({ "outcome": "approved", "device_id": "d1" })),
    );
    r.ask(RommJob::Pair(conf()));
    let (refresh, _) = r.fake.last("library.refresh").unwrap();
    r.fake.signed_in();
    r.ask(RommJob::Start(RommConf {
        device_id: Some("d1".into()),
        ..conf()
    }));
    r.fake.finish(refresh, Ok(json!({})));
    r.pump();
    let refreshes = r
        .fake
        .methods()
        .iter()
        .filter(|m| *m == "library.refresh")
        .count();
    assert_eq!(refreshes, 1);
}

#[test]
fn a_refresh_job_refreshes_once_while_paired() {
    let mut r = rig();
    r.ask(RommJob::Start(conf()));
    r.ask(RommJob::Refresh);
    assert!(r.fake.last("library.refresh").is_none());
    r.fake.hold.lock().unwrap().push("library.refresh".into());
    r.watching();
    r.ask(RommJob::Refresh);
    r.ask(RommJob::Refresh);
    let (refresh, _) = r.fake.last("library.refresh").unwrap();
    r.fake.finish(refresh, Ok(json!({})));
    r.pump();
    let refreshes = r
        .fake
        .methods()
        .iter()
        .filter(|m| *m == "library.refresh")
        .count();
    assert_eq!(refreshes, 1);
}

fn issues(events: &[RommEvent]) -> Option<Vec<RommIssue>> {
    events.iter().rev().find_map(|e| match e {
        RommEvent::Issues(i) => Some(i.clone()),
        _ => None,
    })
}

#[test]
fn a_clean_sync_clears_the_games_failure() {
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
    let done = json!({ "lines": [{ "rom_path": "/card/Games/GB/Tetris.gb", "outcome": "done" }] });
    r.fake.finish(id, Ok(done));
    r.pump();
    assert_eq!(issues(&r.events()), Some(Vec::new()));
}

#[test]
fn open_conflicts_come_from_grout() {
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

#[test]
fn a_timed_out_pre_sync_is_an_issue_until_the_game_syncs() {
    let mut r = rig();
    r.watching();
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
    r.ask(RommJob::SyncTimedOut);
    let got = r.events();
    assert_eq!(issues(&got).unwrap()[0].why, "Sync skipped");
    assert!(got.contains(&RommEvent::Synced { rom: rom.clone() }));
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Post)));
    let (id, _) = r.fake.last("sync.run").unwrap();
    r.fake.finish(id, Ok(json!({ "lines": [] })));
    r.pump();
    assert_eq!(issues(&r.events()), Some(Vec::new()));
}

#[test]
fn an_eject_cancel_is_not_an_issue() {
    let mut r = rig();
    r.watching();
    let rom = PathBuf::from("/card/Games/GB/Tetris.gb");
    r.ask(RommJob::Sync(ask(&rom, SyncPhase::Pre)));
    r.ask(RommJob::CancelSync);
    assert_eq!(issues(&r.events()), None);
}

#[test]
fn installs_off_and_a_failed_install_are_issues_until_fixed() {
    let mut r = rig();
    let id = r.watching();
    r.runner.event(
        id,
        json!({ "type": "install", "state": "failed", "name": "Emerald", "reason": "disk full" }),
    );
    assert_eq!(issues(&r.events()).unwrap()[0].why, "Install failed");
    r.runner.event(
        id,
        json!({ "type": "install", "state": "done", "name": "Emerald" }),
    );
    assert_eq!(issues(&r.events()), Some(Vec::new()));
    r.fake
        .finish(id, Err(GroutError::new("installs_disabled", "off")));
    r.pump();
    assert_eq!(
        issues(&r.events()).unwrap()[0],
        RommIssue {
            what: "Server".into(),
            why: "Installs off".into(),
            detail: "RomM is not taking installs from devices.".into(),
        }
    );
}

#[test]
fn a_refresh_error_is_an_issue_but_an_unreachable_server_is_not() {
    let mut r = rig();
    r.fake
        .reply("library.refresh", Err(GroutError::new("storage", "full")));
    r.watching();
    assert_eq!(issues(&r.events()).unwrap()[0].why, "Refresh failed");
    let mut r = rig();
    r.fake.reply(
        "library.refresh",
        Err(GroutError::new("server_unreachable", "")),
    );
    r.watching();
    assert_eq!(issues(&r.events()), None);
}

#[test]
fn unpairing_clears_every_issue() {
    let mut r = rig();
    r.fake
        .reply("library.refresh", Err(GroutError::new("storage", "full")));
    let id = r.watching();
    r.events();
    r.fake.finish(id, Err(GroutError::new("unauthorized", "")));
    r.pump();
    assert_eq!(
        r.events(),
        [RommEvent::Issues(Vec::new()), RommEvent::Unpaired]
    );
}
