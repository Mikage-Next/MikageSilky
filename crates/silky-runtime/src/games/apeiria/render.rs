//! Apeiria and Casablanca: the pictures the renderer draws for these games.

use std::sync::Arc;

use silky_format::akb::Image;

use crate::assets::Assets;
use crate::render::overlay_rgba;
use crate::render::{Canvas, Renderer};
use crate::Result;

impl Renderer {
    /// 景の海のアペイリア's pictures over the scene (commands 994 to 997).
    pub(crate) fn draw_panels(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::panels::*;
        if let Some(s) = &p.swarm {
            let spots = spots(s.shown.len());
            let f = s.factor();
            let change = s.change.as_ref();
            // The original makes the copies from the last to the first,
            // so the first lies on top.
            for i in (0..s.shown.len()).rev() {
                let changing = change.filter(|c| (c.from..c.to).contains(&i));
                if !s.shown[i] && changing.is_none() {
                    continue;
                }
                let name = match (&s.first, i) {
                    (Some(first), 0) => first.as_str(),
                    _ => s.picture.as_str(),
                };
                let (x, y) = spots.get(i).copied().unwrap_or_default();
                let Some(c) = changing else {
                    let key = (name.to_string(), s.alpha);
                    let img = match self.faded.get(&key) {
                        Some(img) => img.clone(),
                        None => {
                            let picture = assets.image(name)?;
                            let img = faded(&picture, s.alpha);
                            self.faded.insert(key, img.clone());
                            img
                        }
                    };
                    let half = img.width as f32 / 2.0;
                    let (cx, cy) = (x as f32 + half, y as f32 + img.height as f32 / 2.0);
                    canvas.draw_scaled(&img, cx - half * f, cy - img.height as f32 / 2.0 * f, f);
                    continue;
                };
                // Coming or going: drawn at the change's opacity, the
                // first of them wavering.
                let mut img = assets.image(name)?;
                if let Some((amp, step, phase)) = c.ripple().filter(|_| i == c.from) {
                    img = Arc::new(crate::games::apeiria::effects::rastered(
                        &img, amp, step, phase,
                    ));
                }
                let (w, h) = (img.width as f32, img.height as f32);
                let (x0, y0) = (
                    x as f32 + w / 2.0 * (1.0 - f),
                    y as f32 + h / 2.0 * (1.0 - f),
                );
                let corners = [[x0, y0], [x0 + w * f, y0], [x0, y0 + h * f]];
                let part = (0, 0, img.width, img.height);
                let a = c.alpha.value();
                canvas.draw_sprite(Some(&img), part, corners, [255, 255, 255, a], false);
            }
        }
        if let Some(b) = &p.board {
            self.draw_board(canvas, p, b, assets)?;
        }
        if let Some(n) = p.notes {
            let img = assets.image(&format!("k01_{:02}.akb", n))?;
            canvas.draw(&img, NOTES_AT.0, NOTES_AT.1, false);
        }
        if let Some(e) = &p.explain_kept {
            canvas.draw(&assets.image(EXPLAIN_FRAME)?, 0, 0, false);
            canvas.draw(&assets.image(e)?, 0, 0, false);
        }
        if p.explain.is_some() || p.explain_over.is_some() {
            // The screen is the scene under it with the frame and the
            // picture drawn in; a new one is laid over the old at its
            // opacity.
            let base = canvas.clone();
            let screen = |pic: &str, assets: &mut Assets| -> Result<Canvas> {
                let mut c = base.clone();
                c.draw(&assets.image(EXPLAIN_FRAME)?, 0, 0, false);
                c.draw(&assets.image(pic)?, 0, 0, false);
                Ok(c)
            };
            if let Some(e) = &p.explain {
                let to = screen(e, assets)?;
                *canvas = match p.explain_fade.as_ref().map(|t| t.value()) {
                    Some(a) => Canvas::blend(canvas, &to, a as f32 / 255.0, None),
                    None => to,
                };
            }
            if let Some((e, t)) = &p.explain_over {
                let a = t.value();
                if a > 0 {
                    let to = screen(e, assets)?;
                    *canvas = Canvas::blend(canvas, &to, a as f32 / 255.0, None);
                }
            }
        }
        if let Some(i) = &p.item {
            let img = assets.image(i)?;
            let y = ITEM_BOTTOM - img.height as i32;
            match p.item_anim {
                None => canvas.draw(&img, 0, y, false),
                Some(a) => {
                    let (sx, sy) = a.scale();
                    let (w, h) = (img.width as f32, img.height as f32);
                    let (x0, y0) = (w / 2.0 * (1.0 - sx), y as f32 + h / 2.0 * (1.0 - sy));
                    let corners = [[x0, y0], [x0 + w * sx, y0], [x0, y0 + h * sy]];
                    let part = (0, 0, img.width, img.height);
                    canvas.draw_sprite(Some(&img), part, corners, [255; 4], false);
                }
            }
        }
        if p.system {
            let sheet = assets.image(SYSTEM_SHEET)?;
            let k = p.system_anim.map_or(1.0, |a| a.height());
            // Only the background while the strand of DNA is there.
            let parts = if p.dna.is_some() {
                1
            } else {
                SYSTEM_PARTS.len()
            };
            for &(part, (x, y)) in &SYSTEM_PARTS[..parts] {
                let (x, y) = ((SYSTEM_AT.0 + x) as f32, (SYSTEM_AT.1 + y) as f32);
                let y = SYSTEM_MIDDLE + (y - SYSTEM_MIDDLE) * k;
                let (w, h) = (part.2 as f32, part.3 as f32 * k);
                let corners = [[x, y], [x + w, y], [x, y + h]];
                canvas.draw_sprite(Some(&sheet), part, corners, [255; 4], false);
            }
        }
        if let Some(d) = p.dna.as_ref().filter(|d| p.system && d.opacity() > 0) {
            let lines = [assets.image(Dna::LINES[0])?, assets.image(Dna::LINES[1])?];
            let (x, y) = (SYSTEM_AT.0 + Dna::AT.0, SYSTEM_AT.1 + Dna::AT.1);
            let a = d.opacity();
            for (i, from, to) in Dna::order() {
                let img = &lines[i];
                for row in from..to.min(img.height) {
                    let dx = d.shift(i, row);
                    let part = (0, row, img.width, 1);
                    canvas.draw_part(img, part, x + dx, y + row as i32, false, a);
                }
            }
        }
        if let Some(b) = &p.battle {
            let hp = assets.image("hp.akb")?;
            for (i, x) in (0..5).filter_map(|i| Some((i, b.x(i)?))) {
                let mut g = Battle::gauge(i);
                let (dx, dy) = b.shake(i);
                g.at = (x + dx, g.at.1 + dy);
                let col = Battle::column(b.hp[i]);
                let (fx, fy, fw, fh) = g.frame;
                canvas.draw_part(&hp, (fx + col, fy, fw, fh), g.at.0, g.at.1, false, 255);
                let (bx, by, bw, bh) = g.bar;
                let (x, y) = (g.at.0 + g.bar_at.0, g.at.1 + g.bar_at.1);
                canvas.draw_part(&hp, (bx + col, by + bh, bw, bh), x, y, false, 255);
                let w = Battle::filled(bw, b.hp[i]);
                if w > 0 {
                    canvas.draw_part(&hp, (bx + 5 + col, by, w, bh), x + 5, y, false, 255);
                } else {
                    let (sx, sy) = (g.at.0 + g.skull_at.0, g.at.1 + g.skull_at.1);
                    canvas.draw_part(&hp, SKULL, sx, sy, false, 255);
                }
            }
        }
        Ok(())
    }

