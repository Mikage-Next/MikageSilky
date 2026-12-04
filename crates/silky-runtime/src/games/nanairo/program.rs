//! What なないろリンカネーション shows from its own program file: the
//! window menu (menu resource 105), its key table (accelerator resource
//! 108), the window title (string 101) and the texts of the message window
//! buttons' balloons.
//!
//! Nothing of these texts is kept here: they are read at run time from the
//! program in the game folder, so whatever program the player has is
//! shown as it is. Without a readable program the menu has no labels, the
//! buttons have no balloons and the title is the game's name.
//!
//! The resources are UTF-16. The balloon texts are narrow strings in the
//! program's data, in the Windows code page of the language its resources
//! are marked with. The code that shows a balloon picks the text by the
//! button's number, comparing the number with 0 to 12 in turn and pushing
//! one string for each; that run of comparisons is how the table is
//! found.

use std::path::Path;

/// The game's name, for a window title when the program cannot be read.
pub const FALLBACK_TITLE: &str = "なないろリンカネーション";

/// The menu resource of the release program, its accelerator table and
/// the string with the window title.
const MENU: u16 = 105;
const ACCELERATORS: u16 = 108;
const TITLE_STRING: u16 = 101;

const RT_STRING: u16 = 6;
const RT_MENU: u16 = 4;
const RT_ACCELERATOR: u16 = 9;

/// Number of message window buttons with a balloon.
pub const TIPS: usize = 13;

/// One entry of the window menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    /// A drop-down list.
    Popup {
        label: String,
        items: Vec<MenuEntry>,
    },
    /// A command, by its number.
    Item {
        id: u16,
        label: String,
    },
    Separator,
}

/// A key of the accelerator table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accelerator {
    /// Windows virtual key code.
    pub key: u16,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    /// The command it sends.
    pub command: u16,
}

/// What was read from the program.
#[derive(Debug, Clone, Default)]
pub struct Program {
    pub menu: Option<Vec<MenuEntry>>,
    pub accelerators: Vec<Accelerator>,
    pub title: Option<String>,
    /// The balloon texts by button id.
    pub tips: Option<Vec<String>>,
    /// Texts of the program's dialogs, by dialog and control id.
    pub dialog_texts: Vec<(u16, u16, String)>,
    /// Captions of the program's dialogs.
    pub dialog_captions: Vec<(u16, String)>,
}

