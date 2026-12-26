//! Copying games into the app's folder, on a thread each. The system's
//! file picker gives a [`Source`]; a copy goes to a hidden folder first and
//! gets its name once it is whole and opens as a game.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use silky_format::game::Game;

/// What a picked folder or file holds.
pub struct Item {
    /// Its path under the picked folder, `/` between the parts; for a
    /// picked file, its name.
    pub path: String,
    pub size: u64,
}

/// Something the user picked, read from the import's own thread.
pub trait Source: Send {
    /// The files in it.
    fn items(&mut self) -> std::io::Result<Vec<Item>>;
    fn open(&mut self, item: &Item) -> std::io::Result<Box<dyn Read>>;
}

/// Why a copy did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// A disc image of a kind that is not read, or an archive.
    Kind,
    /// Copied, but nothing in it opens as a game.
    NotAGame,
    /// The app already has a game of that name.
    Exists,
    /// It needs this many bytes more than there are.
    Space(u64),
    /// The system's words.
    Io(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Listing the files, before the first byte.
    Reading,
    Copying,
    Done,
    Failed(Failure),
}

/// How one copy stands, for the screen.
#[derive(Debug, Clone)]
pub struct Import {
    pub id: u64,
    /// The name of the folder or file, as picked.
    pub name: String,
    pub done: u64,
    pub total: u64,
    pub state: State,
    /// Milliseconds since the first byte.
    pub elapsed_ms: u64,
}

struct Job {
    id: u64,
    name: String,
    done: AtomicU64,
    total: AtomicU64,
    cancel: AtomicBool,
    state: Mutex<State>,
    started: Mutex<Option<std::time::Instant>>,
}

/// The copies going on, and those the screen has not cleared yet.
#[derive(Default)]
pub struct Imports {
    jobs: Vec<Arc<Job>>,
    next: u64,
}

/// Name of the folder unfinished copies are in.
pub const PART: &str = ".adding";

impl Imports {
    /// Starts copying what was picked, under `name`, into `data`.
    pub fn start(&mut self, data: &Path, name: String, source: Box<dyn Source>) {
        self.next += 1;
        let job = Arc::new(Job {
            id: self.next,
            name,
            done: AtomicU64::new(0),
            total: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            state: Mutex::new(State::Reading),
            started: Mutex::new(None),
        });
        self.jobs.push(job.clone());
        let data = data.to_path_buf();
        std::thread::spawn(move || {
            let part = data.join(PART).join(job.id.to_string());
            let r = copy(&job, &data, &part, source);
            let _ = fs::remove_dir_all(&part);
            *job.state.lock().unwrap() = match r {
                Ok(()) => State::Done,
                Err(f) => State::Failed(f),
            };
        });
    }

    /// Every copy, oldest first.
    pub fn list(&self) -> Vec<Import> {
        self.jobs
            .iter()
            .map(|j| Import {
                id: j.id,
                name: j.name.clone(),
                done: j.done.load(Ordering::Relaxed),
                total: j.total.load(Ordering::Relaxed),
                state: j.state.lock().unwrap().clone(),
                elapsed_ms: j
                    .started
                    .lock()
                    .unwrap()
                    .map_or(0, |t| t.elapsed().as_millis() as u64),
            })
            .collect()
    }

    /// Whether a copy is still going on.
    pub fn busy(&self) -> bool {
        self.jobs
            .iter()
            .any(|j| matches!(*j.state.lock().unwrap(), State::Reading | State::Copying))
    }

    /// Stops a copy, if it is still going on, and takes it off the list.
    pub fn remove(&mut self, id: u64) {
        self.jobs.retain(|j| {
            if j.id == id {
                j.cancel.store(true, Ordering::Relaxed);
            }
            j.id != id
        });
    }
}

/// Removes what copies left behind when the app was closed on them.
pub fn clean(data: &Path) {
    let _ = fs::remove_dir_all(data.join(PART));
}

fn io(e: std::io::Error) -> Failure {
    Failure::Io(e.to_string())
}