    /// The layer of a clothes-change movie (`Game.999`): the movie's last
    /// picture over the whole scene, fading out when the script says.
    pub(crate) fn draw_movie_cover(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
    ) {
        if let Some(c) = &p.movie_cover {
            let a = c.out.as_ref().map_or(255, |t| t.value());
            let part = (0, 0, c.image.width, c.image.height);
            canvas.draw_part(&c.image, part, 0, 0, false, a);
        }
    }

    /// The explanation slides (`Game.991`). The slides' sprites lie under
    /// the standing characters, the background picture lowest, then the
    /// layer, then the blinking picture. With `kept` what a dropped slide
    /// left in the background is drawn (right over the background); without
    /// it the live slides are: their background, the layer's picture at its
    /// place, and the picture over it.
    pub(crate) fn draw_slides(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
        assets: &mut Assets,
        kept: bool,
    ) -> Result<()> {
        use crate::games::apeiria::slides::{Slides, BACKGROUNDS};
        // Draws lines `rows` of a picture whose top sits at `at`, as far
        // as they are on the screen.
        fn put(canvas: &mut Canvas, img: &Arc<Image>, at: (i32, i32), rows: (u32, u32), alpha: u8) {
            let (x, y) = at;
            let top = (rows.0 as i32).max(-y).clamp(0, img.height as i32);
            let bottom = (rows.1 as i32)
                .min(canvas.height as i32 - y)
                .clamp(top, img.height as i32);
            if bottom > top {
                let part = (0, top as u32, img.width, (bottom - top) as u32);
                canvas.draw_part(img, part, x, y + top, false, alpha);
            }
        }
        // The pictures of the layer: each shows the lines no later one
        // covers. A picture fading in covers the top `to` lines in turn.
        fn stack(
            canvas: &mut Canvas,
            assets: &mut Assets,
            pictures: &[(String, u32)],
            at: (i32, i32),
            fading: Option<(&str, u32, (i32, i32), u8)>,
        ) -> Result<()> {
            let cover = fading.map_or(0, |f| f.1);
            // The layer's lines under the new picture, as the layer holds
            // them: what no picture copied is nothing.
            let mut old = Image {
                width: 1280,
                height: cover,
                rgba: vec![0; 1280 * cover as usize * 4],
            };
            for (i, (name, h)) in pictures.iter().enumerate() {
                let lo = pictures.get(i + 1).map_or(0, |p| p.1);
                let img = assets.image(name)?;
                if fading.is_some() && lo < cover {
                    // Where the new picture comes, this one is taken into
                    // the cross-fade; below it, it stays as it is.
                    let w = img.width.min(1280) as usize;
                    for y in lo..cover.min(*h).min(img.height) {
                        let (s, d) = (y as usize * img.width as usize * 4, y as usize * 1280 * 4);
                        old.rgba[d..d + w * 4].copy_from_slice(&img.rgba[s..s + w * 4]);
                    }
                    put(canvas, &img, at, (cover.max(lo), *h), 255);
                } else {
                    put(canvas, &img, at, (lo, *h), 255);
                }
            }
            if let Some((name, h, at, a)) = fading {
                // Each channel, alpha too, goes linearly from the old line
                // to the new one.
                let new = assets.image(name)?;
                let mixed = Arc::new(cross_fade(&old, &new, a));
                put(canvas, &mixed, at, (0, h), 255);
            }
            Ok(())
        }
        // What an earlier slide left in the scene.
        if let Some(k) = p.slides_kept.as_ref().filter(|_| kept) {
            canvas.draw(
                &assets.image(BACKGROUNDS[k.kind.clamp(0, 1) as usize])?,
                0,
                0,
                false,
            );
            // Sub 8 copies the 1280 x 720 window of the layer's canvas that
            // starts at (x, |y|) to the screen's corner, so the layer's
            // picture lands at (-x, -|y|). That is where the live layer is
            // drawn for x = 0 and y <= 0, the only places scripts use; a
            // layer put elsewhere is copied from that window all the same.
            stack(
                canvas,
                assets,
                &k.pictures,
                (-k.pos.0, -k.pos.1.abs()),
                None,
            )?;
        }
        let Some(s) = p.slides.as_ref().filter(|_| !kept) else {
            return Ok(());
        };
        let layer = |canvas: &mut Canvas, s: &Slides, assets: &mut Assets| -> Result<()> {
            let at = s.position();
            match &s.fade_in {
                // A picture fading in on the screen's corner (sub 3) goes
                // over the layer; one fading in the layer (sub 4) takes
                // its place.
                Some(f) if f.on_screen => {
                    stack(canvas, assets, &s.pictures, at, None)?;
                    let img = assets.image(&f.picture)?;
                    put(canvas, &img, (0, 0), (0, f.height), f.alpha());
                    Ok(())
                }
                Some(f) => {
                    let new = (f.picture.as_str(), f.height, at, f.alpha());
                    stack(canvas, assets, &s.pictures, at, Some(new))
                }
                None => stack(canvas, assets, &s.pictures, at, None),
            }
        };
        if s.shown || s.out.is_some() {
            canvas.draw(&assets.image(s.background())?, 0, 0, false);
            match &s.out {
                // The layer fades; its background stays.
                Some(t) => {
                    let mut to = canvas.clone();
                    layer(&mut to, s, assets)?;
                    *canvas = Canvas::blend(canvas, &to, t.value() as f32 / 255.0, None);
                }
                None => layer(canvas, s, assets)?,
            }
        }
        if let Some((name, t)) = &s.over {
            let a = t.value();
            if s.shown && a > 0 {
                canvas.draw_part(&assets.image(name)?, (0, 0, 1280, 720), 0, 0, false, a);
            }
        }
        Ok(())
    }