impl Program {
    /// Reads the program file; an empty [`Program`] when it is missing or
    /// not a program.
    pub fn read(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|d| Pe::parse(&d).map(|pe| Self::from_pe(&pe)))
            .unwrap_or_default()
    }

    /// The program of a game folder (`nanairo.exe`, any case).
    pub fn of_folder(root: &Path) -> Self {
        let exact = root.join("nanairo.exe");
        let path = if exact.is_file() {
            Some(exact)
        } else {
            std::fs::read_dir(root).ok().and_then(|dir| {
                dir.flatten().map(|e| e.path()).find(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.eq_ignore_ascii_case("nanairo.exe"))
                })
            })
        };
        path.map(|p| Self::read(&p)).unwrap_or_default()
    }

    fn from_pe(pe: &Pe) -> Self {
        let menu = pe
            .resource(RT_MENU, MENU)
            .and_then(|(data, _)| parse_menu(data));
        let accelerators = pe
            .resource(RT_ACCELERATOR, ACCELERATORS)
            .map(|(data, _)| parse_accelerators(data))
            .unwrap_or_default();
        let title = pe
            .resource(RT_STRING, TITLE_STRING / 16 + 1)
            .and_then(|(data, _)| string_in_block(data, (TITLE_STRING % 16) as usize))
            .filter(|s| !s.is_empty());
        // The code page of the language the menu is marked with (all the
        // resources share one).
        let lang = pe.resource(RT_MENU, MENU).map_or(0, |(_, lang)| lang);
        let tips = find_tips(pe).map(|raw| {
            let enc = codepage::to_encoding(code_page(lang)).unwrap_or(encoding_rs::WINDOWS_1252);
            raw.iter()
                .map(|b| enc.decode_without_bom_handling(b).0.into_owned())
                .collect()
        });
        let mut dialog_texts = Vec::new();
        let mut dialog_captions = Vec::new();
        for id in pe.resource_names(RT_DIALOG) {
            if let Some((data, _)) = pe.resource(RT_DIALOG, id) {
                if let Some((caption, controls)) = parse_dialog(data) {
                    if !caption.is_empty() {
                        dialog_captions.push((id, caption));
                    }
                    for (cid, text) in controls {
                        dialog_texts.push((id, cid, text));
                    }
                }
            }
        }
        Self {
            menu,
            accelerators,
            title,
            tips,
            dialog_texts,
            dialog_captions,
        }
    }

    /// The window title: the program's, else the game's name.
    pub fn window_title(&self) -> String {
        self.title
            .clone()
            .unwrap_or_else(|| FALLBACK_TITLE.to_string())
    }

    /// The balloon text of a button, if the program has one.
    pub fn tip(&self, id: i32) -> Option<&str> {
        let i = usize::try_from(id).ok()?;
        self.tips.as_ref()?.get(i).map(|s| s.as_str())
    }

    /// The label of a menu command, if the program has one.
    pub fn label(&self, command: u16) -> Option<&str> {
        fn find(items: &[MenuEntry], command: u16) -> Option<&str> {
            items.iter().find_map(|e| match e {
                MenuEntry::Item { id, label } if *id == command => Some(label.as_str()),
                MenuEntry::Popup { items, .. } => find(items, command),
                _ => None,
            })
        }
        find(self.menu.as_deref()?, command)
    }

    /// A control's text in one of the program's dialogs.
    pub fn dialog_text(&self, dialog: u16, control: u16) -> Option<&str> {
        self.dialog_texts
            .iter()
            .find(|(d, c, _)| *d == dialog && *c == control)
            .map(|(_, _, t)| t.as_str())
    }

    /// The texts of a dialog's controls in their order, with their ids
    /// (0xffff for a text with no id of its own).
    pub fn dialog_texts_of(&self, dialog: u16) -> impl Iterator<Item = (u16, &str)> {
        self.dialog_texts
            .iter()
            .filter(move |(d, _, _)| *d == dialog)
            .map(|(_, c, t)| (*c, t.as_str()))
    }

    /// A dialog's caption.
    pub fn dialog_caption(&self, dialog: u16) -> Option<&str> {
        self.dialog_captions
            .iter()
            .find(|(d, _)| *d == dialog)
            .map(|(_, t)| t.as_str())
    }

    /// The command of a key, from the accelerator table.
    pub fn command_of_key(&self, key: u16, alt: bool, ctrl: bool, shift: bool) -> Option<u16> {
        self.accelerators
            .iter()
            .find(|a| a.key == key && a.alt == alt && a.ctrl == ctrl && a.shift == shift)
            .map(|a| a.command)
    }
}

const RT_DIALOG: u16 = 5;

/// The parts of a PE file this needs: its sections and resources.
struct Pe<'a> {
    data: &'a [u8],
    base: u64,
    /// Virtual address, virtual size, file offset, file size, flags.
    sections: Vec<(u32, u32, u32, u32, u32)>,
    resources: u32,
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

impl<'a> Pe<'a> {
    fn parse(data: &'a [u8]) -> Option<Self> {
        if data.get(..2)? != b"MZ" {
            return None;
        }
        let pe = u32_at(data, 0x3c)? as usize;
        if data.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let count = u16_at(data, pe + 6)? as usize;
        let optional = u16_at(data, pe + 20)? as usize;
        let opt = pe + 24;
        let (base, dirs) = match u16_at(data, opt)? {
            0x10b => (u32_at(data, opt + 28)? as u64, opt + 96),
            0x20b => {
                let lo = u32_at(data, opt + 24)? as u64;
                let hi = u32_at(data, opt + 28)? as u64;
                (lo | hi << 32, opt + 112)
            }
            _ => return None,
        };
        let resources = u32_at(data, dirs + 2 * 8)?;
        let mut sections = Vec::new();
        for i in 0..count {
            let s = opt + optional + 40 * i;
            sections.push((
                u32_at(data, s + 12)?,
                u32_at(data, s + 8)?,
                u32_at(data, s + 20)?,
                u32_at(data, s + 16)?,
                u32_at(data, s + 36)?,
            ));
        }
        Some(Self {
            data,
            base,
            sections,
            resources,
        })
    }

