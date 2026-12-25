use std::path::{Path, PathBuf};

use crate::atomic::{atomic_write, sync_dir};
use crate::core::Core;
use crate::platform::Platform;

pub const RING_MAX: usize = 10;

const STATE_EXT: &str = "state";
const THUMB_EXT: &str = "png";
const RESUME: &str = "resume";
const REFUSED: &str = "resume-refused";
pub const BACKUP_DIR: &str = "Backup";
const STATES_DIR: &str = "States";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StateEntry {
    pub slot: usize,
    pub stamp: String,
    pub state: PathBuf,
    pub thumb: PathBuf,
}

pub struct StateRing {
    dir: PathBuf,
}

impl StateRing {
    pub fn new(root: &Path, platform: Platform, core: Core, stem: &str) -> Self {
        StateRing {
            dir: root
                .join(STATES_DIR)
                .join(platform.dir_name())
                .join(core.as_str())
                .join(stem),
        }
    }

    pub fn push(&self, state: &[u8], thumb_png: &[u8], stamp: &str) -> std::io::Result<()> {
        let entries = self.list()?;
        let slot = if entries.len() < RING_MAX {
            (0..RING_MAX)
                .find(|n| entries.iter().all(|e| e.slot != *n))
                .unwrap_or(0)
        } else {
            entries.last().map_or(0, |e| e.slot)
        };
        let name = slot_name(slot, stamp);
        atomic_write(&self.path(&name, THUMB_EXT), thumb_png)?;
        atomic_write(&self.path(&name, STATE_EXT), state)?;
        self.evict()
    }

    pub fn list(&self) -> std::io::Result<Vec<StateEntry>> {
        let dir = match std::fs::read_dir(&self.dir) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };

        let mut entries = Vec::new();
        for entry in dir {
            let path = entry?.path();
            if path.extension().and_then(|e| e.to_str()) != Some(STATE_EXT) {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some((slot, stamp)) = parse_slot_name(name) else {
                continue;
            };
            entries.push(StateEntry {
                slot,
                thumb: self.path(name, THUMB_EXT),
                state: self.path(name, STATE_EXT),
                stamp: stamp.to_string(),
            });
        }
        entries.sort_by(|a, b| b.stamp.cmp(&a.stamp));
        Ok(entries)
    }