    /// The deduction board (`Game.994`): its picture, opening, closing
    /// or changing as the script asked.
    pub(crate) fn draw_board(
        &mut self,
        canvas: &mut Canvas,
        p: &crate::games::apeiria::panels::Panels,
        name: &str,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::panels::{BoardKind, BOARD_AT, BOARD_MARKER};
        let (bx, by) = BOARD_AT;
        let img = assets.image(name)?;
        let whole = (0, 0, img.width, img.height);
        let Some(a) = &p.board_anim else {
            canvas.draw(&img, bx, by, false);
            return Ok(());
        };
        match a.kind {
            BoardKind::Open | BoardKind::Close => {
                // About the middle row, whole width.
                let (w, h) = (img.width as f32, img.height as f32);
                let k = a.height();
                if k > 0.0 {
                    let y = by as f32 + h / 2.0 * (1.0 - k);
                    let corners = [[bx as f32, y], [bx as f32 + w, y], [bx as f32, y + h * k]];
                    canvas.draw_sprite(Some(&img), whole, corners, [255; 4], false);
                }
            }
            BoardKind::Fade => {
                if let Some(old) = &a.from {
                    canvas.draw(&assets.image(old)?, bx, by, false);
                }
                let (w, h) = (img.width as f32, img.height as f32);
                let (x, y) = (bx as f32, by as f32);
                let corners = [[x, y], [x + w, y], [x, y + h]];
                canvas.draw_sprite(
                    Some(&img),
                    whole,
                    corners,
                    [255, 255, 255, a.alpha()],
                    false,
                );
            }
            BoardKind::Wipe(rule) => {
                let mut from = canvas.clone();
                if let Some(old) = &a.from {
                    from.draw(&assets.image(old)?, bx, by, false);
                }
                canvas.draw(&img, bx, by, false);
                // The rule picture covers the whole screen.
                let size = (canvas.width, canvas.height);
                let mask = self.rule_mask(assets, rule, (0, 0), size, canvas);
                // The sprite wipe step: the picture's own opacity capped
                // by `level - r`.
                let own = Self::own_opacity(canvas.width, canvas.height, |c| {
                    c.draw(&img, bx, by, false);
                    Ok(())
                })?;
                *canvas = Canvas::blend_capped(
                    &from,
                    canvas,
                    a.level(),
                    mask.as_deref().map(Vec::as_slice),
                    &own,
                );
            }
            BoardKind::Marker(x, y) => {
                canvas.draw(&img, bx, by, false);
                let marker = assets.image(BOARD_MARKER)?;
                let (w, h) = (marker.width as f32, marker.height as f32);
                let k = a.marker_scale();
                let (x0, y0) = (
                    x as f32 + w / 2.0 * (1.0 - k),
                    y as f32 + h / 2.0 * (1.0 - k),
                );
                let corners = [[x0, y0], [x0 + w * k, y0], [x0, y0 + h * k]];
                let part = (0, 0, marker.width, marker.height);
                canvas.draw_sprite(Some(&marker), part, corners, [255; 4], false);
            }
        }
        Ok(())
    }