    /// The file offset of a relative virtual address.
    fn offset(&self, rva: u32) -> Option<usize> {
        self.sections
            .iter()
            .find_map(|&(va, vsize, raw, rsize, _)| {
                (va <= rva && rva < va + vsize.max(rsize) && rva - va < rsize)
                    .then(|| (rva - va + raw) as usize)
            })
    }

    /// The entries of a resource directory: id (names are skipped) and
    /// the offset of the entry's target, with its directory flag.
    fn directory(&self, at: u32) -> Vec<(u16, u32, bool)> {
        let Some(root) = self.offset(self.resources) else {
            return Vec::new();
        };
        let d = self.data;
        let dir = root + at as usize;
        let (Some(named), Some(ids)) = (u16_at(d, dir + 12), u16_at(d, dir + 14)) else {
            return Vec::new();
        };
        (0..named as usize + ids as usize)
            .filter_map(|i| {
                let e = dir + 16 + 8 * i;
                let name = u32_at(d, e)?;
                let to = u32_at(d, e + 4)?;
                (name & 0x8000_0000 == 0).then_some((
                    name as u16,
                    to & 0x7fff_ffff,
                    to & 0x8000_0000 != 0,
                ))
            })
            .collect()
    }

    /// The names (ids) of the resources of a type.
    fn resource_names(&self, kind: u16) -> Vec<u16> {
        self.directory(0)
            .into_iter()
            .find(|e| e.0 == kind && e.2)
            .map(|(_, at, _)| self.directory(at).into_iter().map(|e| e.0).collect())
            .unwrap_or_default()
    }

    /// A resource's data (its first language) and its language id.
    fn resource(&self, kind: u16, name: u16) -> Option<(&'a [u8], u16)> {
        let (_, types, _) = self.directory(0).into_iter().find(|e| e.0 == kind && e.2)?;
        let (_, names, _) = self
            .directory(types)
            .into_iter()
            .find(|e| e.0 == name && e.2)?;
        let (lang, entry, dir) = *self.directory(names).first()?;
        if dir {
            return None;
        }
        let root = self.offset(self.resources)?;
        let rva = u32_at(self.data, root + entry as usize)?;
        let size = u32_at(self.data, root + entry as usize + 4)? as usize;
        let at = self.offset(rva)?;
        Some((self.data.get(at..at + size)?, lang))
    }

    /// A NUL-terminated narrow string at a virtual address.
    fn c_string(&self, va: u64) -> Option<&'a [u8]> {
        let rva = u32::try_from(va.checked_sub(self.base)?).ok()?;
        let at = self.offset(rva)?;
        let rest = self.data.get(at..)?;
        let end = rest.iter().take(256).position(|&b| b == 0)?;
        (end > 0).then(|| &rest[..end])
    }
}

/// A UTF-16 string ending in NUL from `at`; the text and the offset after
/// it.
fn utf16z(d: &[u8], mut at: usize) -> Option<(String, usize)> {
    let mut units = Vec::new();
    loop {
        let u = u16_at(d, at)?;
        at += 2;
        if u == 0 {
            break;
        }
        units.push(u);
    }
    Some((String::from_utf16_lossy(&units), at))
}

