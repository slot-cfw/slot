use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

pub const NONE_SHOWN: &str = "Press SELECT to choose apps";
const HIDDEN_FILE: &str = "hidden_apps.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launchable {
    pub label: String,
    pub package: String,
    pub activity: String,
}

impl Launchable {
    fn key(&self) -> String {
        format!("{}/{}", self.package, self.activity)
    }
}

fn hidden_path(root: &Path) -> PathBuf {
    root.join("Config").join(HIDDEN_FILE)
}

pub trait Launcher: Send + Sync {
    fn own_package(&self) -> String;
    fn installed(&self) -> Vec<Launchable>;
    fn launch(&self, app: &Launchable);
}

pub fn listed(mut apps: Vec<Launchable>, own: &str) -> Vec<Launchable> {
    apps.retain(|a| a.package != own);
    apps.sort_by_cached_key(|a| {
        (
            a.label.to_lowercase(),
            a.package.clone(),
            a.activity.clone(),
        )
    });
    apps.dedup();
    apps
}

#[derive(Default)]
pub struct Apps {
    launcher: Option<Arc<dyn Launcher>>,
    listed: Vec<Launchable>,
    asking: Option<Receiver<Vec<Launchable>>>,
    hidden: Vec<String>,
}

impl Apps {
    pub fn set_launcher(&mut self, launcher: Arc<dyn Launcher>) {
        self.launcher = Some(launcher);
    }

    pub fn available(&self) -> bool {
        self.launcher.is_some()
    }

    pub fn ask(&mut self) {
        let Some(launcher) = self.launcher.clone() else {
            return;
        };
        let (tx, rx) = channel();
        self.asking = Some(rx);
        std::thread::spawn(move || {
            let own = launcher.own_package();
            let _ = tx.send(listed(launcher.installed(), &own));
        });
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.asking else {
            return;
        };
        match rx.try_recv() {
            Ok(apps) => {
                self.listed = apps;
                self.asking = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.asking = None,
        }
    }

    pub fn read_hidden(&mut self, root: &Path) {
        self.hidden = std::fs::read_to_string(hidden_path(root))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect();
    }

    pub fn is_shown(&self, app: &Launchable) -> bool {
        !self.hidden.contains(&app.key())
    }

    pub fn rows(&self, choosing: bool) -> Vec<&Launchable> {
        self.listed
            .iter()
            .filter(|a| choosing || self.is_shown(a))
            .collect()
    }

    pub fn toggle(&mut self, at: usize, root: &Path) -> std::io::Result<()> {
        let Some(key) = self.listed.get(at).map(Launchable::key) else {
            return Ok(());
        };
        match self.hidden.iter().position(|h| *h == key) {
            Some(i) => {
                self.hidden.remove(i);
            }
            None => self.hidden.push(key),
        }
        let text: String = self.hidden.iter().map(|h| format!("{h}\n")).collect();
        slot_store::atomic_write(&hidden_path(root), text.as_bytes())
    }

    pub fn swapped_at(&self, at: usize, choosing: bool) -> usize {
        let from = self.rows(choosing);
        let to = self.rows(!choosing);
        let Some(app) = from.get(at) else {
            return 0;
        };
        let place = self.listed.iter().position(|a| a == *app).unwrap_or(0);
        let before = self.listed[..place]
            .iter()
            .filter(|a| !choosing || self.is_shown(a))
            .count();
        before.min(to.len().saturating_sub(1))
    }

    pub fn message(&self) -> Option<&'static str> {
        (!self.listed.is_empty() && self.rows(false).is_empty()).then_some(NONE_SHOWN)
    }

    pub fn launch(&self, app: &Launchable) {
        if let Some(launcher) = &self.launcher {
            launcher.launch(app);
        }
    }
}