    /// Light specks rising (hologram, αMAIL panel), added to the screen.
    pub(crate) fn draw_lights(
        canvas: &mut Canvas,
        lights: &crate::games::apeiria::holo::Lights,
        assets: &mut Assets,
    ) -> Result<()> {
        let light = assets.image(crate::games::apeiria::holo::LIGHT)?;
        let (w, h) = (light.width as f32, light.height as f32);
        for p in &lights.specks {
            let Some((x, y, a)) = p.at else { continue };
            let k = p.size as f32 / 100.0;
            let (x, y) = (x as f32, y as f32);
            let corners = [[x, y], [x + w * k, y], [x, y + h * k]];
            canvas.draw_sprite(
                Some(&light),
                (0, 0, light.width, light.height),
                corners,
                [255, 255, 255, a],
                true,
            );
        }
        Ok(())
    }

    /// 景の海のアペイリア's hologram panel (`Game.1013`).
    pub(crate) fn draw_holo(
        &mut self,
        canvas: &mut Canvas,
        holo: &crate::games::apeiria::holo::Holo,
        fade: Option<&crate::games::apeiria::vo::Fade>,
        assets: &mut Assets,
    ) -> Result<()> {
        use crate::games::apeiria::holo::{cut, PANEL_SIZE};
        let panel = assets.image("sld_mini.akb")?;
        let (px, py) = holo.panel_at();
        let (w, h) = PANEL_SIZE;
        let half = (holo.panel.clamp(0, 1) as u32) * h;
        let (her, panel_alpha) = holo.fade_alpha();
        canvas.draw_part(&panel, (0, half, w, h), px, py, false, panel_alpha);
        let key = crate::games::apeiria::holo::Holo {
            offset: (0, 0),
            fade: None,
            lights: None,
            ..holo.clone()
        };
        let img = match &self.holo {
            // A voice line's new picture crossing over the old one.
            _ if fade.and_then(|f| f.holo()).is_some() => {
                let fade = fade.expect("checked");
                let (old_body, old_faces) = fade.holo().expect("checked");
                let picture = |body: &str, faces: &[String], assets: &mut Assets| {
                    let body = assets.image(body)?;
                    let mut c = Canvas::from_rgba(body.width, body.height, body.rgba.clone());
                    for f in faces {
                        let face = assets.image(f)?;
                        overlay_rgba(&mut c, &face);
                    }
                    Ok::<_, crate::Error>(Image {
                        width: c.width,
                        height: c.height,
                        rgba: c.rgba,
                    })
                };
                let from = picture(old_body, old_faces, assets)?;
                let to = picture(&holo.body, &holo.faces, assets)?;
                let blended = cross_fade(&from, &to, fade.level());
                cut(&blended, holo.window(), holo.alpha())
            }
            Some((k, img)) if *k == key => img.clone(),
            _ => {
                let body = assets.image(&holo.body)?;
                let mut c = Canvas::from_rgba(body.width, body.height, body.rgba.clone());
                for f in &holo.faces {
                    let face = assets.image(f)?;
                    overlay_rgba(&mut c, &face);
                }
                let picture = Image {
                    width: c.width,
                    height: c.height,
                    rgba: c.rgba,
                };
                let img = cut(&picture, holo.window(), holo.alpha());
                self.holo = Some((key, img.clone()));
                img
            }
        };
        let img = if her < 255 {
            crate::games::apeiria::panels::faded(&img, her)
        } else {
            img
        };
        let (x, y) = holo.window_at();
        match holo.wipe() {
            // She wipes in over what is drawn so far.
            Some((rule, t)) => {
                let from = canvas.clone();
                canvas.draw_scaled(&img, x, y, holo.factor());
                // The rule picture is the panel's size in the top left
                // corner of a screen: it is laid over the panel.
                let mask = self.rule_mask(assets, rule, (px, py), (w, h), canvas);
                // The sprite wipe step: her own opacity capped by
                // `level - r`.
                let own = Self::own_opacity(canvas.width, canvas.height, |c| {
                    c.draw_scaled(&img, x, y, holo.factor());
                    Ok(())
                })?;
                *canvas = Canvas::blend_capped(
                    &from,
                    canvas,
                    t,
                    mask.as_deref().map(Vec::as_slice),
                    &own,
                );
            }
            None => canvas.draw_scaled(&img, x, y, holo.factor()),
        }
        if let Some(lights) = &holo.lights {
            Self::draw_lights(canvas, lights, assets)?;
        }
        Ok(())
    }

