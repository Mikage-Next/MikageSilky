//! The app's words, in English and Simplified Chinese.

use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local};
use silky_runtime::save::Kind;
use silky_runtime::Language;

/// The app's own language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

/// One string in both languages.
#[derive(Clone, Copy)]
pub struct S(&'static str, &'static str);

impl Lang {
    /// The language for the system's first one.
    pub fn of_system(tag: &str) -> Self {
        if tag.to_ascii_lowercase().starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }

    pub fn t(self, s: S) -> &'static str {
        match self {
            Lang::En => s.0,
            Lang::Zh => s.1,
        }
    }
}

pub const APP: S = S("Silky Player", "Silky Player");
pub const ADD_GAMES: S = S("Add games", "添加游戏");
pub const CONTINUE: S = S("Continue", "继续");
pub const PLAY: S = S("Play", "开始游戏");
pub const PLAY_SHORT: S = S("Play", "开始");
pub const TITLE_MENU: S = S("Title menu", "标题画面");
pub const NOT_STARTED: S = S("Not started", "尚未开始");
pub const TEXT_LANGUAGE: S = S("Text language", "文字语言");
pub const SAVES: S = S("Saves", "存档");
pub const NO_SAVES: S = S("Nothing is saved yet", "还没有存档");
pub const STORAGE: S = S("Storage", "占用空间");
pub const REMOVE_GAME: S = S("Remove game", "移除游戏");
pub const SAVES_STAY: S = S("Your saves stay on the device", "存档会保留在设备上");
pub const REMOVE: S = S("Remove", "移除");
pub const KEEP: S = S("Keep", "保留");
pub const QUICK_SAVE: S = S("Quick save", "快速存档");
pub const AUTO_SAVE: S = S("Auto save", "自动存档");

pub const CHOOSE_ANY: S = S("Choose a folder or disc image", "选择文件夹或光盘镜像");
pub const CHOOSE_ANY_SUB: S = S(
    "The game’s folder, or an .iso of its disc",
    "游戏的目录，或光盘的 .iso",
);
pub const CHOOSE_FOLDER: S = S("Choose a folder", "选择文件夹");
pub const CHOOSE_FOLDER_SUB: S = S("The game’s folder", "游戏的目录");
pub const CHOOSE_FILE: S = S("Choose a disc image", "选择光盘镜像");
pub const CHOOSE_FILE_SUB: S = S("An .iso of its disc", "光盘的 .iso");
pub const COPY_PC: S = S("Copy from a computer", "从电脑复制");
pub const BEING_ADDED: S = S("Being added", "正在添加");
pub const LOOKING: S = S("Looking at the files…", "正在查看文件…");
pub const READY: S = S("Ready to play", "可以开始了");
pub const BAD_KIND: S = S(
    "This kind of disc image can’t be read. Convert it to .iso and add it again.",
    "无法读取这种光盘镜像。请转换成 .iso 后重新添加。",
);
pub const NOT_A_GAME: S = S(
    "No Silky Engine game was found in it.",
    "里面没有找到 Silky 引擎的游戏。",
);
pub const EXISTS: S = S(
    "There is already a game with this name.",
    "已有同名的游戏。",
);
pub const COPY_FAILED: S = S("The copy failed", "复制失败");

