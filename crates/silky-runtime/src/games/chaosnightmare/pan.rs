//! `Game.1002.3` and `Game.1002.4`: a picture at twice its size slides
//! across the screen while it fades in and out. Both wait to the end.

use silky_format::akb::Image;
use std::sync::Arc;

use crate::assets::Assets;
use crate::canvas::Canvas;

/// One step of a picture: its length in frames, the horizontal place it
/// starts and ends at, and its opacity at both ends.
type Leg = (i32, (i32, i32), (i32, i32));

const CLEAR: (i32, i32) = (0, 0);
const FULL: (i32, i32) = (255, 255);
const COMES: (i32, i32) = (0, 255);
const GOES: (i32, i32) = (255, 0);

/// The two pictures of 1002.3, the lower first, and their steps: the
/// second comes in over the first halfway through the slide.
const TWO: [(&str, &[Leg]); 2] = [
    (
        "bg20c.akb",
        &[
            (80, (-640, -560), COMES),
            (80, (-560, -480), FULL),
            (160, (-480, -320), FULL),
            (160, (-320, -160), GOES),
        ],
    ),
    (
        "bg20.akb",
        &[
            (160, (-640, -480), CLEAR),
            (160, (-480, -320), COMES),
            (160, (-320, -160), FULL),
            (160, (-160, 0), GOES),
        ],
    ),
];
/// 1002.4 slides its picture to the right (0) or to the left.
const RIGHT: &[Leg] = &[
    (160, (-640, -480), COMES),
    (320, (-480, -160), FULL),
    (160, (-160, 0), GOES),
];
const LEFT: &[Leg] = &[
    (160, (0, -160), COMES),
    (320, (-160, -480), FULL),
    (160, (-480, -640), GOES),
];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pan {
    /// The picture of 1002.4; empty for the pair of 1002.3.
    pub name: String,
    pub left: bool,
    /// Frames since it began.
    pub at: i32,
}

impl Pan {
    pub fn pair() -> Self {
        Self {
            name: String::new(),
            left: false,
            at: 0,
        }
    }

    pub fn one(name: String, direction: i32) -> Self {
        Self {
            name,
            left: direction != 0,
            at: 0,
        }
    }

    /// Length of the whole slide in frames.
    pub fn frames(&self) -> i32 {
        640
    }

    pub fn step(&mut self) {
        self.at += 1;
    }

    pub fn over(&self) -> bool {
        self.at >= self.frames()
    }

    /// The pictures up now, bottom first: name, place and opacity.
    pub fn pictures(&self) -> Vec<(&str, i32, u8)> {
        let one = [(self.name.as_str(), if self.left { LEFT } else { RIGHT })];
        let list = if self.name.is_empty() {
            &TWO[..]
        } else {
            &one[..]
        };
        list.iter()
            .filter_map(|&(name, legs)| {
                let (x, alpha) = place(legs, self.at)?;
                (alpha > 0).then_some((name, x, alpha))
            })
            .collect()
    }

    pub fn draw(&self, canvas: &mut Canvas, assets: &mut Assets) {
        // The pair hangs from the top edge; the single picture shows its
        // middle.
        let y = if self.name.is_empty() { 0.0 } else { -360.0 };
        for (name, x, alpha) in self.pictures() {
            let Ok(img) = assets.image(name) else {
                continue;
            };
            draw_double(canvas, &img, x as f32, y, alpha);
        }
    }
}

fn place(legs: &[Leg], mut at: i32) -> Option<(i32, u8)> {
    for &(frames, (from, to), (a, b)) in legs {
        if at < frames {
            return Some((
                from + (to - from) * at / frames,
                (a + (b - a) * at / frames) as u8,
            ));
        }
        at -= frames;
    }
    None
}

fn draw_double(canvas: &mut Canvas, img: &Arc<Image>, x: f32, y: f32, alpha: u8) {
    let (w, h) = (img.width as f32 * 2.0, img.height as f32 * 2.0);
    let corners = [[x, y], [x + w, y], [x, y + h]];
    let part = (0, 0, img.width, img.height);
    canvas.draw_sprite(Some(img), part, corners, [255, 255, 255, alpha], false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_slide_is_as_long_as_the_wait() {
        let sum = |l: &[Leg]| l.iter().map(|l| l.0).sum::<i32>();
        assert_eq!(sum(TWO[1].1), Pan::pair().frames());
        assert_eq!(sum(RIGHT), 640);
        assert_eq!(sum(LEFT), 640);
    }

    #[test]
    fn the_second_picture_comes_in_over_the_first() {
        let mut p = Pan::pair();
        p.at = 40;
        assert_eq!(p.pictures(), vec![("bg20c.akb", -600, 127)]);
        p.at = 240;
        assert_eq!(
            p.pictures(),
            vec![("bg20c.akb", -400, 255), ("bg20.akb", -400, 127)]
        );
        p.at = 500;
        assert_eq!(p.pictures(), vec![("bg20.akb", -140, 224)]);
        p.at = 640;
        assert!(p.over() && p.pictures().is_empty());
    }

    #[test]
    fn one_picture_slides_either_way() {
        let mut p = Pan::one("bg22.akb".into(), 0);
        p.at = 160;
        assert_eq!(p.pictures(), vec![("bg22.akb", -480, 255)]);
        let mut p = Pan::one("bg22.akb".into(), 1);
        p.at = 160;
        assert_eq!(p.pictures(), vec![("bg22.akb", -160, 255)]);
    }
}
