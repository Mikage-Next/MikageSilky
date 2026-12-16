//! Fonts for the message text: the user's own from `fonts/` in the app's
//! folder, then the system's for the language.

use std::path::{Path, PathBuf};

use silky_runtime::text::TextRenderer;
use silky_runtime::Language;

/// Font files in fallback order: every file in `fonts/`, then up to two
/// of the system's.
pub fn files(data: &Path, lang: Language) -> Vec<PathBuf> {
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
    if !own.is_empty() {
        return own;
    }
    let mut found = Vec::new();
    for p in system(lang) {
        if p.is_file() && !found.contains(&p) {
            found.push(p);
        }
        if found.len() == 2 {
            break;
        }
    }
    found
}

/// Loads the fonts for a language; `None` when there are none (the text
/// is then not shown) or none can be read.
pub fn load(data: &Path, lang: Language) -> Option<TextRenderer> {
    let data: Vec<Vec<u8>> = files(data, lang)
        .iter()
        .filter_map(|f| std::fs::read(f).ok())
        .collect();
    if data.is_empty() {
        eprintln!("no font found: text is not shown");
        return None;
    }
    TextRenderer::new(&data).ok()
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
