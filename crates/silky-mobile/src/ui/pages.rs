//! Lays out and draws each page, noting where a tap does what. Sizes are
//! the design's, in points.

use std::path::Path;

use super::data::{Entry, Library, SaveList};
use super::icons::Icon;
use super::paint::{
    baseline, lighter, Color, Painter, Picture, Rect, AC, BG, DANGER, DM, GOOD, LN, ON, S1, S2, TX,
};
use super::{Action, Page, Stop};
use crate::import::{Failure, Import, State};
use crate::platform::{Insets, Pick};
use crate::settings::{AppLanguage, Settings, Side};
use crate::text::{self as t, Lang};

/// What the pages are drawn from.
pub struct Model<'a> {
    pub lang: Lang,
    pub settings: &'a Settings,
    pub library: &'a Library,
    pub imports: &'a [Import],
    pub free: Option<u64>,
    /// The font files of `fonts/`.
    pub fonts: &'a [String],
    pub android: bool,
    pub pickers: &'a [Pick],
    /// Where the app's folder is, in words.
    pub hint: &'a str,
    pub pressed: Option<&'a Action>,
    /// The game in the tablet's right half.
    pub selected: Option<&'a str>,
    pub copied: bool,
    /// The sunset of the first run.
    pub sea: &'a Picture,
}

/// Where a page was drawn and how far it goes.
#[derive(Default)]
pub struct Drawn {
    /// Later ones lie over earlier ones.
    pub hits: Vec<(Rect, Action)>,
    /// The height of everything, for scrolling.
    pub height: f32,
    /// On a tablet, the left list: its width and height.
    pub side: Option<(f32, f32)>,
}

/// The games, the last played first.
pub fn ordered<'a>(library: &'a Library, settings: &Settings) -> Vec<&'a Entry> {
    let played = |e: &Entry| {
        let saved = e
            .saves
            .newest
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        settings
            .played
            .get(&e.name)
            .copied()
            .unwrap_or(0)
            .max(saved)
    };
    let mut list: Vec<&Entry> = library.entries.iter().collect();
    list.sort_by(|a, b| played(b).cmp(&played(a)).then_with(|| a.name.cmp(&b.name)));
    list
}

/// The game the library shows large.
pub fn hero<'a>(library: &'a Library, settings: &Settings) -> Option<&'a Entry> {
    settings
        .last
        .as_deref()
        .and_then(|n| library.get(n))
        .or_else(|| ordered(library, settings).first().copied())
}

pub fn tablet(w: f32, h: f32) -> bool {
    w >= 900.0 && h >= 600.0
}

pub struct Screen<'a, 'm> {
    pub p: Painter<'a>,
    pub m: Model<'m>,
    /// The window, in points.
    pub w: f32,
    pub h: f32,
    pub insets: Insets,
    pub scroll: f32,
    pub side_scroll: f32,
    pub out: Drawn,
}