fn copy(job: &Job, data: &Path, part: &Path, mut source: Box<dyn Source>) -> Result<(), Failure> {
    let ext = Path::new(&job.name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    const OTHER: [&str; 10] = [
        "mdf", "mds", "bin", "cue", "nrg", "ccd", "zip", "rar", "7z", "chd",
    ];
    if OTHER.contains(&ext.as_str()) {
        return Err(Failure::Kind);
    }
    let name = safe(&job.name).ok_or(Failure::NotAGame)?;
    if name == "saves" || name == "fonts" || data.join(&name).exists() {
        return Err(Failure::Exists);
    }
    let items = source.items().map_err(io)?;
    let total: u64 = items.iter().map(|i| i.size).sum();
    job.total.store(total, Ordering::Relaxed);
    if let Some(free) = free_space(data) {
        if free < total {
            return Err(Failure::Space(total - free));
        }
    }
    *job.started.lock().unwrap() = Some(std::time::Instant::now());
    *job.state.lock().unwrap() = State::Copying;
    // A folder keeps its files under its name; a picked file is one item.
    let root = part.join(&name);
    let single = items.len() == 1 && items[0].path == job.name;
    fs::create_dir_all(part).map_err(io)?;
    let mut buf = vec![0u8; 1 << 20];
    for item in &items {
        let to = if single {
            root.clone()
        } else {
            let mut to = root.clone();
            for p in item.path.split('/') {
                to.push(safe(p).ok_or(Failure::NotAGame)?);
            }
            to
        };
        if let Some(dir) = to.parent() {
            fs::create_dir_all(dir).map_err(io)?;
        }
        let mut from = source.open(item).map_err(io)?;
        let mut out = fs::File::create(&to).map_err(io)?;
        loop {
            if job.cancel.load(Ordering::Relaxed) {
                return Err(Failure::Io("stopped".into()));
            }
            let n = match from.read(&mut buf) {
                Ok(n) => n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(io(e)),
            };
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(io)?;
            job.done.fetch_add(n as u64, Ordering::Relaxed);
        }
    }
    let game = find(&root).ok_or(Failure::NotAGame)?;
    fs::rename(game, data.join(&name)).map_err(io)
}

/// The game in what was copied: itself, or the one folder in it that opens
/// as one (a folder around the game's own).
fn find(root: &Path) -> Option<PathBuf> {
    if Game::open(root).is_ok() {
        return Some(root.to_path_buf());
    }
    let mut dirs = fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && Game::open(p).is_ok());
    let first = dirs.next()?;
    dirs.next().is_none().then_some(first)
}

/// A name that stays inside its folder and is not hidden.
fn safe(name: &str) -> Option<String> {
    let ok = !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', '\0']);
    ok.then(|| name.to_string())
}

/// Bytes free for the app where `path` is.
#[cfg(unix)]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: the path is a C string and the result is only read when the
    // call filled it.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(path.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

#[cfg(not(unix))]
pub fn free_space(_path: &Path) -> Option<u64> {
    None
}

/// A folder or file the app can read by its path.
pub struct Local {
    pub path: PathBuf,
}

impl Source for Local {
    fn items(&mut self) -> std::io::Result<Vec<Item>> {
        let mut items = Vec::new();
        if self.path.is_dir() {
            walk(&self.path, "", &mut items)?;
        } else {
            items.push(Item {
                path: self
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                size: fs::metadata(&self.path)?.len(),
            });
        }
        Ok(items)
    }

    fn open(&mut self, item: &Item) -> std::io::Result<Box<dyn Read>> {
        let path = if self.path.is_dir() {
            self.path.join(&item.path)
        } else {
            self.path.clone()
        };
        Ok(Box::new(fs::File::open(path)?))
    }
}

fn walk(dir: &Path, under: &str, items: &mut Vec<Item>) -> std::io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = format!("{under}{name}");
        let meta = e.metadata()?;
        if meta.is_dir() {
            walk(&e.path(), &format!("{path}/"), items)?;
        } else {
            items.push(Item {
                path,
                size: meta.len(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("silky-import-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn finish(data: &Path, name: &str, path: PathBuf) -> State {
        let mut im = Imports::default();
        im.start(data, name.into(), Box::new(Local { path }));
        while im.busy() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let s = im.list().remove(0).state;
        s
    }

    #[test]
    fn other_images_are_refused_before_copying() {
        let d = dir("kind");
        let f = d.join("disc.mdf");
        fs::write(&f, b"x").unwrap();
        let data = dir("kind-data");
        assert_eq!(finish(&data, "disc.mdf", f), State::Failed(Failure::Kind));
        assert!(!data.join("disc.mdf").exists());
    }

    #[test]
    fn a_folder_that_is_no_game_leaves_nothing_behind() {
        let d = dir("nogame").join("Holiday");
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("a/b/c.txt"), b"hello").unwrap();
        let data = dir("nogame-data");
        assert_eq!(
            finish(&data, "Holiday", d),
            State::Failed(Failure::NotAGame)
        );
        assert!(!data.join("Holiday").exists());
        assert_eq!(fs::read_dir(data.join(PART)).unwrap().count(), 0);
    }

    #[test]
    fn a_name_that_is_taken_is_kept() {
        let data = dir("taken-data");
        fs::create_dir_all(data.join("Game")).unwrap();
        let d = dir("taken").join("Game");
        fs::create_dir_all(&d).unwrap();
        assert_eq!(finish(&data, "Game", d), State::Failed(Failure::Exists));
    }

    #[test]
    fn names_cannot_leave_the_folder() {
        assert_eq!(safe(".."), None);
        assert_eq!(safe("a/b"), None);
        assert_eq!(
            safe("ふゆから、くるる。"),
            Some("ふゆから、くるる。".into())
        );
    }
}