    /// Name plate of 景の海のアペイリア, read from the executable: a left
    /// cap, 14-pixel middle pieces for the name's width and a right end
    /// with its flourish, from row 584 of `message_p.akb`, each over the
    /// same piece of row 643 filled with the window colour. The name goes
    /// 69 pixels in and 17 down; the plate's place was measured under Wine.
    pub(crate) fn apeiria_name_plate(
        &mut self,
        canvas: &mut Canvas,
        parts: &Arc<Image>,
        name: &str,
        rgb: [u8; 3],
        alpha: u8,
        x: i32,
    ) {
        let pos = (x, 498);
        const CAP: u32 = 69;
        const PIECE: u32 = 14;
        const END: (u32, u32) = (81, 218);
        const HEIGHT: u32 = 59;
        const ROW: u32 = 584;
        const MASK_ROW: u32 = 643;
        const NAME_SIZE: f32 = 24.0;
        let Some(width) = self.text.as_ref().map(|t| t.width(name, NAME_SIZE)) else {
            return;
        };
        let n = (width / PIECE as f32).ceil().max(0.0) as u32;
        let mut pieces = vec![(0, CAP, 0)];
        pieces.extend((0..n).map(|i| (CAP, PIECE, CAP + PIECE * i)));
        pieces.push((END.0, END.1, CAP + PIECE * n));
        for (sx, w, dx) in pieces {
            let x = pos.0 + dx as i32;
            let mask = self.tinted(parts, (sx, MASK_ROW, w, HEIGHT), rgb);
            canvas.draw_part(
                &mask,
                (0, 0, mask.width, mask.height),
                x,
                pos.1,
                false,
                alpha,
            );
            canvas.draw_part(parts, (sx, ROW, w, HEIGHT), x, pos.1, false, 255);
        }
        if let Some(tr) = &self.text {
            let (x, y) = (pos.0 + CAP as i32, pos.1 + 17);
            tr.draw_line(canvas, name, x as f32, y as f32 + 21.0, NAME_SIZE, [255; 4]);
        }
    }
}

