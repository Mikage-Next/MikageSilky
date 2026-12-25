//! Fonts for the message text: the user's own from `fonts/` in the app's
//! folder, then the system's for the language.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use silky_runtime::text::{Face, TextRenderer};
use silky_runtime::Language;

/// The font files of `fonts/`, by name.
pub fn own(data: &Path) -> Vec<PathBuf> {
    let mut own: Vec<PathBuf> = std::fs::read_dir(data.join("fonts"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "ttf" | "ttc" | "otf" | "otc"
            )
        })
        .collect();
    own.sort();
    own
}

/// Font files in fallback order. With one of `fonts/` chosen: that file,
/// then up to two of the system's. Else every file in `fonts/`, or the
/// system's without any.
pub fn files(data: &Path, lang: Language, chosen: Option<&str>) -> Vec<PathBuf> {
    let own = own(data);
    let chosen = own
        .iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == chosen && chosen.is_some());
    if chosen.is_none() && !own.is_empty() {
        return own;
    }
    let mut found: Vec<PathBuf> = chosen.into_iter().cloned().collect();
    let mut left = 2;
    for p in system(lang) {
        if left > 0 && p.is_file() && !found.contains(&p) {
            found.push(p);
            left -= 1;
        }
    }
    found
}

/// Loads a game's fonts for a language; `None` when there are none (the
/// text is then not shown) or none can be read.
pub fn load(data: &Path, lang: Language, chosen: Option<&str>) -> Option<TextRenderer> {
    read(&files(data, lang, chosen))
}

/// The fonts of the app's own screens: the system's first, so that a game
/// font with few letters leaves the names readable.
pub fn load_pages(data: &Path, lang: Language) -> Option<TextRenderer> {
    let mut files: Vec<PathBuf> = system(lang)
        .into_iter()
        .filter(|p| p.is_file())
        .take(2)
        .collect();
    files.extend(own(data));
    read(&files)
}

fn read(files: &[PathBuf]) -> Option<TextRenderer> {
    let faces: Vec<Arc<Face>> = files.iter().filter_map(|f| face(f)).collect();
    if faces.is_empty() {
        eprintln!("no font found: text is not shown");
        return None;
    }
    TextRenderer::with_faces(faces).ok()
}

/// A font file, read only once while anything still draws with it: the
/// pages and the game mostly use the same ones.
fn face(file: &Path) -> Option<Arc<Face>> {
    static READ: Mutex<Vec<(PathBuf, Weak<Face>)>> = Mutex::new(Vec::new());
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    read.retain(|(_, f)| f.strong_count() > 0);
    let known = read.iter().find(|(p, _)| p == file);
    if let Some(f) = known.and_then(|(_, f)| f.upgrade()) {
        return Some(f);
    }
    let data = std::fs::read(file).ok()?;
    match Face::read(&data) {
        Ok(f) => {
            let f = Arc::new(f);
            read.push((file.to_path_buf(), Arc::downgrade(&f)));
            Some(f)
        }
        Err(e) => {
            eprintln!("{}: {e}", file.display());
            None
        }
    }
}

#[cfg(target_os = "android")]
fn system(lang: Language) -> Vec<PathBuf> {
    let cjk = [
        "NotoSansCJK-Regular.ttc",
        "NotoSansCJKjp-Regular.otf",
        "NotoSansSC-Regular.otf",
        "NotoSansJP-Regular.otf",
        "DroidSansFallbackFull.ttf",
        "DroidSansFallback.ttf",
    ];
    let mut names = Vec::new();
    if lang == Language::English {
        names.push("Roboto-Regular.ttf");
    }
    names.extend(cjk);
    names.push("Roboto-Regular.ttf");
    names
        .into_iter()
        .map(|n| Path::new("/system/fonts").join(n))
        .collect()
}

/// The files of the system fonts the language would use, found through
/// Core Text by name, then by looking through the system's font folder.
#[cfg(target_os = "ios")]
fn system(lang: Language) -> Vec<PathBuf> {
    let names: &[&str] = match lang {
        Language::English => &["Helvetica", "PingFangSC-Regular", "HiraginoSans-W3"],
        Language::SimplifiedChinese => &["PingFangSC-Regular", "HiraginoSans-W3"],
        Language::TraditionalChinese => &["PingFangTC-Regular", "PingFangSC-Regular"],
        Language::Japanese => &["HiraginoSans-W3", "HiraKakuProN-W3", "PingFangSC-Regular"],
    };
    let mut found: Vec<PathBuf> = names
        .iter()
        .filter_map(|n| {
            let font = core_text::font::new_from_name(n, 16.0).ok()?;
            font.url()?.to_path()
        })
        .collect();
    let mut all = Vec::new();
    walk(Path::new("/System/Library/Fonts"), &mut all, 0);
    for key in ["PingFang", "Hiragino", "ヒラギノ"] {
        found.extend(
            all.iter()
                .filter(|p| p.to_string_lossy().contains(key))
                .cloned(),
        );
    }
    found
}

#[cfg(target_os = "ios")]
fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() && depth < 3 {
            walk(&p, out, depth + 1);
        } else {
            out.push(p);
        }
    }
}

/// Elsewhere (trying the app on a desktop): fonts that are often there.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn system(_lang: Language) -> Vec<PathBuf> {
    [
        r"C:\Windows\Fonts\msgothic.ttc",
        r"C:\Windows\Fonts\msyh.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .map(PathBuf::from)
    .into()
}
