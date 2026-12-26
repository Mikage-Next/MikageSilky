//! The files beside a game's archives, from a folder on disk or from a disc
//! image.
//!
//! A game is one flat folder: the program, `Patch.xml` or `FileInfo.xml`
//! and the archives. Package discs carry that folder ready made (`image`)
//! next to the installer, so an image opens like the installed game.
//! Lookups ignore case, as on Windows.

use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::iso::{self, Image};

/// Where the files are.
pub enum GameFiles {
    Dir(PathBuf),
    /// Folder `dir` (a node) of an image.
    Image {
        image: Image,
        dir: usize,
    },
}

/// An open file of a game.
pub enum GameFile {
    Disk(File),
    Image(iso::FileReader),
}

impl GameFile {
    /// Length in bytes.
    pub fn len(&self) -> io::Result<u64> {
        match self {
            GameFile::Disk(f) => Ok(f.metadata()?.len()),
            GameFile::Image(f) => Ok(f.len()),
        }
    }

    pub fn is_empty(&self) -> io::Result<bool> {
        Ok(self.len()? == 0)
    }
}

impl Read for GameFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            GameFile::Disk(f) => f.read(buf),
            GameFile::Image(f) => f.read(buf),
        }
    }
}

impl Seek for GameFile {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match self {
            GameFile::Disk(f) => f.seek(to),
            GameFile::Image(f) => f.seek(to),
        }
    }
}

impl GameFiles {
    /// `path` is a game folder or a disc image (told by its content, not
    /// its name). In an image the game is the first folder, going down
    /// level by level, that holds a script archive or a file list.
    pub fn open(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::Dir(path.to_path_buf()));
        }
        let image = Image::open(path)?;
        let dir = game_folder(&image)
            .ok_or_else(|| Error::NotFound(format!("no Silky's archives in {}", path.display())))?;
        Ok(Self::Image { image, dir })
    }

    /// A path to show for a file: on disk its own, in an image the image's
    /// with the file's after it.
    fn path_of(&self, name: &str) -> PathBuf {
        match self {
            Self::Dir(dir) => dir.join(name),
            Self::Image { image, .. } => image.path().join(name),
        }
    }

    /// Opens a file of the game folder, with the path to show for it.
    pub fn open_file(&self, name: &str) -> Result<Option<(PathBuf, GameFile)>> {
        Ok(match self {
            Self::Dir(dir) => match find_file(dir, name) {
                Some(path) => {
                    let file = File::open(&path)?;
                    Some((path, GameFile::Disk(file)))
                }
                None => None,
            },
            Self::Image { image, dir } => match image.child(*dir, name) {
                Some(node) if !image.nodes[node].is_dir => Some((
                    self.path_of(&image.nodes[node].name),
                    GameFile::Image(image.open_file(node)?),
                )),
                _ => None,
            },
        })
    }

    pub fn exists(&self, name: &str) -> bool {
        match self {
            Self::Dir(dir) => find_file(dir, name).is_some(),
            Self::Image { image, dir } => image
                .child(*dir, name)
                .is_some_and(|n| !image.nodes[n].is_dir),
        }
    }

    /// A whole file, if the folder has it.
    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let Some((_, mut file)) = self.open_file(name)? else {
            return Ok(None);
        };
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        Ok(Some(data))
    }
}

fn game_folder(image: &Image) -> Option<usize> {
    let mut queue = VecDeque::from([0]);
    while let Some(dir) = queue.pop_front() {
        let kids = &image.nodes[dir].children;
        let has = |name: &str| {
            image
                .child(dir, name)
                .is_some_and(|n| !image.nodes[n].is_dir)
        };
        if has("script.arc") || has("Patch.xml") || has("FileInfo.xml") {
            return Some(dir);
        }
        queue.extend(kids.iter().filter(|&&n| image.nodes[n].is_dir));
    }
    None
}

/// Finds a file in `dir` ignoring ASCII case (the games come from Windows).
fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
}
