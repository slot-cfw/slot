use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use slot_store::{scan, Cart, Platform};

use super::conf::RommConf;
use super::grout::{Engine, GroutError, Reply};
use crate::art::jobs::{fetch_one, load_art_index};
use crate::update;

const INSTALLS_OFF: &str = "Installs off on server";
const NO_PERMISSIONS: &str = "Pairing lacks permissions";
const NO_LIBRARY: &str = "RomM support is missing";
const SYNC_FAILED: &str = "Sync failed";
const CONFLICT: &str = "Save conflict";
const PLAYED_UNSYNCED: &str = "Sync skipped";
const ISSUE_INSTALLS_OFF: &str = "Installs off";
const ISSUE_NO_PERMISSIONS: &str = "No permission";
const INSTALL_FAILED: &str = "Install failed";
const REFRESH_FAILED: &str = "Refresh failed";
const BACK_OFF: Duration = Duration::from_secs(300);
const RETRY: Duration = Duration::from_secs(30);
const API_TIMEOUT: u64 = 10;
const PLATFORMS: [&str; 4] = ["gb", "gbc", "gba", "nds"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SyncPhase {
    Pre,
    Post,
}

impl SyncPhase {
    fn name(self) -> &'static str {
        match self {
            SyncPhase::Pre => "pre",
            SyncPhase::Post => "post",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncAsk {
    pub phase: SyncPhase,
    pub rom: PathBuf,
    pub core: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RommJob {
    Pair(RommConf),
    CancelPair,
    Start(RommConf),
    Claim,
    Stop,
    Disconnect(RommConf),
    Sync(SyncAsk),
    CancelSync,
    SyncTimedOut,
    Refresh,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RommIssue {
    pub what: String,
    pub why: String,
    pub detail: String,
}

impl RommIssue {
    fn new(what: &str, why: &str) -> RommIssue {
        let detail = match why {
            SYNC_FAILED => "The save did not sync. Slot tries again the next time you play it.",
            PLAYED_UNSYNCED => "The game started before its save came down from RomM.",
            ISSUE_INSTALLS_OFF => "RomM is not taking installs from devices.",
            ISSUE_NO_PERMISSIONS => "This pairing is not allowed to install games.",
            INSTALL_FAILED => "The download did not finish.",
            REFRESH_FAILED => "Slot could not read the library from RomM.",
            _ => "",
        };
        RommIssue {
            what: what.to_string(),
            why: why.to_string(),
            detail: detail.to_string(),
        }
    }

    fn conflict(what: &str, reason: &str) -> RommIssue {
        let detail = match reason {
            "conflict-first-sync" => "First sync, and this save differs from RomM's.",
            "conflict-moved" | "conflict-moved-from-older" => "Another device saved first.",
            "conflict-hardcore-downgrade" => "RomM's save is hardcore and this one is not.",
            "conflict-states-first-sync" => "First sync, and these save states differ from RomM's.",
            "conflict-states-both-changed" => "Save states changed here and on another device.",
            _ => "Changed here and on another device.",
        };
        RommIssue {
            what: what.to_string(),
            why: CONFLICT.to_string(),
            detail: detail.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PairFail {
    Offline,
    TooOld,
    Denied,
    Expired,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RommEvent {
    PairShow {
        url: String,
        code: String,
    },
    PairFailed(PairFail),
    Paired {
        device_id: String,
    },
    Unpaired,
    Installed {
        carts: Vec<Cart>,
        platform: Platform,
        stem: String,
    },
    Note(String),
    NoteCleared,
    Online(bool),
    Synced {
        rom: PathBuf,
    },
    Issues(Vec<RommIssue>),
}

pub trait RommJobs: Send {
    fn ask(&mut self, job: RommJob);

    fn take(&mut self) -> Option<RommEvent>;
}

struct NoRomm;

impl RommJobs for NoRomm {
    fn ask(&mut self, job: RommJob) {
        let _ = job;
    }

    fn take(&mut self) -> Option<RommEvent> {
        None
    }
}

pub fn no_romm_jobs() -> Box<dyn RommJobs> {
    Box::new(NoRomm)
}

pub type Label = fn(&Path, &Cart) -> bool;

pub type Opener = Box<dyn FnOnce(Sender<(i64, Value)>) -> Result<Arc<dyn Engine>, String> + Send>;

#[derive(Clone, Debug, PartialEq)]
enum Call {
    PairStart,
    PairWait,
    Watch,
    Sync(SyncAsk),
    Refresh,
}

pub enum Work {
    Job(RommJob),
    Event(i64, Value),
    Done(i64, Reply),
}

pub struct Runner {
    root: PathBuf,
    label: Label,
    engine: Option<Arc<dyn Engine>>,
    opener: Option<Opener>,
    back: Sender<Work>,
    tx: Sender<RommEvent>,
    set_up: Option<RommConf>,
    paired: bool,
    next: i64,
    calls: Vec<(i64, Call)>,
    dropped: HashSet<i64>,
    retry_at: Option<Instant>,
    noted: bool,
    online: Option<bool>,
    refresh_wanted: bool,
    waiting: Vec<SyncAsk>,
    issues: BTreeMap<String, RommIssue>,
    shown: Vec<RommIssue>,
}

fn device_name() -> String {
    let model = crate::baseos::var("BASEOS_MODEL").and_then(|m| crate::server::model_name(&m));
    match model {
        Some(model) => format!("slot on {model}"),
        None => "slot".to_string(),
    }
}

fn game_name(rom: &Path) -> String {
    rom.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn platform_of(root: &Path, path: &Path) -> Option<(Platform, String)> {
    let dir = path.parent()?;
    let tag = dir.file_name()?.to_str()?;
    let platform = Platform::ALL.into_iter().find(|p| p.dir_name() == tag)?;
    if slot_store::games_dir(root, platform) != dir {
        return None;
    }
    let stem = path.file_stem()?.to_str()?.to_string();
    Some((platform, stem))
}

impl Runner {
    pub fn new(
        root: PathBuf,
        label: Label,
        opener: Opener,
        back: Sender<Work>,
        tx: Sender<RommEvent>,
    ) -> Runner {
        Runner {
            root,
            label,
            engine: None,
            opener: Some(opener),
            back,
            tx,
            set_up: None,
            paired: false,
            next: 0,
            calls: Vec::new(),
            dropped: HashSet::new(),
            retry_at: None,
            noted: false,
            online: None,
            refresh_wanted: false,
            waiting: Vec::new(),
            issues: BTreeMap::new(),
            shown: Vec::new(),
        }
    }

    fn emit(&self, event: RommEvent) {
        let _ = self.tx.send(event);
    }

    fn engine(&mut self) -> Option<Arc<dyn Engine>> {
        if let Some(opener) = self.opener.take() {
            let (events, rx) = channel::<(i64, Value)>();
            let back = self.back.clone();
            std::thread::spawn(move || {
                for (id, event) in rx {
                    if back.send(Work::Event(id, event)).is_err() {
                        return;
                    }
                }
            });
            match opener(events) {
                Ok(engine) => self.engine = Some(engine),
                Err(e) => {
                    eprintln!("slot: romm: {e}");
                    self.emit(RommEvent::Note(NO_LIBRARY.to_string()));
                }
            }
        }
        self.engine.clone()
    }

    fn quick(&mut self, method: &str, args: Value) -> Reply {
        let engine = self
            .engine()
            .ok_or_else(|| GroutError::new("not_configured", NO_LIBRARY))?;
        self.next += 1;
        engine.call(self.next, method, &args)
    }

    fn spawn(&mut self, call: Call, method: &'static str, args: Value) -> Option<i64> {
        let engine = self.engine()?;
        self.next += 1;
        let id = self.next;
        self.calls.push((id, call));
        let back = self.back.clone();
        std::thread::spawn(move || {
            let reply = engine.call(id, method, &args);
            let _ = back.send(Work::Done(id, reply));
        });
        Some(id)
    }

    fn running(&self, want: impl Fn(&Call) -> bool) -> Option<i64> {
        self.calls
            .iter()
            .find(|(id, call)| want(call) && !self.dropped.contains(id))
            .map(|(id, _)| *id)
    }

    fn drop_call(&mut self, id: i64) {
        if let Some(engine) = &self.engine {
            engine.cancel(id);
        }
        self.dropped.insert(id);
    }

    fn set_up(&mut self, conf: &RommConf) -> bool {
        if self.set_up.as_ref() == Some(conf) {
            return true;
        }
        let host = json!({
            "root_uri": conf.origin(),
            "insecure_skip_verify": conf.self_signed,
        });
        if let Err(e) = self.quick("settings.set_host", host) {
            eprintln!("slot: romm: set host: {e}");
            return false;
        }
        let settings = json!({ "download_art": false, "api_timeout": API_TIMEOUT });
        if let Err(e) = self.quick("settings.update", settings) {
            eprintln!("slot: romm: settings: {e}");
        }
        for slug in PLATFORMS {
            let mapping =
                json!({ "fs_slug": slug, "slug": slug, "relative_path": "", "enabled": true });
            if let Err(e) = self.quick("settings.set_directory_mapping", mapping) {
                eprintln!("slot: romm: mapping {slug}: {e}");
            }
        }
        self.paired = match self.quick("settings.get", json!({})) {
            Ok(settings) => {
                settings["hosts"][0]["has_token"].as_bool() == Some(true)
                    && settings["hosts"][0]["device_id"]
                        .as_str()
                        .is_some_and(|d| !d.is_empty())
            }
            Err(_) => false,
        };
        self.set_up = Some(conf.clone());
        true
    }

    fn start(&mut self, conf: &RommConf) {
        self.stop();
        self.retry_at = None;
        if !self.set_up(conf) {
            return;
        }
        if conf.paired() && !self.paired {
            self.unpair();
        }
        if self.paired {
            self.check_conflicts();
        }
        self.owe_refresh();
    }

    fn owe_refresh(&mut self) {
        if self.paired && self.running(|c| *c == Call::Refresh).is_none() {
            self.refresh_wanted = true;
            self.refresh();
        }
    }

    fn refresh(&mut self) {
        if !self.paired || !self.refresh_wanted {
            return;
        }
        let busy = |c: &Call| matches!(c, Call::Refresh | Call::Sync(_));
        if self.calls.iter().any(|(_, c)| busy(c)) || !self.waiting.is_empty() {
            return;
        }
        self.refresh_wanted = false;
        let args = json!({ "full": false, "scan": true });
        self.spawn(Call::Refresh, "library.refresh", args);
    }

    fn pair(&mut self, conf: &RommConf) {
        self.cancel_pair();
        if !self.set_up(conf) {
            return self.emit(RommEvent::PairFailed(PairFail::Offline));
        }
        let args = json!({ "device_name": device_name() });
        if self
            .spawn(Call::PairStart, "auth.pair_start", args)
            .is_none()
        {
            self.emit(RommEvent::PairFailed(PairFail::Offline));
        }
    }

    fn cancel_pair(&mut self) {
        while let Some(id) = self.running(|c| matches!(c, Call::PairStart | Call::PairWait)) {
            self.drop_call(id);
        }
    }

    fn claim(&mut self) {
        if !self.paired || self.running(|c| *c == Call::Watch).is_some() {
            return;
        }
        if self.retry_at.is_some_and(|at| Instant::now() < at) {
            return;
        }
        self.retry_at = None;
        self.spawn(Call::Watch, "installs.watch", json!({ "mode": "live" }));
    }

    fn stop(&mut self) {
        while let Some(id) = self.running(|c| *c == Call::Watch) {
            self.drop_call(id);
        }
    }

    fn disconnect(&mut self, conf: &RommConf) {
        self.stop();
        self.set_up(conf);
        if let Err(e) = self.quick("auth.logout", json!({})) {
            eprintln!("slot: romm: logout: {e}");
        }
        self.unpair();
    }

    fn unpair(&mut self) {
        self.stop();
        self.paired = false;
        self.noted = false;
        self.online = None;
        self.retry_at = None;
        self.refresh_wanted = false;
        self.issues.clear();
        self.publish();
        self.emit(RommEvent::Unpaired);
    }

    fn issue(&mut self, key: String, issue: Option<RommIssue>) {
        match issue {
            Some(issue) => self.issues.insert(key, issue),
            None => self.issues.remove(&key),
        };
        self.publish();
    }

    fn publish(&mut self) {
        let now: Vec<RommIssue> = self.issues.values().cloned().collect();
        if now != self.shown {
            self.shown = now.clone();
            self.emit(RommEvent::Issues(now));
        }
    }

    fn check_conflicts(&mut self) {
        let Ok(open) = self.quick("sync.conflicts", json!({})) else {
            return;
        };
        let open: BTreeMap<String, RommIssue> = open
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let rom = c["rom_path"].as_str()?;
                let name = c["game"]
                    .as_str()
                    .filter(|g| !g.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| game_name(Path::new(rom)));
                let reason = c["reason"].as_str().unwrap_or_default();
                Some((
                    format!("conflict:{rom}"),
                    RommIssue::conflict(&name, reason),
                ))
            })
            .collect();
        self.issues.retain(|k, _| !k.starts_with("conflict:"));
        self.issues.extend(open);
        self.publish();
    }

    fn sync_outcome(&mut self, ask: &SyncAsk, reply: &Reply) {
        let rom = ask.rom.to_string_lossy().into_owned();
        let failed = match reply {
            Err(e) => !e.is("cancelled"),
            Ok(report) => report["lines"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|l| l["rom_path"].as_str().is_none_or(|p| p == rom))
                .any(|l| l["outcome"] == "failed"),
        };
        self.issues.remove(&format!("skip:{rom}"));
        let issue = failed.then(|| RommIssue::new(&game_name(&ask.rom), SYNC_FAILED));
        self.issue(format!("sync:{rom}"), issue);
        self.check_conflicts();
    }

    fn sync(&mut self, ask: SyncAsk) {
        if self.calls.iter().any(|(_, c)| *c == Call::Refresh) {
            self.waiting.push(ask);
            return;
        }
        let rom = ask.rom.to_string_lossy().into_owned();
        let games = json!({ rom.clone(): {
            "emulator": "slot",
            "emulator_version": crate::build_info::Build::current().version,
            "core": ask.core,
        }});
        let args = json!({
            "rom_path": rom,
            "phase": ask.phase.name(),
            "source": "launch",
            "games": games,
        });
        if !self.paired
            || self
                .spawn(Call::Sync(ask.clone()), "sync.run", args)
                .is_none()
        {
            self.synced(&ask);
        }
    }

    fn cancel_sync(&mut self) -> Vec<SyncAsk> {
        let mut dropped = Vec::new();
        while let Some(id) =
            self.running(|c| matches!(c, Call::Sync(a) if a.phase == SyncPhase::Pre))
        {
            self.drop_call(id);
            if let Some((_, Call::Sync(ask))) = self.calls.iter().find(|(i, _)| *i == id).cloned() {
                dropped.push(ask);
            }
        }
        let (pre, post): (Vec<SyncAsk>, Vec<SyncAsk>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|a| a.phase == SyncPhase::Pre);
        self.waiting = post;
        dropped.extend(pre);
        for ask in &dropped {
            self.synced(ask);
        }
        dropped
    }

    fn sync_timed_out(&mut self) {
        for ask in self.cancel_sync() {
            let rom = ask.rom.to_string_lossy().into_owned();
            let issue = RommIssue::new(&game_name(&ask.rom), PLAYED_UNSYNCED);
            self.issue(format!("skip:{rom}"), Some(issue));
        }
    }

    fn synced(&self, ask: &SyncAsk) {
        if ask.phase == SyncPhase::Pre {
            self.emit(RommEvent::Synced {
                rom: ask.rom.clone(),
            });
        }
    }

    fn reach(&mut self, up: bool) {
        if self.online.replace(up) != Some(up) {
            self.emit(RommEvent::Online(up));
            if up {
                self.refresh();
            }
        }
        if up && std::mem::take(&mut self.noted) {
            self.emit(RommEvent::NoteCleared);
            self.issue("installs".to_string(), None);
        }
    }

    fn note(&mut self, text: &str) {
        if !std::mem::replace(&mut self.noted, true) {
            self.emit(RommEvent::Note(text.to_string()));
        }
        let why = match text {
            INSTALLS_OFF => ISSUE_INSTALLS_OFF,
            _ => ISSUE_NO_PERMISSIONS,
        };
        self.issue("installs".to_string(), Some(RommIssue::new("Server", why)));
    }

    pub fn job(&mut self, job: RommJob) {
        match job {
            RommJob::Pair(conf) => self.pair(&conf),
            RommJob::CancelPair => self.cancel_pair(),
            RommJob::Start(conf) => self.start(&conf),
            RommJob::Claim => self.claim(),
            RommJob::Stop => self.stop(),
            RommJob::Disconnect(conf) => self.disconnect(&conf),
            RommJob::Sync(ask) => self.sync(ask),
            RommJob::CancelSync => {
                self.cancel_sync();
            }
            RommJob::SyncTimedOut => self.sync_timed_out(),
            RommJob::Refresh => self.owe_refresh(),
        }
    }

    pub fn event(&mut self, id: i64, event: Value) {
        let watching = self
            .calls
            .iter()
            .any(|(i, c)| *i == id && *c == Call::Watch);
        if !watching || self.dropped.contains(&id) {
            return;
        }
        match event["type"].as_str() {
            Some("installs_online") => self.reach(event["online"].as_bool() == Some(true)),
            Some("install") => self.install(&event),
            _ => {}
        }
    }

    fn install(&mut self, event: &Value) {
        let state = event["state"].as_str().unwrap_or("");
        let name = event["name"].as_str().unwrap_or("?");
        match state {
            "done" => self.issue(format!("install:{name}"), None),
            "failed" => {
                let reason = event["reason"].as_str().unwrap_or("");
                eprintln!("slot: romm: {name} failed: {reason}");
                let issue = RommIssue::new(name, INSTALL_FAILED);
                return self.issue(format!("install:{name}"), Some(issue));
            }
            _ => return,
        }
        let Some(launch) = event["launch_path"].as_str().map(PathBuf::from) else {
            return;
        };
        let Some((platform, stem)) = platform_of(&self.root, &launch) else {
            eprintln!("slot: romm: {} is not on a shelf", launch.display());
            return;
        };
        let (root, label, tx) = (self.root.clone(), self.label, self.tx.clone());
        std::thread::spawn(move || announce(&root, label, platform, &stem, &tx));
    }

    pub fn done(&mut self, id: i64, reply: Reply) {
        let Some(at) = self.calls.iter().position(|(i, _)| *i == id) else {
            return;
        };
        let (_, call) = self.calls.remove(at);
        if call == Call::Refresh {
            for ask in std::mem::take(&mut self.waiting) {
                self.sync(ask);
            }
        }
        if self.dropped.remove(&id) {
            return self.refresh();
        }
        match call {
            Call::PairStart => self.pair_started(reply),
            Call::PairWait => self.pair_waited(reply),
            Call::Watch => self.watch_ended(reply),
            Call::Sync(ask) => {
                match &reply {
                    Ok(report) => log_sync(&ask, report),
                    Err(e) => eprintln!("slot: romm: sync {}: {e}", ask.phase.name()),
                }
                if reply.as_ref().is_err_and(|e| e.is("unauthorized")) {
                    self.unpair();
                } else {
                    self.sync_outcome(&ask, &reply);
                }
                self.synced(&ask);
                self.refresh();
            }
            Call::Refresh => self.refreshed(reply),
        }
    }

    fn refreshed(&mut self, reply: Reply) {
        match reply {
            Ok(done) => {
                eprintln!(
                    "slot: romm: refresh: {} games, {} matched on the card",
                    done["refresh"]["games"], done["scan"]["matched"]
                );
                self.issue("refresh".to_string(), None);
                self.check_conflicts();
            }
            Err(e) if e.is("unauthorized") => return self.unpair(),
            Err(e) => {
                eprintln!("slot: romm: refresh: {e}");
                self.refresh_wanted = true;
                if !e.is("server_unreachable") && !e.is("cancelled") {
                    let issue = RommIssue::new("Library", REFRESH_FAILED);
                    self.issue("refresh".to_string(), Some(issue));
                }
                return;
            }
        }
        self.refresh();
    }

    fn pair_started(&mut self, reply: Reply) {
        match reply {
            Ok(started) => {
                self.emit(RommEvent::PairShow {
                    url: started["verification_url"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    code: started["user_code"].as_str().unwrap_or("").to_string(),
                });
                self.spawn(Call::PairWait, "auth.pair_wait", json!({}));
            }
            Err(e) if e.is("server_too_old") => self.emit(RommEvent::PairFailed(PairFail::TooOld)),
            Err(e) if e.is("cancelled") => {}
            Err(e) => {
                eprintln!("slot: romm: pair: {e}");
                self.emit(RommEvent::PairFailed(PairFail::Offline));
            }
        }
    }

    fn pair_waited(&mut self, reply: Reply) {
        match reply {
            Ok(waited) => match waited["outcome"].as_str() {
                Some("approved") => {
                    self.paired = true;
                    self.retry_at = None;
                    self.refresh_wanted = true;
                    self.refresh();
                    self.emit(RommEvent::Paired {
                        device_id: waited["device_id"].as_str().unwrap_or("").to_string(),
                    });
                }
                Some("denied") => self.emit(RommEvent::PairFailed(PairFail::Denied)),
                _ => self.emit(RommEvent::PairFailed(PairFail::Expired)),
            },
            Err(e) if e.is("cancelled") => {}
            Err(e) => {
                eprintln!("slot: romm: pair wait: {e}");
                self.emit(RommEvent::PairFailed(PairFail::Offline));
            }
        }
    }

    fn watch_ended(&mut self, reply: Reply) {
        let Err(e) = reply else {
            return;
        };
        eprintln!("slot: romm: installs: {e}");
        match e.code.as_str() {
            "cancelled" | "busy" => {}
            "installs_disabled" => {
                self.reach(true);
                self.note(INSTALLS_OFF);
                self.retry_at = Some(Instant::now() + BACK_OFF);
            }
            "forbidden" => {
                self.reach(true);
                self.note(NO_PERMISSIONS);
                self.retry_at = Some(Instant::now() + BACK_OFF);
            }
            "unauthorized" | "not_configured" => self.unpair(),
            _ => {
                self.reach(false);
                self.retry_at = Some(Instant::now() + RETRY);
            }
        }
    }
}

fn log_sync(ask: &SyncAsk, report: &Value) {
    let Some(lines) = report["lines"].as_array() else {
        return;
    };
    for line in lines {
        eprintln!(
            "slot: romm: sync {} {}: {} {}",
            ask.phase.name(),
            line["game"].as_str().unwrap_or("?"),
            line["action"].as_str().unwrap_or(""),
            line["outcome"].as_str().unwrap_or("")
        );
    }
}

fn announce(root: &Path, label: Label, platform: Platform, stem: &str, tx: &Sender<RommEvent>) {
    let Ok(mut carts) = scan(root) else {
        return;
    };
    let cart = carts
        .iter()
        .find(|c| c.platform == platform && c.stem == stem);
    if cart.is_some_and(|cart| label(root, cart)) {
        carts = scan(root).unwrap_or(carts);
    }
    let _ = tx.send(RommEvent::Installed {
        carts,
        platform,
        stem: stem.to_string(),
    });
}

struct Queue {
    jobs: Sender<Work>,
    events: Receiver<RommEvent>,
}

impl RommJobs for Queue {
    fn ask(&mut self, job: RommJob) {
        let _ = self.jobs.send(Work::Job(job));
    }

    fn take(&mut self) -> Option<RommEvent> {
        self.events.try_recv().ok()
    }
}

fn fetch_label(root: &Path, cart: &Cart) -> bool {
    let Ok(index) = load_art_index(root) else {
        return false;
    };
    let agent = update::agent(update::API_TIMEOUT);
    fetch_one(root, cart.clone(), &index, &agent)
}

pub fn spawn(root: PathBuf, label: Label, opener: Opener) -> Box<dyn RommJobs> {
    let (jobs, rx) = channel::<Work>();
    let (tx, events) = channel::<RommEvent>();
    let mut runner = Runner::new(root, label, opener, jobs.clone(), tx);
    std::thread::Builder::new()
        .name("slot-romm".into())
        .spawn(move || {
            for work in rx {
                match work {
                    Work::Job(job) => runner.job(job),
                    Work::Event(id, event) => runner.event(id, event),
                    Work::Done(id, reply) => runner.done(id, reply),
                }
            }
        })
        .ok();
    Box::new(Queue { jobs, events })
}

pub fn romm_jobs(root: PathBuf) -> Box<dyn RommJobs> {
    let card = root.clone();
    spawn(
        root,
        fetch_label,
        Box::new(move |events| {
            super::grout::open(&card, events).map(|lib| Arc::new(lib) as Arc<dyn Engine>)
        }),
    )
}