pub const SETTINGS: S = S("Settings", "设置");
pub const SIDE: S = S("Buttons beside the picture", "画面旁的按钮");
pub const LEFT: S = S("Left", "左侧");
pub const RIGHT: S = S("Right", "右侧");
pub const HIDDEN: S = S("Hidden", "隐藏");
pub const THREE_FINGERS: S = S("Three-finger tap opens the menu", "三指点按打开菜单");
pub const GESTURES: S = S("Gestures", "手势");
pub const TWO_FINGER: S = S("Two-finger tap", "双指点按");
pub const TWO_FINGER_SUB: S = S(
    "Back: hides the text or closes a screen",
    "返回：隐藏对话框或关闭画面",
);
pub const SWIPE: S = S("Swipe down", "下滑");
pub const SWIPE_SUB: S = S("Opens the log", "打开回想");
pub const TEXT: S = S("Text", "文字");
pub const GAME_FONT: S = S("Game font", "游戏字体");
pub const APP_LANGUAGE: S = S("App language", "应用语言");
pub const SYSTEM: S = S("System", "跟随系统");
pub const LICENCES: S = S("Licences", "许可证");
pub const VERSION: S = S("Version", "版本");
pub const FONT_HINT: S = S(
    "Font files in the app’s fonts folder are listed here.",
    "应用目录 fonts 文件夹里的字体文件会列在这里。",
);

pub const FIRST_TITLE: S = S("Bring your own games", "添加你自己的游戏");
pub const FIRST_TEXT: S = S(
    "Silky Player runs Silky Engine games from your own copies. Pick a game’s folder, or an .iso of its disc.",
    "Silky Player 用你自己的游戏文件运行 Silky 引擎的游戏。请选择游戏目录，或光盘的 .iso。",
);
pub const FIRST_COPY: S = S(
    "Silky Player runs Silky Engine games from your own copies. Copy a game’s folder here:",
    "Silky Player 用你自己的游戏文件运行 Silky 引擎的游戏。请把游戏目录复制到：",
);
pub const ADD_A_GAME: S = S("Add a game", "添加游戏");

pub const STOPPED: S = S("The game stopped", "游戏已停止");
pub const STOPPED_TEXT: S = S(
    "It ran into something the player can’t do yet.",
    "遇到了播放器暂时无法处理的内容。",
);
pub const REPORT: S = S("What to report", "报告问题时请附上");
pub const COPY_DETAILS: S = S("Copy details", "复制详情");
pub const COPIED: S = S("Copied", "已复制");

pub const MENU: S = S("Menu", "菜单");
pub const BACK: S = S("Back", "返回");
pub const LOG: S = S("Log", "回想");
pub const SKIP: S = S("Skip", "快进");
pub const TO_GAME: S = S("Back to the game", "回到游戏");
pub const TO_GAME_SUB: S = S("Close this menu", "关闭菜单");
pub const TITLE_MENU_SUB: S = S("Leaves this scene", "离开当前场景");
pub const KEYBOARD: S = S("Keyboard", "键盘");
pub const KEYBOARD_SUB: S = S("Opens by itself for names", "输入名字时会自动打开");
pub const LEAVE: S = S("Leave game", "退出游戏");
pub const NAME: S = S("Name", "名字");
pub const OK: S = S("OK", "确定");
pub const CANCEL: S = S("Cancel", "取消");

pub fn language_name(l: Language) -> &'static str {
    match l {
        Language::English => "English",
        Language::SimplifiedChinese => "简体中文",
        Language::TraditionalChinese => "繁體中文",
        Language::Japanese => "日本語",
    }
}

/// The language's name as said in the app's language.
pub fn language_said(lang: Lang, l: Language) -> &'static str {
    let s = match l {
        Language::English => S("English", "英语"),
        Language::SimplifiedChinese => S("Simplified Chinese", "简体中文"),
        Language::TraditionalChinese => S("Traditional Chinese", "繁体中文"),
        Language::Japanese => S("Japanese", "日语"),
    };
    lang.t(s)
}

pub fn remove_name(lang: Lang, name: &str) -> String {
    match lang {
        Lang::En => format!("Remove {name}?"),
        Lang::Zh => format!("移除《{name}》？"),
    }
}

pub fn save_name(lang: Lang, slot: &str) -> String {
    match Kind::of(slot) {
        Some((Kind::Quick, _)) => lang.t(QUICK_SAVE).to_string(),
        Some((Kind::Auto, _)) => lang.t(AUTO_SAVE).to_string(),
        Some((Kind::Manual, n)) => format!("{} {n}", lang.t(S("Save", "存档"))),
        None => slot.to_string(),
    }
}