    pub fn find(&self, stamp: &str) -> std::io::Result<StateEntry> {
        if !is_stamp(stamp) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("not a state stamp: {stamp}"),
            ));
        }
        self.list()?
            .into_iter()
            .find(|e| e.stamp == stamp)
            .ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, format!("no state at {stamp}"))
            })
    }

    pub fn read(&self, stamp: &str) -> std::io::Result<(Vec<u8>, Vec<u8>)> {
        let entry = self.find(stamp)?;
        let state = std::fs::read(&entry.state)?;
        let thumb = std::fs::read(&entry.thumb).unwrap_or_default();
        Ok((state, thumb))
    }

    pub fn remove(&self, stamp: &str) -> std::io::Result<()> {
        let entry = self.find(stamp)?;
        std::fs::remove_file(&entry.state)?;
        let _ = std::fs::remove_file(&entry.thumb);
        Ok(())
    }

    pub fn write_resume(&self, state: &[u8]) -> std::io::Result<()> {
        atomic_write(&self.path(RESUME, STATE_EXT), state)
    }

    pub fn read_resume(&self) -> std::io::Result<Option<Vec<u8>>> {
        match std::fs::read(self.path(RESUME, STATE_EXT)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn has_resume(&self) -> bool {
        self.path(RESUME, STATE_EXT).is_file()
    }

    pub fn retire_resume(&self, stamp: &str) -> std::io::Result<Option<PathBuf>> {
        let from = self.path(RESUME, STATE_EXT);
        if !from.exists() {
            return Ok(None);
        }
        let to = self.free_refused(stamp);
        std::fs::rename(&from, &to)?;
        sync_dir(&to);
        Ok(Some(to))
    }

    fn free_refused(&self, stamp: &str) -> PathBuf {
        let base = format!("{REFUSED}-{stamp}");
        let first = self.path(&base, STATE_EXT);
        if !first.exists() {
            return first;
        }
        (2u32..)
            .map(|n| self.path(&format!("{base}-{n}"), STATE_EXT))
            .find(|p| !p.exists())
            .unwrap_or(first)
    }

    fn evict(&self) -> std::io::Result<()> {
        for old in self.list()?.into_iter().skip(RING_MAX) {
            std::fs::remove_file(&old.state)?;
            let _ = std::fs::remove_file(&old.thumb);
        }
        Ok(())
    }

    fn path(&self, stem: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{stem}.{ext}"))
    }

    fn rename_legacy(&self) -> std::io::Result<usize> {
        let mut legacy: Vec<String> = std::fs::read_dir(&self.dir)?
            .flatten()
            .filter_map(|e| legacy_stamp(&e.path()))
            .collect();
        if legacy.is_empty() {
            return Ok(0);
        }
        legacy.sort();
        let taken: Vec<usize> = self.list()?.iter().map(|e| e.slot).collect();
        let free: Vec<usize> = (0..RING_MAX).filter(|n| !taken.contains(n)).collect();
        let keep = legacy.len().saturating_sub(free.len());
        for stamp in &legacy[..keep] {
            std::fs::remove_file(self.path(stamp, STATE_EXT))?;
            let _ = std::fs::remove_file(self.path(stamp, THUMB_EXT));
        }
        let mut moved = 0;
        for (stamp, slot) in legacy[keep..].iter().zip(free) {
            let name = slot_name(slot, stamp);
            let thumb = self.path(stamp, THUMB_EXT);
            if thumb.is_file() {
                std::fs::rename(&thumb, self.path(&name, THUMB_EXT))?;
            }
            std::fs::rename(self.path(stamp, STATE_EXT), self.path(&name, STATE_EXT))?;
            moved += 1;
        }
        sync_dir(&self.path(RESUME, STATE_EXT));
        Ok(moved)
    }
}

fn slot_name(slot: usize, stamp: &str) -> String {
    format!("{slot}_{stamp}")
}

fn parse_slot_name(name: &str) -> Option<(usize, &str)> {
    let (slot, stamp) = name.split_once('_')?;
    let [digit] = slot.as_bytes() else {
        return None;
    };
    let slot = digit.checked_sub(b'0').filter(|d| *d <= 9)? as usize;
    (slot < RING_MAX && is_stamp(stamp)).then_some((slot, stamp))
}

fn legacy_stamp(path: &Path) -> Option<String> {
    if path.extension().and_then(|e| e.to_str()) != Some(STATE_EXT) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    is_stamp(stem).then(|| stem.to_string())
}

fn ring_dirs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let level = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default()
    };
    for platform in level(&root.join(STATES_DIR)) {
        for core in level(&platform) {
            out.extend(level(&core));
        }
    }
    out
}

fn has_legacy(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .map(|d| d.flatten().any(|e| legacy_stamp(&e.path()).is_some()))
        .unwrap_or(false)
}

fn back_up(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            back_up(&src, &dst)?;
        } else if !dst.exists() {
            atomic_write(&dst, &std::fs::read(&src)?)?;
        }
    }
    Ok(())
}

pub fn migrate_state_names(root: &Path) -> std::io::Result<usize> {
    let dirs: Vec<PathBuf> = ring_dirs(root)
        .into_iter()
        .filter(|d| has_legacy(d))
        .collect();
    if dirs.is_empty() {
        return Ok(0);
    }
    back_up(
        &root.join(STATES_DIR),
        &root.join(BACKUP_DIR).join(STATES_DIR),
    )?;
    let mut moved = 0;
    for dir in dirs {
        moved += StateRing { dir }.rename_legacy()?;
    }
    Ok(moved)
}

pub fn is_stamp(s: &str) -> bool {
    const SHAPE: &[u8] = b"0000-00-00_00-00-00";
    s.len() == SHAPE.len()
        && s.bytes().zip(SHAPE).all(|(c, shape)| match shape {
            b'0' => c.is_ascii_digit(),
            _ => c == *shape,
        })
}