impl Screen<'_, '_> {
    fn t(&self, s: t::S) -> &'static str {
        self.m.lang.t(s)
    }

    /// The top of the first row of controls.
    fn top(&self) -> f32 {
        self.insets.top.max(20.0) + 9.0
    }

    /// The column the content is in: its left edge and width.
    fn column(&self) -> (f32, f32) {
        if self.w > 560.0 {
            ((self.w - 560.0) / 2.0, 560.0)
        } else {
            (
                self.insets.left,
                self.w - self.insets.left - self.insets.right,
            )
        }
    }

    /// The height of the large picture of a phone page.
    fn art_height(&self, phone: f32) -> f32 {
        if self.w > 560.0 {
            (self.w * 9.0 / 16.0).min(self.h * 0.45)
        } else {
            (self.w * phone / 390.0).min(self.h * phone / 844.0)
        }
    }

    fn hit(&mut self, r: Rect, action: Action) {
        self.out.hits.push((r, action));
    }

    /// A filled area that does something, lighter while pressed.
    fn button(&mut self, r: Rect, radius: f32, fill: Color, action: Action) {
        let fill = if self.m.pressed == Some(&action) {
            lighter(fill)
        } else {
            fill
        };
        if fill[3] > 0 {
            self.p.fill(r, radius, fill);
        }
        self.hit(r, action);
    }

    /// A line in a box `lh` high from `y`; the next box's top.
    fn line(&mut self, s: &str, x: f32, y: f32, width: f32, size: f32, c: Color) -> f32 {
        let lh = size * 1.45;
        let s = self.p.fit(s, size, width);
        self.p.text(&s, x, baseline(y, lh, size), size, c);
        y + lh
    }

    fn bold_line(&mut self, s: &str, x: f32, y: f32, width: f32, size: f32, lh: f32) -> f32 {
        let s = self.p.fit(s, size, width);
        self.p.bold(&s, x, baseline(y, lh, size), size, TX);
        y + lh
    }

    /// Wrapped text; the y below it.
    fn para(&mut self, s: &str, x: f32, y: f32, width: f32, size: f32, c: Color) -> f32 {
        let lh = size * 1.45;
        let mut y = y;
        for l in self.p.wrap(s, size, width) {
            self.p.text(&l, x, baseline(y, lh, size), size, c);
            y += lh;
        }
        y
    }

    /// An icon and a label in the middle of a rounded button.
    #[allow(clippy::too_many_arguments)]
    fn labelled(
        &mut self,
        r: Rect,
        label: &str,
        icon: Option<Icon>,
        fill: Color,
        ink: Color,
        bold: bool,
        action: Action,
    ) {
        self.button(r, r.h / 2.0, fill, action);
        let size = if bold { 17.0 } else { 16.0 };
        let extra = if icon.is_some() { 30.0 } else { 0.0 };
        let label = self.p.fit(label, size, r.w - extra - 16.0);
        let tw = self.p.width(&label, size);
        let mut x = r.x + (r.w - tw - extra) / 2.0;
        if let Some(i) = icon {
            self.p.icon(i, x, r.y + (r.h - 20.0) / 2.0, 20.0, ink);
            x += extra;
        }
        let y = baseline(r.y, r.h, size);
        if bold {
            self.p.bold(&label, x, y, size, ink);
        } else {
            self.p.text(&label, x, y, size, ink);
        }
    }

    fn primary(&mut self, r: Rect, label: &str, icon: Option<Icon>, action: Action) {
        self.labelled(r, label, icon, AC, ON, true, action);
    }

    fn secondary(&mut self, r: Rect, label: &str, icon: Option<Icon>, action: Action) {
        self.labelled(r, label, icon, S2, TX, false, action);
    }

    /// A 46 point round button.
    fn round(&mut self, x: f32, y: f32, icon: Icon, fill: Color, action: Action) {
        self.button(Rect::new(x, y, 46.0, 46.0), 23.0, fill, action);
        self.p.icon(icon, x + 12.0, y + 12.0, 22.0, TX);
    }

    /// The top of a page that is not the first; the y below it.
    fn head(&mut self, title: &str) -> f32 {
        let (x, w) = self.column();
        let y = self.top() - self.scroll;
        self.round(x + 20.0, y, Icon::Back, S1, Action::Back);
        let s = self.p.fit(title, 25.0, w - 100.0);
        self.p.bold(&s, x + 80.0, baseline(y, 46.0, 25.0), 25.0, TX);
        y + 46.0
    }

    fn label(&mut self, s: &str, x: f32, y: f32, w: f32) -> f32 {
        self.line(s, x, y, w, 15.0, DM) + 8.0
    }

    /// Choices side by side; the y below.
    fn segmented(&mut self, x: f32, y: f32, w: f32, opts: &[(&str, bool, Action)]) -> f32 {
        self.p.fill(Rect::new(x, y, w, 52.0), 14.0, S1);
        let n = opts.len().max(1) as f32;
        let each = (w - 8.0 - 4.0 * (n - 1.0)) / n;
        for (i, (label, on, action)) in opts.iter().enumerate() {
            let r = Rect::new(x + 4.0 + i as f32 * (each + 4.0), y + 4.0, each, 44.0);
            let fill = if *on { S2 } else { [S2[0], S2[1], S2[2], 0] };
            self.button(r, 10.0, fill, action.clone());
            let s = self.p.fit(label, 16.0, each - 8.0);
            let tx = r.x + (r.w - self.p.width(&s, 16.0)) / 2.0;
            let ty = baseline(r.y, r.h, 16.0);
            if *on {
                self.p.bold(&s, tx, ty, 16.0, TX);
            } else {
                self.p.text(&s, tx, ty, 16.0, DM);
            }
        }
        y + 52.0
    }

    /// Rows in one rounded block; the y below.
    fn group(&mut self, x: f32, y: f32, w: f32, rows: &[Row]) -> f32 {
        let height = |r: &Row| if r.sub.is_some() { 63.0 } else { 54.0 };
        let all: f32 = rows.iter().map(height).sum();
        self.p.fill(Rect::new(x, y, w, all), 16.0, S1);
        let mut at = y;
        for (i, row) in rows.iter().enumerate() {
            let h = height(row);
            let r = Rect::new(x, at, w, h);
            if let Some(a) = &row.action {
                if self.m.pressed == Some(a) {
                    self.p.fill(r, 12.0, lighter(S1));
                }
                self.hit(r, a.clone());
            }
            let ink = if row.danger { DANGER } else { TX };
            let mut right = x + w - 16.0;
            if let Some((icon, c)) = row.icon {
                right -= 18.0;
                self.p.icon(icon, right, at + (h - 18.0) / 2.0, 18.0, c);
                right -= 12.0;
            }
            if !row.value.is_empty() {
                let v = self.p.fit(&row.value, 15.0, w * 0.55);
                right -= self.p.width(&v, 15.0);
                self.p.text(&v, right, baseline(at, h, 15.0), 15.0, DM);
                right -= 12.0;
            }
            let room = right - x - 16.0;
            match &row.sub {
                Some(sub) => {
                    let s = self.p.fit(&row.title, 16.0, room);
                    self.p
                        .text(&s, x + 16.0, baseline(at + 9.0, 23.0, 16.0), 16.0, ink);
                    let s = self.p.fit(sub, 14.0, room);
                    self.p
                        .text(&s, x + 16.0, baseline(at + 33.0, 20.0, 14.0), 14.0, DM);
                }
                None => {
                    let s = self.p.fit(&row.title, 16.0, room);
                    self.p.text(&s, x + 16.0, baseline(at, h, 16.0), 16.0, ink);
                }
            }
            at += h;
            if i + 1 < rows.len() {
                self.p.line(x, at - 1.0, w, LN);
            }
        }
        at
    }

    /// The picture of a game's newest save, or a stand-in with the first
    /// letter of its name.
    fn cover(&mut self, e: &Entry, r: Rect, radius: f32) {
        if let Some(c) = &e.saves.cover {
            return self.p.picture(c, r, radius);
        }
        self.p.fill(r, radius, S2);
        let first: String = e.name.chars().take(1).collect();
        let size = (r.h * 0.4).min(96.0);
        let x = r.x + (r.w - self.p.width(&first, size)) / 2.0;
        self.p.text(&first, x, baseline(r.y, r.h, size), size, DM);
    }

    fn played_line(&self, e: &Entry, long: bool) -> String {
        match e.saves.newest {
            Some(time) if long => t::saved(self.m.lang, time),
            Some(time) => t::when(self.m.lang, time),
            None => self.t(t::NOT_STARTED).to_string(),
        }
    }

    pub fn draw(&mut self, page: &Page, saves: &mut SaveList) {
        let height = match page {
            Page::Library => self.library(),
            Page::Game(name) => self.game(name),
            Page::Saves(name) => self.saves(name, saves),
            Page::Confirm(name) => self.confirm(name),
            Page::Add => self.add(),
            Page::Settings => self.settings(),
            Page::Font => self.font(),
            Page::Language => self.language(),
            Page::Licences => self.licences(),
            Page::Stopped(stop) => self.stopped(stop),
        };
        self.out.height = height;
        // What scrolls up must not run into the status bar.
        if self.scroll > 0.0 && self.insets.top > 0.0 && self.out.side.is_none() {
            self.p
                .fill(Rect::new(0.0, 0.0, self.w, self.insets.top), 0.0, BG);
        }
    }

    fn library(&mut self) -> f32 {
        if !self.m.library.scanned {
            return 0.0;
        }
        if self.m.library.entries.is_empty() {
            return self.first_run();
        }
        if tablet(self.w, self.h) {
            return self.tablet_library();
        }
        let library = self.m.library;
        let Some(hero) = hero(library, self.m.settings) else {
            return 0.0;
        };
        let (cx, cw) = self.column();
        let art = self.art_height(316.0);
        let y0 = -self.scroll;
        let r = Rect::new(0.0, y0, self.w, art);
        self.cover(hero, r, 0.0);
        self.hit(r, Action::Go(Page::Game(hero.name.clone())));

        // The heading and its buttons, over the picture.
        let top = y0 + self.top();
        let glass: Color = [BG[0], BG[1], BG[2], 199];
        let title = self.t(t::APP);
        let tw = self.p.width(title, 16.0);
        self.p
            .fill(Rect::new(cx + 20.0, top, tw + 33.0, 46.0), 23.0, glass);
        self.p
            .bold(title, cx + 36.0, baseline(top, 46.0, 16.0), 16.0, TX);
        let mut x = cx + cw - 66.0;
        self.round(x, top, Icon::Gear, glass, Action::Go(Page::Settings));
        if !self.m.android {
            x -= 56.0;
            self.round(x, top, Icon::Plus, glass, Action::Go(Page::Add));
        }

        let mut y = y0 + art + 18.0;
        let inner = cw - 40.0;
        let open = Action::Go(Page::Game(hero.name.clone()));
        let row = Rect::new(cx + 20.0, y, inner, 55.0);
        if self.m.pressed == Some(&open) {
            self.p.fill(row, 12.0, S1);
        }
        self.hit(row, open);
        let next = self.bold_line(&hero.name, cx + 20.0, y, inner - 30.0, 25.0, 33.0);
        let under = self.played_line(hero, true);
        self.line(&under, cx + 20.0, next, inner - 30.0, 15.0, DM);
        self.p.icon(Icon::Next, cx + cw - 42.0, y + 16.0, 22.0, DM);
        y += 55.0 + 14.0;
        let button = Rect::new(cx + 20.0, y, inner, 52.0);
        if hero.saves.newest.is_some() {
            let label = self.t(t::CONTINUE);
            self.primary(
                button,
                label,
                Some(Icon::Play),
                Action::Continue(hero.name.clone()),
            );
        } else {
            let label = self.t(t::PLAY);
            self.primary(
                button,
                label,
                Some(Icon::Play),
                Action::Start(hero.name.clone()),
            );
        }
        y += 52.0 + 24.0;

        for e in ordered(library, self.m.settings) {
            if e.name == hero.name {
                continue;
            }
            if self.p.sees(y, 73.0) {
                let open = Action::Go(Page::Game(e.name.clone()));
                let r = Rect::new(cx + 20.0, y, inner, 73.0);
                if self.m.pressed == Some(&open) {
                    self.p.fill(r, 12.0, S1);
                }
                self.hit(r, open);
                self.cover(e, Rect::new(cx + 20.0, y + 6.0, 108.0, 61.0), 10.0);
                let tx = cx + 142.0;
                let room = cw - 162.0;
                self.line(&e.name, tx, y + 15.0, room, 16.0, TX);
                let under = self.played_line(e, false);
                self.line(&under, tx, y + 38.0, room, 14.0, DM);
            }
            y += 73.0;
        }

        let mut bottom = y + self.scroll + self.insets.bottom + 20.0;
        if self.m.android {
            // Room for the last row to rise above the button.
            bottom += 72.0;
            let label = self.t(t::ADD_GAMES);
            let wide = self.p.width(label, 16.0) + 72.0;
            let r = Rect::new(
                self.w - self.insets.right - 20.0 - wide,
                self.h - self.insets.bottom.max(24.0) - 8.0 - 56.0,
                wide,
                56.0,
            );
            self.p.fill(
                Rect::new(r.x - 2.0, r.y + 4.0, r.w + 4.0, r.h + 4.0),
                20.0,
                [0, 0, 0, 80],
            );
            self.button(r, 18.0, S2, Action::Go(Page::Add));
            self.p.icon(Icon::Plus, r.x + 18.0, r.y + 17.0, 22.0, TX);
            self.p
                .text(label, r.x + 50.0, baseline(r.y, r.h, 16.0), 16.0, TX);
        }
        bottom
    }

    fn tablet_library(&mut self) -> f32 {
        let library = self.m.library;
        let shown = self
            .m
            .selected
            .and_then(|n| library.get(n))
            .or_else(|| hero(library, self.m.settings));
        let Some(shown) = shown else {
            return 0.0;
        };
        let left = self.insets.left;

        let top = self.insets.top.max(36.0);
        let mut y = top - self.side_scroll;
        let title = self.t(t::APP);
        self.p
            .bold(title, left + 28.0, baseline(y, 46.0, 25.0), 25.0, TX);
        self.round(left + 314.0, y, Icon::Gear, S1, Action::Go(Page::Settings));
        if !self.m.android {
            self.round(left + 258.0, y, Icon::Plus, S1, Action::Go(Page::Add));
        }
        y += 66.0;
        for e in ordered(library, self.m.settings) {
            if self.p.sees(y, 75.0) {
                let select = Action::Select(e.name.clone());
                let r = Rect::new(left + 20.0, y, 340.0, 75.0);
                if e.name == shown.name {
                    self.p.fill(r, 16.0, S1);
                } else if self.m.pressed == Some(&select) {
                    self.p.fill(r, 16.0, lighter(S1));
                }
                self.hit(r, select);
                self.cover(e, Rect::new(left + 28.0, y + 8.0, 104.0, 59.0), 10.0);
                let tx = left + 146.0;
                self.line(&e.name, tx, y + 16.0, 206.0, 16.0, TX);
                let under = self.played_line(e, false);
                self.line(&under, tx, y + 39.0, 206.0, 14.0, DM);
            }
            y += 81.0;
        }
        let mut side_height = y + self.side_scroll + self.insets.bottom + 20.0;
        if self.m.android {
            side_height += 72.0;
            let r = Rect::new(left + 20.0, self.h - self.insets.bottom - 76.0, 150.0, 56.0);
            self.button(r, 18.0, S2, Action::Go(Page::Add));
            self.p.icon(Icon::Plus, r.x + 18.0, r.y + 17.0, 22.0, TX);
            let label = self.t(t::ADD_GAMES);
            self.p
                .text(label, r.x + 50.0, baseline(r.y, r.h, 16.0), 16.0, TX);
        }
        self.out.side = Some((left + 380.0, side_height));

        let x0 = left + 380.0;
        let width = self.w - x0;
        let art = (width * 0.605).min(self.h * 0.59);
        let y0 = -self.scroll;
        self.cover(shown, Rect::new(x0, y0, width, art), 0.0);

        let x = x0 + 36.0;
        let inner = width - 72.0 - self.insets.right;
        let y = y0 + art + 26.0;
        let has = shown.saves.newest.is_some();
        let label = self.t(if has { t::CONTINUE } else { t::PLAY });
        let go_w = self.p.width(label, 17.0) + 74.0;
        let mut right = x + inner - go_w;
        let go = if has {
            Action::Continue(shown.name.clone())
        } else {
            Action::Start(shown.name.clone())
        };
        self.primary(
            Rect::new(right, y + 7.0, go_w, 52.0),
            label,
            Some(Icon::Play),
            go,
        );
        if has {
            let label = self.t(t::TITLE_MENU);
            let wide = self.p.width(label, 16.0) + 40.0;
            right -= wide + 12.0;
            self.secondary(
                Rect::new(right, y + 7.0, wide, 52.0),
                label,
                None,
                Action::Start(shown.name.clone()),
            );
        }
        let room = right - x - 12.0;
        let next = self.bold_line(&shown.name, x, y, room, 31.0, 40.0);
        let under = self.played_line(shown, true);
        self.line(&under, x, next, room, 16.0, DM);
        let y = y + 66.0 + 20.0;

        let half = (inner - 24.0) / 2.0;
        let many = shown.languages.len() > 1;
        let mut bottom = y;
        if many {
            bottom = self.languages(shown, x, y, half);
        }
        let gx = if many { x + half + 24.0 } else { x };
        let rows = self.game_rows(shown);
        let end = self.group(gx, y, half, &rows);
        end.max(bottom) + self.scroll + self.insets.bottom + 20.0
    }

    fn languages(&mut self, e: &Entry, x: f32, y: f32, w: f32) -> f32 {
        let label = self.t(t::TEXT_LANGUAGE);
        let y = self.label(label, x, y, w);
        let now = self.m.settings.text_language(&e.name, &e.languages);
        let opts: Vec<_> = e
            .languages
            .iter()
            .map(|&l| {
                (
                    t::language_name(l),
                    l == now,
                    Action::TextLanguage(e.name.clone(), l),
                )
            })
            .collect();
        self.segmented(x, y, w, &opts)
    }

    fn game_rows(&mut self, e: &Entry) -> Vec<Row> {
        let next = Some((Icon::Next, DM));
        let size = self.m.library.sizes.get(&e.path);
        vec![
            Row {
                value: e.saves.count.to_string(),
                icon: next,
                action: Some(Action::Go(Page::Saves(e.name.clone()))),
                ..Row::new(self.t(t::SAVES))
            },
            Row {
                value: size.map_or_else(|| "…".into(), t::size),
                ..Row::new(self.t(t::STORAGE))
            },
            Row {
                sub: Some(self.t(t::SAVES_STAY).to_string()),
                danger: true,
                action: Some(Action::Go(Page::Confirm(e.name.clone()))),
                ..Row::new(self.t(t::REMOVE_GAME))
            },
        ]
    }

    /// Name, buttons, language and rows of a game, from `y`.
    fn details(&mut self, e: &Entry, x: f32, y: f32, w: f32) -> f32 {
        let mut y = y;
        let mut lines = self.p.wrap(&e.name, 27.0, w);
        if lines.len() > 2 {
            lines.truncate(2);
        }
        for l in lines {
            y = self.bold_line(&l, x, y, w, 27.0, 35.0);
        }
        let under = self.played_line(e, true);
        y = self.line(&under, x, y + 2.0, w, 15.0, DM) + 22.0;
        if e.saves.newest.is_some() {
            let label = self.t(t::TITLE_MENU);
            let wide = (self.p.width(label, 16.0) + 40.0).min(w / 2.0);
            let go = self.t(t::CONTINUE);
            self.primary(
                Rect::new(x, y, w - wide - 10.0, 52.0),
                go,
                Some(Icon::Play),
                Action::Continue(e.name.clone()),
            );
            self.secondary(
                Rect::new(x + w - wide, y, wide, 52.0),
                label,
                None,
                Action::Start(e.name.clone()),
            );
        } else {
            let go = self.t(t::PLAY);
            self.primary(
                Rect::new(x, y, w, 52.0),
                go,
                Some(Icon::Play),
                Action::Start(e.name.clone()),
            );
        }
        y += 52.0 + 22.0;
        if e.languages.len() > 1 {
            y = self.languages(e, x, y, w) + 22.0;
        }
        let rows = self.game_rows(e);
        self.group(x, y, w, &rows)
    }

    /// The height `details` will take.
    fn details_height(&self, e: &Entry, w: f32) -> f32 {
        let lines = self.p.wrap(&e.name, 27.0, w).len().clamp(1, 2) as f32;
        let languages = if e.languages.len() > 1 { 104.0 } else { 0.0 };
        lines * 35.0 + 2.0 + 21.75 + 22.0 + 74.0 + languages + 171.0
    }

    fn game(&mut self, name: &str) -> f32 {
        let library = self.m.library;
        let Some(e) = library.get(name) else {
            self.head(name);
            return 0.0;
        };
        if self.m.android {
            return self.game_sheet(e);
        }
        let (cx, cw) = self.column();
        let art = self.art_height(300.0);
        let y0 = -self.scroll;
        self.cover(e, Rect::new(0.0, y0, self.w, art), 0.0);
        let glass: Color = [BG[0], BG[1], BG[2], 199];
        self.round(cx + 20.0, y0 + self.top(), Icon::Back, glass, Action::Back);
        let end = self.details(e, cx + 20.0, y0 + art + 20.0, cw - 40.0);
        end + self.scroll + self.insets.bottom + 20.0
    }

    /// Android's look for a game: a sheet over the dimmed picture.
    fn game_sheet(&mut self, e: &Entry) -> f32 {
        let (cx, cw) = self.column();
        let art = self.art_height(380.0);
        self.cover(e, Rect::new(0.0, 0.0, self.w, art), 0.0);
        let all = Rect::new(0.0, 0.0, self.w, self.h);
        self.p.fill(all, 0.0, [10, 7, 15, 140]);
        self.hit(all, Action::Back);
        let foot = self.insets.bottom.max(24.0) + 20.0;
        let whole = 12.0 + 28.0 + 20.0 + self.details_height(e, cw - 40.0) + foot;
        let least = self.insets.top + 40.0;
        let top = (self.h - whole).max(least) - self.scroll;
        let sheet = Rect::new(cx, top, cw, (self.h - top).max(whole) + 40.0);
        self.p.fill(sheet, 28.0, BG);
        self.hit(sheet, Action::Nothing);
        let handle = Rect::new(cx + cw / 2.0 - 40.0, top + 12.0, 80.0, 28.0);
        self.hit(handle, Action::Back);
        self.p.fill(
            Rect::new(cx + cw / 2.0 - 18.0, top + 24.0, 36.0, 4.0),
            2.0,
            DM,
        );
        self.details(e, cx + 20.0, top + 60.0, cw - 40.0);
        least + whole
    }

    fn confirm(&mut self, name: &str) -> f32 {
        let scroll = std::mem::take(&mut self.scroll);
        self.game(name);
        self.scroll = scroll;
        self.out.hits.clear();
        let all = Rect::new(0.0, 0.0, self.w, self.h);
        self.p.fill(all, 0.0, [10, 7, 15, 190]);
        self.hit(all, Action::Back);
        let w = (self.w - 48.0).min(360.0);
        let x = (self.w - w) / 2.0;
        let question = t::remove_name(self.m.lang, name);
        let lines = self.p.wrap(&question, 21.0, w - 40.0);
        let sub = self.p.wrap(self.t(t::SAVES_STAY), 15.0, w - 40.0);
        let h = 20.0 + lines.len() as f32 * 29.0 + 6.0 + sub.len() as f32 * 21.75 + 20.0 + 134.0;
        let mut y = (self.h - h) / 2.0;
        let card = Rect::new(x, y, w, h);
        self.p.fill(card, 20.0, S1);
        self.hit(card, Action::Nothing);
        y += 20.0;
        for l in lines {
            y = self.bold_line(&l, x + 20.0, y, w - 40.0, 21.0, 29.0);
        }
        y += 6.0;
        for l in sub {
            y = self.line(&l, x + 20.0, y, w - 40.0, 15.0, DM);
        }
        y += 20.0;
        let remove = self.t(t::REMOVE);
        self.labelled(
            Rect::new(x + 20.0, y, w - 40.0, 52.0),
            remove,
            None,
            DANGER,
            ON,
            true,
            Action::Remove(name.to_string()),
        );
        let keep = self.t(t::KEEP);
        self.secondary(
            Rect::new(x + 20.0, y + 62.0, w - 40.0, 52.0),
            keep,
            None,
            Action::Back,
        );
        0.0
    }

    fn saves(&mut self, name: &str, list: &mut SaveList) -> f32 {
        let title = self.t(t::SAVES);
        let mut y = self.head(title) + 24.0;
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        if list.slots.is_empty() {
            let none = self.t(t::NO_SAVES);
            y = self.line(none, x, y, w, 16.0, DM);
        }
        for (slot, time) in list.slots.clone() {
            // Only rows on the screen are read from the disk.
            if self.p.sees(y, 78.0) {
                let load = Action::Load(name.to_string(), slot.clone());
                self.button(Rect::new(x, y, w, 78.0), 16.0, S1, load);
                let row = list.row(&slot);
                let picture = Rect::new(x + 8.0, y + 8.0, 108.0, 61.0);
                match &row.thumb {
                    Some(t) => self.p.picture(t, picture, 10.0),
                    None => self.p.fill(picture, 10.0, S2),
                }
                let first = self
                    .p
                    .wrap(&row.line, 14.0, 1e7)
                    .into_iter()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or_default();
                let tx = x + 130.0;
                let room = w - 142.0;
                self.line(
                    &t::save_name(self.m.lang, &slot),
                    tx,
                    y + 7.0,
                    room,
                    16.0,
                    TX,
                );
                self.line(&t::when_at(self.m.lang, time), tx, y + 30.0, room, 14.0, DM);
                self.line(&first, tx, y + 50.0, room, 14.0, DM);
            }
            y += 86.0;
        }
        y + self.scroll + self.insets.bottom + 20.0
    }

    /// A large choice with an icon; `action` makes it a button.
    fn way(&mut self, y: f32, icon: Icon, title: &str, sub: &str, action: Option<Action>) -> f32 {
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        let lines = self.p.wrap(sub, 14.0, w - 74.0);
        let text = 23.0 + lines.len() as f32 * 20.3;
        let h = (text + 32.0).max(80.0);
        let r = Rect::new(x, y, w, h);
        match action {
            Some(a) => self.button(r, 16.0, S1, a),
            None => self.p.fill(r, 16.0, S1),
        }
        self.p.icon(icon, x + 16.0, y + (h - 26.0) / 2.0, 26.0, AC);
        let mut at = y + (h - text) / 2.0;
        at = self.bold_line(title, x + 58.0, at, w - 74.0, 16.0, 23.0);
        for l in lines {
            at = self.line(&l, x + 58.0, at, w - 74.0, 14.0, DM);
        }
        y + h
    }

    fn add(&mut self) -> f32 {
        let title = self.t(t::ADD_GAMES);
        let mut y = self.head(title) + 24.0;
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        for &pick in self.m.pickers {
            let (title, sub) = match pick {
                Pick::Any => (t::CHOOSE_ANY, t::CHOOSE_ANY_SUB),
                Pick::Folder => (t::CHOOSE_FOLDER, t::CHOOSE_FOLDER_SUB),
                Pick::File => (t::CHOOSE_FILE, t::CHOOSE_FILE_SUB),
            };
            let (title, sub) = (self.t(title), self.t(sub));
            y = self.way(y, Icon::File, title, sub, Some(Action::Pick(pick))) + 12.0;
        }
        let how = t::copy_how(self.m.lang, self.m.android, self.m.hint);
        let title = self.t(t::COPY_PC);
        y = self.way(y, Icon::Pc, title, &how, None) + 12.0;

        if !self.m.imports.is_empty() {
            let label = self.t(t::BEING_ADDED);
            y = self.label(label, x, y + 20.0, w) - 8.0;
            for i in self.m.imports {
                y = self.import(i, x, y, w);
            }
            y += 12.0;
        }
        let free = t::free_line(self.m.lang, self.m.free);
        y = self.para(&free, x, y + 8.0, w, 14.0, DM);
        y + self.scroll + self.insets.bottom + 20.0
    }

    fn import(&mut self, i: &Import, x: f32, y: f32, w: f32) -> f32 {
        let lang = self.m.lang;
        let done = self
            .m
            .library
            .get(stem(&i.name))
            .filter(|_| i.state == State::Done);
        let (icon, ink, sub) = match &i.state {
            State::Reading => (Icon::File, AC, self.t(t::LOOKING).to_string()),
            State::Copying => (
                Icon::File,
                AC,
                t::progress(lang, i.done, i.total, i.elapsed_ms),
            ),
            State::Done => {
                let mut s = self.t(t::READY).to_string();
                if let Some(&[l]) = done.map(|e| e.languages.as_slice()) {
                    s += if lang == Lang::En { ", " } else { "，" };
                    s += t::language_said(lang, l);
                }
                (Icon::Ok, GOOD, s)
            }
            State::Failed(f) => {
                let why = match f {
                    Failure::Kind => self.t(t::BAD_KIND).to_string(),
                    Failure::NotAGame => self.t(t::NOT_A_GAME).to_string(),
                    Failure::Exists => self.t(t::EXISTS).to_string(),
                    Failure::Space(n) => t::needs_space(lang, *n),
                    Failure::Io(e) => format!("{}: {e}", self.t(t::COPY_FAILED)),
                };
                (Icon::Warn, DANGER, why)
            }
        };
        let busy = matches!(i.state, State::Reading | State::Copying);
        let play = self.t(t::PLAY_SHORT);
        let right = if busy {
            60.0
        } else if done.is_some() {
            self.p.width(play, 16.0) + 54.0
        } else {
            0.0
        };
        let (tx, room) = (x + 38.0, w - 38.0 - right);
        let lines = self.p.wrap(&sub, 14.0, room);
        let bar = if i.state == State::Copying { 14.0 } else { 0.0 };
        let text = 23.0 + lines.len() as f32 * 20.3 + bar;
        let h = text.max(46.0) + 28.0;
        self.p.icon(icon, x, y + (h - 24.0) / 2.0, 24.0, ink);
        let mut at = y + (h - text) / 2.0;
        at = self.line(&i.name, tx, at, room, 16.0, TX);
        for l in lines {
            at = self.line(&l, tx, at, room, 14.0, DM);
        }
        if bar > 0.0 {
            let part = i.done as f32 / i.total.max(1) as f32;
            self.p.fill(Rect::new(tx, at + 8.0, room, 6.0), 3.0, S2);
            let filled = room * part.clamp(0.0, 1.0);
            self.p.fill(Rect::new(tx, at + 8.0, filled, 6.0), 3.0, AC);
        }
        if busy {
            self.round(
                x + w - 46.0,
                y + (h - 46.0) / 2.0,
                Icon::Close,
                S1,
                Action::StopImport(i.id),
            );
        } else if let Some(e) = done {
            let go = if e.saves.newest.is_some() {
                Action::Continue(e.name.clone())
            } else {
                Action::Start(e.name.clone())
            };
            let wide = right - 14.0;
            let r = Rect::new(x + w - wide, y + (h - 44.0) / 2.0, wide, 44.0);
            self.secondary(r, play, None, go);
        }
        self.p.line(x, y + h - 1.0, w, LN);
        y + h
    }

    fn toggle(&mut self, x: f32, y: f32, on: bool) {
        self.p
            .fill(Rect::new(x, y, 50.0, 30.0), 15.0, if on { AC } else { S2 });
        let (cx, c) = if on { (x + 35.0, ON) } else { (x + 15.0, DM) };
        self.p.circle(cx, y + 15.0, 12.0, c);
    }

    fn switches(&mut self, x: f32, y: f32, w: f32, rows: &[(t::S, t::S, bool, Action)]) -> f32 {
        let texts: Vec<Vec<String>> = rows
            .iter()
            .map(|r| self.p.wrap(self.t(r.1), 14.0, w - 94.0))
            .collect();
        let height = |lines: &[String]| (23.0 + lines.len() as f32 * 20.3 + 16.0).max(54.0);
        let all: f32 = texts.iter().map(|l| height(l)).sum();
        self.p.fill(Rect::new(x, y, w, all), 16.0, S1);
        let mut at = y;
        for (i, ((title, _, on, action), sub)) in rows.iter().zip(&texts).enumerate() {
            let h = height(sub);
            let r = Rect::new(x, at, w, h);
            if self.m.pressed == Some(action) {
                self.p.fill(r, 12.0, lighter(S1));
            }
            self.hit(r, action.clone());
            let title = self.t(*title);
            let mut ty = at + (h - 23.0 - sub.len() as f32 * 20.3) / 2.0;
            ty = self.line(title, x + 16.0, ty, w - 94.0, 16.0, TX);
            for l in sub {
                ty = self.line(l, x + 16.0, ty, w - 94.0, 14.0, DM);
            }
            self.toggle(x + w - 66.0, at + (h - 30.0) / 2.0, *on);
            at += h;
            if i + 1 < rows.len() {
                self.p.line(x, at - 1.0, w, LN);
            }
        }
        at
    }

    fn settings(&mut self) -> f32 {
        let title = self.t(t::SETTINGS);
        let mut y = self.head(title) + 24.0;
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        let s = self.m.settings;

        let label = self.t(t::SIDE);
        y = self.label(label, x, y, w);
        let opts = [
            (self.t(t::LEFT), Side::Left),
            (self.t(t::RIGHT), Side::Right),
            (self.t(t::HIDDEN), Side::Hidden),
        ]
        .map(|(label, side)| (label, s.side == side, Action::Side(side)));
        y = self.segmented(x, y, w, &opts);
        if s.side == Side::Hidden {
            let hint = self.t(t::THREE_FINGERS);
            y = self.para(hint, x, y + 6.0, w, 14.0, DM);
        }
        y += 22.0;

        let label = self.t(t::GESTURES);
        y = self.label(label, x, y, w);
        y = self.switches(
            x,
            y,
            w,
            &[
                (
                    t::TWO_FINGER,
                    t::TWO_FINGER_SUB,
                    s.two_finger,
                    Action::TwoFinger,
                ),
                (t::SWIPE, t::SWIPE_SUB, s.swipe, Action::Swipe),
            ],
        ) + 22.0;

        let next = Some((Icon::Next, DM));
        let label = self.t(t::TEXT);
        y = self.label(label, x, y, w);
        let font = s
            .font
            .clone()
            .filter(|f| self.m.fonts.contains(f))
            .unwrap_or_else(|| self.t(t::SYSTEM).to_string());
        let language = match s.language {
            AppLanguage::System => self.t(t::SYSTEM),
            AppLanguage::English => "English",
            AppLanguage::Chinese => "简体中文",
        };
        let rows = [
            Row {
                value: font,
                icon: next,
                action: Some(Action::Go(Page::Font)),
                ..Row::new(self.t(t::GAME_FONT))
            },
            Row {
                value: language.to_string(),
                icon: next,
                action: Some(Action::Go(Page::Language)),
                ..Row::new(self.t(t::APP_LANGUAGE))
            },
        ];
        y = self.group(x, y, w, &rows) + 22.0;

        let sizes = &self.m.library.sizes;
        let total: Option<u64> = self
            .m
            .library
            .entries
            .iter()
            .map(|e| sizes.get(&e.path))
            .sum();
        let rows = [
            Row {
                value: total.map_or_else(|| "…".into(), t::size),
                ..Row::new(self.t(t::STORAGE))
            },
            Row {
                icon: next,
                action: Some(Action::Go(Page::Licences)),
                ..Row::new(self.t(t::LICENCES))
            },
            Row {
                value: env!("CARGO_PKG_VERSION").to_string(),
                ..Row::new(self.t(t::VERSION))
            },
        ];
        y = self.group(x, y, w, &rows);
        y + self.scroll + self.insets.bottom + 20.0
    }

    /// A list of which one is chosen.
    fn choices(
        &mut self,
        title: t::S,
        rows: Vec<(String, bool, Action)>,
        hint: Option<t::S>,
    ) -> f32 {
        let title = self.t(title);
        let mut y = self.head(title) + 24.0;
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        let rows: Vec<Row> = rows
            .into_iter()
            .map(|(title, on, action)| Row {
                icon: on.then_some((Icon::Ok, AC)),
                action: Some(action),
                ..Row::new(&title)
            })
            .collect();
        y = self.group(x, y, w, &rows);
        if let Some(h) = hint {
            let h = self.t(h);
            y = self.para(h, x, y + 12.0, w, 14.0, DM);
        }
        y + self.scroll + self.insets.bottom + 20.0
    }

    fn font(&mut self) -> f32 {
        let now = self
            .m
            .settings
            .font
            .as_ref()
            .filter(|f| self.m.fonts.contains(f));
        let mut rows = vec![(
            self.t(t::SYSTEM).to_string(),
            now.is_none(),
            Action::Font(None),
        )];
        for f in self.m.fonts {
            rows.push((f.clone(), now == Some(f), Action::Font(Some(f.clone()))));
        }
        let hint = self.m.fonts.is_empty().then_some(t::FONT_HINT);
        self.choices(t::GAME_FONT, rows, hint)
    }

    fn language(&mut self) -> f32 {
        let now = self.m.settings.language;
        let rows = [
            (self.t(t::SYSTEM), AppLanguage::System),
            ("English", AppLanguage::English),
            ("简体中文", AppLanguage::Chinese),
        ]
        .map(|(name, l)| (name.to_string(), now == l, Action::AppLanguage(l)));
        self.choices(t::APP_LANGUAGE, rows.to_vec(), None)
    }

    fn licences(&mut self) -> f32 {
        let title = self.t(t::LICENCES);
        let mut y = self.head(title) + 24.0;
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        let zh = self.m.lang == Lang::Zh;
        let parts: [(&str, &str); 4] = [
            (
                "Silky Player",
                if zh {
                    "GPL-3.0-or-later 自由软件。"
                } else {
                    "Free software under GPL-3.0-or-later."
                },
            ),
            (
                "Eluna",
                if zh {
                    "E-mote 角色播放器，MPL-2.0。"
                } else {
                    "The E-mote player, MPL-2.0."
                },
            ),
            (
                "GARbro",
                if zh {
                    "存档与图像格式参考其实现，MIT。"
                } else {
                    "Archive and image layouts were read from it, MIT."
                },
            ),
            (
                if zh { "源代码" } else { "Source code" },
                env!("CARGO_PKG_REPOSITORY"),
            ),
        ];
        for (name, about) in parts {
            y = self.bold_line(name, x, y, w, 17.0, 25.0);
            y = self.para(about, x, y + 4.0, w, 15.0, DM) + 22.0;
        }
        y + self.scroll + self.insets.bottom + 20.0
    }

    fn first_run(&mut self) -> f32 {
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        let art = self.art_height(400.0);
        let y0 = -self.scroll;
        self.p
            .picture(self.m.sea, Rect::new(0.0, y0, self.w, art), 0.0);
        let mut y = y0 + art + 28.0;
        for l in self.p.wrap(self.t(t::FIRST_TITLE), 29.0, w) {
            y = self.bold_line(&l, x, y, w, 29.0, 36.0);
        }
        let picker = !self.m.pickers.is_empty();
        let said = self.t(if picker { t::FIRST_TEXT } else { t::FIRST_COPY });
        y = self.para(said, x, y + 14.0, w, 17.0, DM);
        if picker {
            y += 26.0;
            let add = self.t(t::ADD_A_GAME);
            self.primary(
                Rect::new(x, y, w, 52.0),
                add,
                Some(Icon::Plus),
                Action::Go(Page::Add),
            );
            y += 62.0;
            let copy = self.t(t::COPY_PC);
            self.secondary(Rect::new(x, y, w, 52.0), copy, None, Action::Go(Page::Add));
            y += 52.0;
        } else {
            let hint = self.m.hint;
            y = self.para(hint, x, y + 12.0, w, 16.0, TX);
        }
        y + self.scroll + self.insets.bottom + 20.0
    }

    fn stopped(&mut self, stop: &Stop) -> f32 {
        let title = self.t(t::STOPPED);
        let mut y = self.head(title) + 24.0;
        let (cx, cw) = self.column();
        let (x, w) = (cx + 20.0, cw - 40.0);
        let library = self.m.library;
        let entry = library.get(&stop.name);
        if let Some(e) = entry {
            let h = (w * 9.0 / 16.0).min(self.h * 0.4);
            self.cover(e, Rect::new(x, y, w, h), 16.0);
            y += h + 20.0;
        }
        y = self.bold_line(&stop.name, x, y, w, 21.0, 30.0);
        let mut said = self.t(t::STOPPED_TEXT).to_string();
        if let Some(time) = stop.newest {
            if self.m.lang == Lang::En {
                said.push(' ');
            }
            said += &t::saves_fine(self.m.lang, time);
        }
        y = self.para(&said, x, y + 6.0, w, 16.0, DM) + 20.0;
        if let Some(time) = stop.newest {
            let label = t::continue_from(self.m.lang, time);
            let go = Action::Continue(stop.name.clone());
            self.primary(Rect::new(x, y, w, 52.0), &label, Some(Icon::Play), go);
            y += 72.0;
        }
        let mut lines = self.p.wrap(&stop.error, 15.0, w - 32.0);
        if lines.len() > 12 {
            lines.truncate(12);
            lines.push("…".into());
        }
        let h = 16.0 + 20.3 + 14.0 + lines.len() as f32 * 21.75 + 14.0 + 48.0 + 16.0;
        self.p.fill(Rect::new(x, y, w, h), 16.0, S1);
        let report = self.t(t::REPORT);
        let mut at = self.line(report, x + 16.0, y + 16.0, w - 32.0, 14.0, DM) + 14.0;
        for l in lines {
            at = self.line(&l, x + 16.0, at, w - 32.0, 15.0, TX);
        }
        let label = self.t(if self.m.copied {
            t::COPIED
        } else {
            t::COPY_DETAILS
        });
        let wide = self.p.width(label, 16.0) + 70.0;
        self.secondary(
            Rect::new(x + 16.0, at + 14.0, wide, 48.0),
            label,
            Some(Icon::Copy),
            Action::CopyDetails,
        );
        y + h + self.scroll + self.insets.bottom + 20.0
    }
}

/// The name a picked folder or image gets in the list.
fn stem(picked: &str) -> &str {
    let is_image = Path::new(picked)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("iso"));
    match picked.rsplit_once('.') {
        Some((stem, _)) if is_image => stem,
        _ => picked,
    }
}

/// One row of a group.
struct Row {
    title: String,
    sub: Option<String>,
    value: String,
    icon: Option<(Icon, Color)>,
    danger: bool,
    action: Option<Action>,
}

impl Row {
    fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            sub: None,
            value: String::new(),
            icon: None,
            danger: false,
            action: None,
        }
    }
}