/// A menu template: popups hold items until one marked as the last.
fn parse_menu(d: &[u8]) -> Option<Vec<MenuEntry>> {
    const POPUP: u16 = 0x10;
    const END: u16 = 0x80;
    const SEPARATOR: u16 = 0x800;
    fn level(d: &[u8], at: &mut usize, depth: u32) -> Option<Vec<MenuEntry>> {
        if depth > 8 {
            return None;
        }
        let mut out = Vec::new();
        loop {
            let flags = u16_at(d, *at)?;
            *at += 2;
            if flags & POPUP != 0 {
                let (label, next) = utf16z(d, *at)?;
                *at = next;
                let items = level(d, at, depth + 1)?;
                out.push(MenuEntry::Popup { label, items });
            } else {
                let id = u16_at(d, *at)?;
                let (label, next) = utf16z(d, *at + 2)?;
                *at = next;
                if flags & SEPARATOR != 0 || (id == 0 && label.is_empty()) {
                    out.push(MenuEntry::Separator);
                } else {
                    out.push(MenuEntry::Item { id, label });
                }
            }
            if flags & END != 0 {
                return Some(out);
            }
        }
    }
    let version = u16_at(d, 0)?;
    if version != 0 {
        return None;
    }
    let mut at = 4 + u16_at(d, 2)? as usize;
    level(d, &mut at, 0)
}

fn parse_accelerators(d: &[u8]) -> Vec<Accelerator> {
    const VIRTKEY: u16 = 0x01;
    const SHIFT: u16 = 0x04;
    const CONTROL: u16 = 0x08;
    const ALT: u16 = 0x10;
    const END: u16 = 0x80;
    let mut out = Vec::new();
    for e in d.chunks_exact(8) {
        let flags = u16::from_le_bytes([e[0], e[1]]);
        let key = u16::from_le_bytes([e[2], e[3]]);
        let command = u16::from_le_bytes([e[4], e[5]]);
        if flags & VIRTKEY != 0 {
            out.push(Accelerator {
                key,
                alt: flags & ALT != 0,
                ctrl: flags & CONTROL != 0,
                shift: flags & SHIFT != 0,
                command,
            });
        }
        if flags & END != 0 {
            break;
        }
    }
    out
}

/// The `index`th of the sixteen counted UTF-16 strings of a string block.
fn string_in_block(d: &[u8], index: usize) -> Option<String> {
    let mut at = 0;
    for i in 0..16 {
        let n = u16_at(d, at)? as usize;
        if i == index {
            let units: Vec<u16> = (0..n)
                .map(|k| u16_at(d, at + 2 + 2 * k))
                .collect::<Option<_>>()?;
            return Some(String::from_utf16_lossy(&units));
        }
        at += 2 + 2 * n;
    }
    None
}

/// An extended dialog template: its caption and its controls' texts by id.
fn parse_dialog(d: &[u8]) -> Option<(String, Vec<(u16, String)>)> {
    // A name or a number (0xffff then the number).
    fn name(d: &[u8], at: usize) -> Option<(String, usize)> {
        match u16_at(d, at)? {
            0xffff => Some((String::new(), at + 4)),
            _ => utf16z(d, at),
        }
    }
    if u16_at(d, 0)? != 1 || u16_at(d, 2)? != 0xffff {
        return None;
    }
    let style = u32_at(d, 12)?;
    let count = u16_at(d, 16)? as usize;
    let mut at = 26;
    let (_, next) = name(d, at)?; // menu
    let (_, next) = name(d, next)?; // class
    let (caption, next) = utf16z(d, next)?;
    at = next;
    const SET_FONT: u32 = 0x40;
    if style & SET_FONT != 0 {
        let (_, next) = utf16z(d, at + 6)?;
        at = next;
    }
    let mut controls = Vec::new();
    for _ in 0..count {
        at = (at + 3) & !3;
        let id = u32_at(d, at + 20)? as u16;
        let (_, next) = name(d, at + 24)?; // class
        let (text, next) = name(d, next)?;
        let extra = u16_at(d, next)? as usize;
        at = next + 2 + extra;
        if !text.is_empty() {
            controls.push((id, text));
        }
    }
    Some((caption, controls))
}

