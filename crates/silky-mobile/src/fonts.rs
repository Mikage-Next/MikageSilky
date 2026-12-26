//! Fonts for the message text: the user's own from `fonts/` in the app's
//! folder, then the system's for the language.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use silky_runtime::text::{Face, TextRenderer};
use silky_runtime::Language;

#[cfg(target_os = "ios")]
use crate::coretext::CoreTextFace;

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

/// Loads a game's fonts for a language; `None` when there are none (the
/// text is then not shown) or none can be read. With one of `fonts/`
/// chosen: that file, then up to two of the system's. Else every file in
/// `fonts/`, or the system's without any that can be used.
pub fn load(data: &Path, lang: Language, chosen: Option<&str>) -> Option<TextRenderer> {
    let own = own(data);
    let chosen = own
        .iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == chosen && chosen.is_some());
    let mut faces = Vec::new();
    if let Some(file) = chosen {
        faces.extend(face(file));
    } else {
        faces.extend(own.iter().filter_map(|f| face(f)));
        if !faces.is_empty() {
            return renderer(faces);
        }
    }
    faces.extend(system_two(lang));
    renderer(faces)
}

/// The fonts of the app's own screens: the system's first, so that a game
/// font with few letters leaves the names readable.
pub fn load_pages(data: &Path, lang: Language) -> Option<TextRenderer> {
    let mut faces = system_two(lang);
    faces.extend(own(data).iter().filter_map(|f| face(f)));
    renderer(faces)
}

fn renderer(faces: Vec<Arc<Face>>) -> Option<TextRenderer> {
    if faces.is_empty() {
        eprintln!("no font found: text is not shown");
        return None;
    }
    TextRenderer::with_faces(faces).ok()
}

/// The first two system fonts of the language that can be used.
fn system_two(lang: Language) -> Vec<Arc<Face>> {
    let mut found: Vec<Arc<Face>> = Vec::new();
    for f in system(lang) {
        if !found.iter().any(|g| Arc::ptr_eq(g, &f)) {
            found.push(f);
        }
        if found.len() == 2 {
            break;
        }
    }
    found
}

/// A font, made only once while anything still draws with it: the pages and
/// the game mostly use the same ones.
fn cached(key: &Path, make: impl FnOnce() -> Option<Face>) -> Option<Arc<Face>> {
    static READ: Mutex<Vec<(PathBuf, Weak<Face>)>> = Mutex::new(Vec::new());
    let mut read = READ.lock().unwrap_or_else(PoisonError::into_inner);
    read.retain(|(_, f)| f.strong_count() > 0);
    let known = read.iter().find(|(p, _)| p == key);
    if let Some(f) = known.and_then(|(_, f)| f.upgrade()) {
        return Some(f);
    }
    let f = Arc::new(make()?);
    read.push((key.to_path_buf(), Arc::downgrade(&f)));
    Some(f)
}

/// A font file; `None` if it cannot be read or draws nothing.
fn face(file: &Path) -> Option<Arc<Face>> {
    cached(file, || {
        let data = std::fs::read(file).ok()?;
        match Face::read(&data) {
            Ok(f) if blank(&f) => {
                eprintln!("{}: the font draws nothing", file.display());
                None
            }
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("{}: {e}", file.display());
                None
            }
        }
    })
}

/// Whether every one of a few common characters the font has comes out
/// empty, as when its shapes are in a table that is not read.
fn blank(face: &Face) -> bool {
    let mut probes = ['\u{4e00}', 'あ', 'A']
        .into_iter()
        .filter(|&c| face.has(c))
        .peekable();
    probes.peek().is_some() && probes.all(|c| face.rasterize(c, 32.0).1.iter().all(|&a| a == 0))
}

/// The system font files of the language, each read when it is asked for.
#[cfg(not(target_os = "ios"))]
fn system(lang: Language) -> impl Iterator<Item = Arc<Face>> {
    system_files(lang)
        .into_iter()
        .filter(|p| p.is_file())
        .filter_map(|p| face(&p))
}

/// The system fonts of the language, found through Core Text by name, which
/// also draws them.
#[cfg(target_os = "ios")]
fn system(lang: Language) -> impl Iterator<Item = Arc<Face>> {
    // Each name with a character the font is listed for.
    const LATIN: (&str, char) = ("Helvetica", 'A');
    const SC: (&str, char) = ("PingFangSC-Regular", '戏');
    const TC: (&str, char) = ("PingFangTC-Regular", '戲');
    const JA: (&str, char) = ("HiraginoSans-W3", 'ひ');
    const JA_PRO: (&str, char) = ("HiraKakuProN-W3", 'ひ');
    let names: &[(&str, char)] = match lang {
        Language::English => &[LATIN, SC, JA],
        Language::SimplifiedChinese => &[SC, JA],
        Language::TraditionalChinese => &[TC, SC],
        Language::Japanese => &[JA, JA_PRO, SC],
    };
    names.iter().filter_map(|&(name, probe)| {
        cached(Path::new(name), || {
            let font = core_text::font::new_from_name(name, 16.0).ok()?;
            let face = Face::system(Box::new(CoreTextFace::new(font)));
            // Core Text gives another font for a name it does not know.
            face.has(probe).then_some(face)
        })
    })
}

#[cfg(target_os = "android")]
fn system_files(lang: Language) -> Vec<PathBuf> {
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

/// Elsewhere (trying the app on a desktop): fonts that are often there.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn system_files(_lang: Language) -> Vec<PathBuf> {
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