/// A picture of a layer turning into another: per channel, alpha included,
/// the old one's `255 - a` and the new one's `a` parts added up, the parts
/// being `x * y / 255` rounded down. Where the old picture is smaller it
/// counts as nothing.
pub(crate) fn cross_fade(old: &Image, new: &Image, a: u8) -> Image {
    let part = |x: u8, y: u32| (x as u32 * y / 255) as u8;
    let (keep, add) = (255 - a as u32, a as u32);
    let mut rgba = Vec::with_capacity(new.rgba.len());
    for y in 0..new.height {
        for x in 0..new.width {
            let n = (y * new.width + x) as usize * 4;
            let o = (y < old.height && x < old.width).then(|| (y * old.width + x) as usize * 4);
            for k in 0..4 {
                let from = o.map_or(0, |o| old.rgba[o + k]);
                rgba.push(part(from, keep).wrapping_add(part(new.rgba[n + k], add)));
            }
        }
    }
    Image {
        width: new.width,
        height: new.height,
        rgba,
    }
}

impl Renderer {
    /// A standing character while a voice line's new picture comes in: the
    /// old picture of the slot crossing over to the new one, or the new
    /// one fading in from nothing where the slot was empty.
    pub(crate) fn apeiria_vo_character(
        &mut self,
        assets: &mut Assets,
        scene: &crate::scene::Scene,
        slot: i32,
        new: Arc<Image>,
    ) -> Result<Arc<Image>> {
        use crate::games::apeiria::vo::Part;
        let Some(fade) = &scene.vo_fade else {
            return Ok(new);
        };
        match fade.character(slot) {
            Some(Part::Character { old: Some(o), .. }) => {
                let from =
                    self.character_with(assets, &o.body, o.face.as_deref(), o.cheeks.as_deref())?;
                if from.rgba == new.rgba {
                    return Ok(new);
                }
                Ok(Arc::new(cross_fade(&from, &new, fade.level())))
            }
            Some(Part::Character { old: None, .. }) => {
                Ok(crate::games::apeiria::panels::faded(&new, fade.level()))
            }
            _ => Ok(new),
        }
    }

    /// A voice line's new event picture (with its difference pictures)
    /// coming in over the old one, above the characters.
    pub(crate) fn apeiria_vo_picture(
        &mut self,
        canvas: &mut Canvas,
        scene: &crate::scene::Scene,
        assets: &mut Assets,
    ) -> Result<()> {
        let Some(fade) = scene.vo_fade.as_ref().filter(|f| f.old_picture().is_some()) else {
            return Ok(());
        };
        let (w, h) = self.size();
        let mut layer = Canvas::from_rgba(w, h, vec![0; w as usize * h as usize * 4]);
        if let Some(bg) = &scene.background {
            let img = assets.image(bg)?;
            let x = (w as i32 - img.width as i32) / 2 + scene.background_offset.0;
            let y = (h as i32 - img.height as i32) / 2 + scene.background_offset.1;
            match scene.background_zoom {
                0 | 100 => layer.draw(&img, x, y, false),
                z if z > 100 => layer.draw_zoomed(&img, x as f32, y as f32, z as f32 / 100.0),
                z => layer.draw_scaled(&img, x as f32, y as f32, z as f32 / 100.0),
            }
        }
        for name in scene.overlays.values() {
            let img = assets.image(name)?;
            layer.draw(&img, 0, 0, true);
        }
        let img = Arc::new(Image {
            width: w,
            height: h,
            rgba: layer.rgba,
        });
        canvas.draw_part(&img, (0, 0, w, h), 0, 0, false, fade.picture_alpha());
        Ok(())
    }
}