/// The Windows code page of a resource language id: the system code page
/// of its primary language.
fn code_page(lang: u16) -> u16 {
    let primary = lang & 0x3ff;
    match primary {
        0x04 => match lang {
            0x0404 | 0x0c04 | 0x1404 | 0x7c04 => 950,
            _ => 936,
        },
        0x11 => 932,
        0x12 => 949,
        0x1e => 874,
        0x2a => 1258,
        0x05 | 0x0e | 0x15 | 0x18 | 0x1a | 0x1b | 0x1c | 0x24 => 1250,
        0x02 | 0x19 | 0x22 | 0x23 => 1251,
        0x08 => 1253,
        0x1f => 1254,
        0x0d => 1255,
        0x01 => 1256,
        0x25..=0x27 => 1257,
        _ => 1252,
    }
}

/// The balloon texts: the run of comparisons that picks one string for
/// each button number 0 to 12. Each step tests the number (`test r, r`
/// for 0, then `cmp r, n`), jumps to the next step when it differs and
/// pushes the string's address when it matches.
fn find_tips<'a>(pe: &Pe<'a>) -> Option<Vec<&'a [u8]>> {
    const CODE: u32 = 0x20;
    const EXECUTE: u32 = 0x2000_0000;
    let d = pe.data;
    // One step: its pushed address and where the next step starts.
    let step = |at: usize, reg: u8, n: u8| -> Option<(u32, usize)> {
        let mut p = at;
        if n == 0 {
            if *d.get(p)? != 0x85 || *d.get(p + 1)? != 0xc0 | reg << 3 | reg {
                return None;
            }
            p += 2;
        } else {
            if *d.get(p)? != 0x83 || *d.get(p + 1)? != 0xf8 | reg || *d.get(p + 2)? != n {
                return None;
            }
            p += 3;
        }
        let next = match (*d.get(p)?, *d.get(p + 1)?) {
            (0x75, rel) => {
                p += 2;
                p.checked_add_signed(rel as i8 as isize)?
            }
            (0x0f, 0x85) => {
                let rel = u32_at(d, p + 2)? as i32;
                p += 6;
                p.checked_add_signed(rel as isize)?
            }
            _ => return None,
        };
        if *d.get(p)? != 0x68 {
            return None;
        }
        Some((u32_at(d, p + 1)?, next))
    };
    for &(_, _, raw, size, flags) in &pe.sections {
        if flags & (CODE | EXECUTE) == 0 {
            continue;
        }
        let (start, end) = (raw as usize, (raw as usize + size as usize).min(d.len()));
        for at in start..end.saturating_sub(2) {
            let modrm = d[at + 1];
            if d[at] != 0x85 || modrm & 0xc0 != 0xc0 || (modrm >> 3) & 7 != modrm & 7 {
                continue;
            }
            let reg = modrm & 7;
            let mut texts = Vec::new();
            let mut p = at;
            for n in 0..TIPS as u8 {
                let Some((va, next)) = step(p, reg, n) else {
                    break;
                };
                // A jump target counts in file offsets only inside the
                // same section.
                if next < start || next >= end {
                    break;
                }
                let Some(text) = pe.c_string(va as u64) else {
                    break;
                };
                texts.push(text);
                p = next;
            }
            // Exactly thirteen: no step for a fourteenth number.
            if texts.len() == TIPS && step(p, reg, TIPS as u8).is_none() {
                return Some(texts);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu_bytes(items: &[(u16, Option<u16>, &str)]) -> Vec<u8> {
        let mut d = vec![0, 0, 0, 0];
        for &(flags, id, text) in items {
            d.extend(flags.to_le_bytes());
            if let Some(id) = id {
                d.extend(id.to_le_bytes());
            }
            for u in text.encode_utf16().chain([0]) {
                d.extend(u.to_le_bytes());
            }
        }
        d
    }

    #[test]
    fn menu_template() {
        let d = menu_bytes(&[
            (0x10, None, "A"),
            (0, Some(1), "a1"),
            (0x80, Some(2), "a2"),
            (0x10, None, "B"),
            (0, Some(3), "b1"),
            (0, Some(0), ""),
            (0x80, Some(4), "b2"),
            (0x80, Some(5), "C"),
        ]);
        let m = parse_menu(&d).unwrap();
        assert_eq!(m.len(), 3);
        assert!(
            matches!(&m[1], MenuEntry::Popup { items, .. } if items[1] == MenuEntry::Separator)
        );
        assert_eq!(
            m[2],
            MenuEntry::Item {
                id: 5,
                label: "C".into()
            }
        );
        let p = Program {
            menu: Some(m),
            ..Default::default()
        };
        assert_eq!(p.label(4), Some("b2"));
        assert_eq!(p.label(9), None);
    }

    #[test]
    fn accelerator_table() {
        let d = [
            0x13, 0, 0x73, 0, 0x41, 0x9c, 0, 0, 0x93, 0, 0x0d, 0, 0x4b, 0x9c, 0, 0,
        ];
        let a = parse_accelerators(&d);
        assert_eq!(a.len(), 2);
        let p = Program {
            accelerators: a,
            ..Default::default()
        };
        assert_eq!(p.command_of_key(0x73, true, false, false), Some(40001));
        assert_eq!(p.command_of_key(0x0d, true, false, false), Some(40011));
        assert_eq!(p.command_of_key(0x0d, false, false, false), None);
    }

    #[test]
    fn string_block() {
        let mut d = Vec::new();
        for i in 0..16u16 {
            let s: Vec<u16> = if i == 5 {
                "title".encode_utf16().collect()
            } else {
                Vec::new()
            };
            d.extend((s.len() as u16).to_le_bytes());
            for u in s {
                d.extend(u.to_le_bytes());
            }
        }
        assert_eq!(string_in_block(&d, 5).as_deref(), Some("title"));
        assert_eq!(string_in_block(&d, 4).as_deref(), Some(""));
    }

    #[test]
    fn code_pages() {
        assert_eq!(code_page(0x0411), 932);
        assert_eq!(code_page(0x0409), 1252);
        assert_eq!(code_page(0x0004), 936);
        assert_eq!(code_page(0x0404), 950);
    }

    #[test]
    fn missing_program_is_empty() {
        let p = Program::read(Path::new("/nonexistent/nanairo.exe"));
        assert!(p.menu.is_none() && p.tips.is_none());
        assert_eq!(p.window_title(), FALLBACK_TITLE);
    }

    /// The game's own program (`SILKY_NANAIRO`): the menu has the four
    /// entries with the commands of the window menu, the keys send quit
    /// and the full screen switch, and there are thirteen balloon texts.
    #[test]
    fn reads_the_games_program() {
        let Ok(folder) = std::env::var("SILKY_NANAIRO") else {
            return;
        };
        let p = Program::of_folder(Path::new(&folder));
        let menu = p.menu.as_ref().expect("menu 105");
        assert_eq!(menu.len(), 4);
        let mut ids = Vec::new();
        fn collect(items: &[MenuEntry], ids: &mut Vec<u16>) {
            for e in items {
                match e {
                    MenuEntry::Item { id, .. } => ids.push(*id),
                    MenuEntry::Popup { items, .. } => collect(items, ids),
                    MenuEntry::Separator => {}
                }
            }
        }
        collect(menu, &mut ids);
        assert_eq!(
            ids,
            vec![40001, 40002, 40003, 40004, 40005, 40006, 40007, 40008, 40026, 40009]
        );
        assert!(matches!(menu[3], MenuEntry::Item { id: 40009, .. }));
        assert!(menu.iter().all(|e| match e {
            MenuEntry::Popup { label, .. } | MenuEntry::Item { label, .. } => !label.is_empty(),
            MenuEntry::Separator => false,
        }));
        assert_eq!(p.command_of_key(0x73, true, false, false), Some(40001));
        assert_eq!(p.command_of_key(0x0d, true, false, false), Some(40011));
        assert!(p.title.as_ref().is_some_and(|t| !t.is_empty()));
        let tips = p.tips.as_ref().expect("balloon texts");
        assert_eq!(tips.len(), TIPS);
        assert!(tips
            .iter()
            .all(|t| !t.is_empty() && !t.contains('\u{fffd}')));
        // Button 9's text runs over two lines.
        assert!(tips[9].contains('\n'));
        assert!(p.dialog_caption(111).is_some());
        assert!(p.dialog_text(114, 1016).is_some());
    }
}
