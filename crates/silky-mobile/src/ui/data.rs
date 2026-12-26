//! What the pages show: the games in the app's folder, their saves and
//! their sizes. Anything that reads much is done on a thread.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::SystemTime;

use silky_format::game::Game;
use silky_runtime::save::Saves;
use silky_runtime::Language;

use super::paint::Picture;

/// The size of the picture kept of each game's newest save.
const COVER: (u32, u32) = (640, 360);

pub fn saves_of(data: &Path, game: &str) -> Saves {
    Saves::new(data.join("saves").join(game)).with_cover(COVER)
}

/// The save slots of a game with the time of each, newest first.
pub fn slots(saves: &Saves) -> Vec<(String, SystemTime)> {
    saves
        .list()
        .into_iter()
        .filter_map(|slot| {
            let file = saves.dir().join(format!("{slot}.json"));
            let time = std::fs::metadata(file).and_then(|m| m.modified()).ok()?;
            Some((slot, time))
        })
        .collect()
}

#[derive(Clone, Default)]
pub struct SaveInfo {
    pub newest: Option<SystemTime>,
    pub count: usize,
    /// The picture of the newest save.
    pub cover: Option<Picture>,
}

pub fn save_info(data: &Path, game: &str) -> SaveInfo {
    let saves = saves_of(data, game);
    let slots = slots(&saves);
    let cover = slots.first().and_then(|(slot, _)| {
        // Saves made before covers were kept have only a small picture.
        saves.cover().or_else(|| saves.thumb(slot))
    });
    SaveInfo {
        newest: slots.first().map(|s| s.1),
        count: slots.len(),
        cover: cover.map(Picture::new),
    }
}

/// A game folder or disc image the app offers.
#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub languages: Vec<Language>,
    pub saves: SaveInfo,
}

/// Finds the games: each folder or disc image in the app's folder that
/// opens as a game.
fn scan(data: &Path) -> Vec<Entry> {
    let mut entries: Vec<Entry> = std::fs::read_dir(data)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = if path.is_dir() {
                path.file_name()
            } else {
                path.file_stem()
            };
            let name = name?.to_string_lossy().into_owned();
            if name.starts_with('.') || name == "saves" || name == "fonts" {
                return None;
            }
            let game = Game::open(&path).ok()?;
            Some(Entry {
                saves: save_info(data, &name),
                languages: silky_runtime::assets::languages(&game),
                name,
                path,
            })
        })
        .collect();
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

#[derive(Default)]
pub struct Library {
    pub entries: Vec<Entry>,
    /// Whether a scan has finished: until then nothing is known.
    pub scanned: bool,
    scanning: Option<Receiver<Vec<Entry>>>,
    /// Something changed while a scan ran.
    again: bool,
    /// Games being deleted.
    removing: Vec<(String, Receiver<()>)>,
    pub sizes: Sizes,
}

impl Library {
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    pub fn scan(&mut self, data: &Path) {
        if self.scanning.is_some() {
            self.again = true;
            return;
        }
        let (tx, rx) = channel();
        let data = data.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(scan(&data));
        });
        self.scanning = Some(rx);
    }

    /// Reads one game's saves again, after it was played.
    pub fn refresh(&mut self, data: &Path, name: &str) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.name == name) {
            e.saves = save_info(data, name);
        }
    }

    /// Deletes a game's folder or image; its saves stay.
    pub fn remove(&mut self, name: &str) {
        let Some(i) = self.entries.iter().position(|e| e.name == name) else {
            return;
        };
        let e = self.entries.remove(i);
        self.sizes.known.remove(&e.path);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            // A link to a folder elsewhere is removed, not what it holds.
            let folder = std::fs::symlink_metadata(&e.path).is_ok_and(|m| m.is_dir());
            let r = if folder {
                std::fs::remove_dir_all(&e.path)
            } else {
                std::fs::remove_file(&e.path)
            };
            if let Err(err) = r {
                eprintln!("cannot remove {}: {err}", e.path.display());
            }
            let _ = tx.send(());
        });
        self.removing.push((name.to_string(), rx));
    }

    pub fn busy(&self) -> bool {
        self.scanning.is_some() || !self.removing.is_empty() || !self.sizes.pending.is_empty()
    }

    /// Takes in what the threads finished; whether anything changed.
    pub fn poll(&mut self, data: &Path) -> bool {
        let mut changed = self.sizes.poll();
        let before = self.removing.len();
        self.removing
            .retain(|(_, rx)| matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        if self.removing.len() != before {
            changed = true;
            self.scan(data);
        }
        let Some(rx) = &self.scanning else {
            return changed;
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return changed,
            Ok(mut entries) => {
                let gone: HashSet<&str> = self.removing.iter().map(|r| r.0.as_str()).collect();
                entries.retain(|e| !gone.contains(e.name.as_str()));
                self.entries = entries;
            }
            Err(TryRecvError::Disconnected) => eprintln!("the search for games failed"),
        }
        self.scanned = true;
        self.scanning = None;
        if std::mem::take(&mut self.again) {
            self.scan(data);
        }
        true
    }
}

/// The bytes each game takes, counted once.
#[derive(Default)]
pub struct Sizes {
    known: HashMap<PathBuf, u64>,
    pending: Vec<(PathBuf, Receiver<u64>)>,
}

fn size_of(path: &Path, depth: u32) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    if depth > 8 {
        return 0;
    }
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| size_of(&e.path(), depth + 1))
        .sum()
}

impl Sizes {
    pub fn get(&self, path: &Path) -> Option<u64> {
        self.known.get(path).copied()
    }

    /// Starts counting a game, unless that was done.
    pub fn want(&mut self, path: &Path) {
        if self.known.contains_key(path) || self.pending.iter().any(|p| p.0 == path) {
            return;
        }
        let (tx, rx) = channel();
        let of = path.to_path_buf();
        std::thread::spawn(move || {
            let _ = tx.send(size_of(&of, 0));
        });
        self.pending.push((path.to_path_buf(), rx));
    }

    fn poll(&mut self) -> bool {
        let before = self.pending.len();
        let known = &mut self.known;
        self.pending.retain(|(path, rx)| match rx.try_recv() {
            Ok(n) => {
                known.insert(path.clone(), n);
                false
            }
            Err(e) => e == TryRecvError::Empty,
        });
        self.pending.len() != before
    }
}

/// A line of the save list, read when it first shows.
pub struct SaveRow {
    pub thumb: Option<Picture>,
    /// The message shown when saving, rubies and all.
    pub line: String,
}

/// The save list of one game.
#[derive(Default)]
pub struct SaveList {
    saves: Option<Saves>,
    pub slots: Vec<(String, SystemTime)>,
    rows: HashMap<String, SaveRow>,
}

impl SaveList {
    pub fn open(data: &Path, game: &str) -> Self {
        let saves = saves_of(data, game);
        Self {
            slots: slots(&saves),
            saves: Some(saves),
            rows: HashMap::new(),
        }
    }

    pub fn row(&mut self, slot: &str) -> &SaveRow {
        let saves = &self.saves;
        self.rows.entry(slot.to_string()).or_insert_with(|| {
            let file = saves.as_ref().and_then(|s| s.read(slot).ok());
            let text = file.and_then(|f| f.text).unwrap_or_default();
            SaveRow {
                thumb: saves.as_ref().and_then(|s| s.thumb(slot)).map(Picture::new),
                line: text,
            }
        })
    }
}