/// How a day is called, from today.
enum Day {
    Today,
    Yesterday,
    Weekday(usize),
    Date(u32, u32, Option<i32>),
}

fn day(t: DateTime<Local>, now: DateTime<Local>) -> Day {
    let days = (now.date_naive() - t.date_naive()).num_days();
    match days {
        0 => Day::Today,
        1 => Day::Yesterday,
        2..=6 => Day::Weekday(t.weekday().num_days_from_monday() as usize),
        _ => Day::Date(
            t.day(),
            t.month(),
            (t.year() != now.year()).then_some(t.year()),
        ),
    }
}

const WEEKDAYS: [S; 7] = [
    S("Monday", "星期一"),
    S("Tuesday", "星期二"),
    S("Wednesday", "星期三"),
    S("Thursday", "星期四"),
    S("Friday", "星期五"),
    S("Saturday", "星期六"),
    S("Sunday", "星期日"),
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn date(lang: Lang, d: u32, m: u32, y: Option<i32>) -> String {
    match lang {
        Lang::En => {
            let month = MONTHS[(m as usize + 11) % 12];
            match y {
                Some(y) => format!("{d} {month} {y}"),
                None => format!("{d} {month}"),
            }
        }
        Lang::Zh => match y {
            Some(y) => format!("{y}年{m}月{d}日"),
            None => format!("{m}月{d}日"),
        },
    }
}

pub fn clock(t: SystemTime) -> String {
    DateTime::<Local>::from(t).format("%H:%M").to_string()
}

fn now_and(t: SystemTime) -> (DateTime<Local>, DateTime<Local>) {
    (DateTime::from(t), Local::now())
}

/// A game in the list: "Today at 21:52", "Yesterday", "12 December".
pub fn when(lang: Lang, t: SystemTime) -> String {
    let (at, now) = now_and(t);
    match day(at, now) {
        Day::Today => match lang {
            Lang::En => format!("Today at {}", clock(t)),
            Lang::Zh => format!("今天 {}", clock(t)),
        },
        Day::Yesterday => lang.t(S("Yesterday", "昨天")).to_string(),
        Day::Weekday(w) => lang.t(WEEKDAYS[w]).to_string(),
        Day::Date(d, m, y) => date(lang, d, m, y),
    }
}

/// Under a game's name: "Saved today at 21:52".
pub fn saved(lang: Lang, t: SystemTime) -> String {
    let (at, now) = now_and(t);
    let when = when(lang, t);
    match (lang, day(at, now)) {
        (Lang::En, Day::Today) => format!("Saved today at {}", clock(t)),
        (Lang::En, Day::Yesterday) => "Saved yesterday".into(),
        (Lang::En, Day::Weekday(_)) => format!("Saved on {when}"),
        (Lang::En, Day::Date(..)) => format!("Saved {when}"),
        (Lang::Zh, _) if when.ends_with(|c: char| c.is_ascii_digit()) => format!("{when} 存档"),
        (Lang::Zh, _) => format!("{when}存档"),
    }
}

/// A day and its time, for the save list and the menu.
pub fn when_at(lang: Lang, t: SystemTime) -> String {
    let (at, now) = now_and(t);
    let when = when(lang, t);
    match day(at, now) {
        Day::Today => when,
        _ => match lang {
            Lang::En => format!("{when} at {}", clock(t)),
            Lang::Zh => format!("{when} {}", clock(t)),
        },
    }
}

/// The menu's line under "Leave game".
pub fn last_save(lang: Lang, t: SystemTime) -> String {
    let (at, now) = now_and(t);
    let when = match day(at, now) {
        Day::Today => clock(t),
        _ => when_at(lang, t),
    };
    match lang {
        Lang::En => format!("Last save {when}"),
        Lang::Zh => format!("最后存档 {when}"),
    }
}

/// What the stop page says about the newest save.
pub fn saves_fine(lang: Lang, t: SystemTime) -> String {
    let (at, now) = now_and(t);
    let when = when_at(lang, t);
    match (lang, day(at, now)) {
        (Lang::En, Day::Today) => {
            format!(
                "Your saves are fine; the newest is from today at {}.",
                clock(t)
            )
        }
        (Lang::En, Day::Yesterday) => format!(
            "Your saves are fine; the newest is from yesterday at {}.",
            clock(t)
        ),
        (Lang::En, _) => format!("Your saves are fine; the newest is from {when}."),
        (Lang::Zh, _) => format!("存档没有受影响，最新的是{when}。"),
    }
}

pub fn continue_from(lang: Lang, t: SystemTime) -> String {
    match lang {
        Lang::En => format!("Continue from {}", clock(t)),
        Lang::Zh => format!("从 {} 继续", clock(t)),
    }
}

/// A number of bytes, as in "3.1 GB".
pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 10e9 {
        format!("{:.0} GB", b / 1e9)
    } else if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else {
        format!("{:.0} KB", (b / 1e3).ceil())
    }
}

