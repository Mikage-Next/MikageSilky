//! The icons: round 2-point strokes on a 24-unit grid.

use std::f32::consts::FRAC_PI_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Plus,
    Gear,
    Back,
    Next,
    Play,
    Menu,
    Log,
    Undo,
    Skip,
    File,
    Pc,
    Ok,
    Warn,
    Close,
    Home,
    Copy,
    Keyboard,
}

type Line = Vec<(f32, f32)>;

fn lines(icon: Icon) -> Vec<Line> {
    let l = |p: &[(f32, f32)]| p.to_vec();
    match icon {
        Icon::Plus => vec![l(&[(12., 5.), (12., 19.)]), l(&[(5., 12.), (19., 12.)])],
        Icon::Gear => vec![
            l(&[(4., 7.), (13., 7.)]),
            l(&[(17., 7.), (20., 7.)]),
            l(&[(4., 17.), (7., 17.)]),
            l(&[(11., 17.), (20., 17.)]),
            l(&[(15., 4.5), (15., 9.5)]),
            l(&[(9., 14.5), (9., 19.5)]),
        ],
        Icon::Back => vec![l(&[(15., 5.), (8., 12.), (15., 19.)])],
        Icon::Next => vec![l(&[(9., 5.), (16., 12.), (9., 19.)])],
        Icon::Play => vec![l(&[(8., 5.5), (8., 18.5), (18., 12.), (8., 5.5)])],
        Icon::Menu => vec![
            l(&[(5., 7.), (19., 7.)]),
            l(&[(5., 12.), (19., 12.)]),
            l(&[(5., 17.), (19., 17.)]),
        ],
        Icon::Log => vec![
            l(&[(6., 5.), (18., 5.)]),
            l(&[(6., 10.), (18., 10.)]),
            l(&[(6., 15.), (13., 15.)]),
            l(&[(6., 20.), (10., 20.)]),
        ],
        Icon::Undo => {
            let mut turn = l(&[(4., 11.)]);
            // Half a circle of radius 5 about (14, 16).
            for i in 0..=12 {
                let a = -FRAC_PI_2 + i as f32 * FRAC_PI_2 / 6.0;
                turn.push((14. + 5. * a.cos(), 16. + 5. * a.sin()));
            }
            turn.push((11., 21.));
            vec![l(&[(9., 6.), (4., 11.), (9., 16.)]), turn]
        }
        Icon::Skip => vec![
            l(&[(5., 6.), (12., 12.), (5., 18.), (5., 6.)]),
            l(&[(13., 6.), (20., 12.), (13., 18.), (13., 6.)]),
        ],
        Icon::File => vec![l(&[
            (4., 6.),
            (10., 6.),
            (12., 9.),
            (20., 9.),
            (20., 19.),
            (4., 19.),
            (4., 6.),
        ])],
        Icon::Pc => vec![
            l(&[(4., 5.), (20., 5.), (20., 16.), (4., 16.), (4., 5.)]),
            l(&[(9., 20.), (15., 20.)]),
        ],
        Icon::Ok => vec![l(&[(5., 12.5), (9.5, 17.), (19., 7.5)])],
        Icon::Warn => vec![
            l(&[(12., 4.), (21., 20.), (3., 20.), (12., 4.)]),
            l(&[(12., 10.), (12., 15.)]),
            l(&[(12., 17.5), (12., 18.)]),
        ],
        Icon::Close => vec![l(&[(6., 6.), (18., 18.)]), l(&[(18., 6.), (6., 18.)])],
        Icon::Home => vec![l(&[
            (4., 11.),
            (12., 4.),
            (20., 11.),
            (20., 20.),
            (4., 20.),
            (4., 11.),
        ])],
        Icon::Copy => vec![
            l(&[(8., 8.), (19., 8.), (19., 20.), (8., 20.), (8., 8.)]),
            l(&[(5., 16.), (5., 4.), (16., 4.)]),
        ],
        Icon::Keyboard => vec![
            l(&[(3., 6.), (21., 6.), (21., 18.), (3., 18.), (3., 6.)]),
            l(&[(7., 10.), (8., 10.)]),
            l(&[(11.5, 10.), (12.5, 10.)]),
            l(&[(16., 10.), (17., 10.)]),
            l(&[(8., 14.), (16., 14.)]),
        ],
    }
}

/// How much of each pixel the strokes cover.
pub struct Mask {
    pub side: u32,
    /// Pixels the mask reaches beyond the icon's square on each side.
    pub margin: u32,
    pub data: Vec<u8>,
}

pub fn mask(icon: Icon, size: u32) -> Mask {
    let k = size as f32 / 24.0;
    let margin = 1;
    let side = size + 2 * margin;
    let mut data = vec![0u8; (side * side) as usize];
    for line in lines(icon) {
        for seg in line.windows(2) {
            let at = |p: (f32, f32)| (p.0 * k + margin as f32, p.1 * k + margin as f32);
            let (a, b) = (at(seg[0]), at(seg[1]));
            let reach = k + 1.0;
            let lo = |v: f32| (v - reach).floor().max(0.0) as u32;
            let hi = |v: f32| ((v + reach).ceil().max(0.0) as u32).min(side);
            let d = (b.0 - a.0, b.1 - a.1);
            let len = (d.0 * d.0 + d.1 * d.1).max(1e-6);
            for y in lo(a.1.min(b.1))..hi(a.1.max(b.1)) {
                for x in lo(a.0.min(b.0))..hi(a.0.max(b.0)) {
                    let p = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                    let t = ((p.0 * d.0 + p.1 * d.1) / len).clamp(0.0, 1.0);
                    let (dx, dy) = (p.0 - d.0 * t, p.1 - d.1 * t);
                    let cov = (k - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                    let out = &mut data[(y * side + x) as usize];
                    *out = (*out).max((cov * 255.0) as u8);
                }
            }
        }
    }
    Mask { side, margin, data }
}