pub fn needs_space(lang: Lang, bytes: u64) -> String {
    match lang {
        Lang::En => format!("It needs {} more space.", size(bytes)),
        Lang::Zh => format!("还需要 {} 空间。", size(bytes)),
    }
}

/// "1.9 of 3.4 GB, about 2 minutes left".
pub fn progress(lang: Lang, done: u64, total: u64, elapsed_ms: u64) -> String {
    let all = size(total);
    let part = if total >= 1_000_000_000 {
        format!("{:.1}", done as f64 / 1e9)
    } else {
        size(done)
    };
    let mut s = match lang {
        Lang::En => format!("{part} of {all}"),
        Lang::Zh => format!("{part} / {all}"),
    };
    if done > 0 && elapsed_ms > 2000 {
        let left = total.saturating_sub(done) as f64 * elapsed_ms as f64 / done as f64 / 60_000.0;
        let minutes = left.ceil().max(1.0) as u64;
        s += &match lang {
            Lang::En if minutes == 1 => ", about a minute left".to_string(),
            Lang::En => format!(", about {minutes} minutes left"),
            Lang::Zh => format!("，大约还需 {minutes} 分钟"),
        };
    }
    s
}

pub fn free_line(lang: Lang, free: Option<u64>) -> String {
    let keep = lang.t(S(
        "You can leave this screen while games are copied, but keep the app open.",
        "复制时可以离开此页面，但请不要关闭应用。",
    ));
    match (lang, free) {
        (Lang::En, Some(f)) => format!("{} free on this device. {keep}", size(f)),
        (Lang::Zh, Some(f)) => format!("设备剩余 {}。{keep}", size(f)),
        (_, None) => keep.to_string(),
    }
}

/// Where to copy games from a computer, for this system.
pub fn copy_how(lang: Lang, android: bool, hint: &str) -> String {
    if cfg!(target_os = "ios") {
        lang.t(S(
            "In Finder or iTunes, open the iPhone’s Files tab and drop the folder on Silky Player",
            "在访达或 iTunes 中打开 iPhone 的“文件”标签页，把游戏目录拖到 Silky Player 上",
        ))
        .to_string()
    } else if android {
        match lang {
            Lang::En => format!("Over USB, copy the folder to {hint}"),
            Lang::Zh => format!("通过 USB 把游戏目录复制到 {hint}"),
        }
    } else {
        match lang {
            Lang::En => format!("Copy the folder to {hint}"),
            Lang::Zh => format!("把游戏目录复制到 {hint}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_progress() {
        assert_eq!(size(3_100_000_000), "3.1 GB");
        assert_eq!(size(41_000_000_000), "41 GB");
        assert_eq!(
            progress(Lang::En, 1_900_000_000, 3_400_000_000, 150_000),
            "1.9 of 3.4 GB, about 2 minutes left"
        );
    }
}
