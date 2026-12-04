//! きまぐれテンプテーション: the runtime's parts that only this game uses.

use silky_vm::{Flow, Value};

use crate::host::{flip_config, frames_ms, k1_fade_skipped, screen, Runtime, SCREEN};

impl Runtime {
    /// The effect speed setting of きまぐれテンプテーション
    /// (`/Config/DisplayEffect/Speed`): 0 normal, 1 fast, 2 off.
    pub(crate) fn k1_effect_speed(&self) -> u8 {
        match self.xml.get("/Config/DisplayEffect/Speed") {
            Some(&v @ 1..=2) => v as u8,
            _ => 0,
        }
    }

    /// What a right click does on the selection screens of
    /// きまぐれテンプテーション (`/Config/System`): 0 puts the buttons away,
    /// 1 turns auto read on or off, 2 opens the settings, 3 turns read
    /// skip (`/Config/OneMes`) on or off, 4 loads if a save exists (else the
    /// settings), 5 saves.
    pub(crate) fn k1_system_mode(&self) -> i32 {
        self.xml.get("/Config/System").copied().unwrap_or(0)
    }

    /// Whether the game asks its dialog number `n` (`/Config/Dialog/NN/
    /// Enable`, on by default). A dialog that is off answers yes by itself.
    pub(crate) fn k1_dialog_asked(&self, n: u32) -> bool {
        self.xml
            .get(&format!("/Config/Dialog/{n:02}/Enable"))
            .map_or(true, |&v| v != 0)
    }

    /// Writes the tick box of a dialog.
    pub(crate) fn k1_set_dialog_asked(&mut self, n: u32, asked: bool) {
        self.xml_set(&format!("/Config/Dialog/{n:02}/Enable"), asked as i32);
    }

    /// Whether the settings open on their sound page (`/Config/TopPage`
    /// 1): the page they were last left on.
    pub(crate) fn k1_top_page_sound(&self) -> bool {
        self.xml.get("/Config/TopPage") == Some(&1)
    }

    /// Keeps the settings page shown, for the next time they open.
    pub(crate) fn k1_set_top_page(&mut self, sound: bool) {
        self.xml_set("/Config/TopPage", sound as i32);
    }

    /// Turns a 0 or 1 configuration value over; any other value stays.
    pub(crate) fn k1_flip_config(&mut self, path: &str) {
        flip_config(&mut self.xml, path);
    }

    /// きまぐれテンプテーション's fades: with scene skip on they do
    /// nothing (the screen is not covered or uncovered); a fade out of a
    /// covered screen or a fade in of an open one does nothing either; and
    /// the wait that runs is not cut short by skip or clicks.
    pub(crate) fn k1_screen(&mut self, class: i32, sub: i32, args: &[Value]) -> Option<Flow> {
        if class != SCREEN || !(screen::FADE_OUT..=screen::RULE_IN).contains(&sub) {
            return None;
        }
        let n = |i: usize| args.get(i).map(Value::int).unwrap_or(0);
        let colour = |v: i32| v as u32 & 0xff_ffff;
        let rule = |i: usize| Some(n(i).max(0) as u32);
        let (out, colour, rule) = match (sub, args.len()) {
            (screen::FADE_OUT, 2) => (true, Some(colour(n(1))), None),
            (screen::FADE_IN, 1) => (false, None, None),
            (screen::RULE_OUT, 3) => (true, Some(colour(n(2))), rule(1)),
            (screen::RULE_IN, 2) => (false, None, rule(1)),
            _ => return None,
        };
        if k1_fade_skipped(self.scene_skip(), out, self.scene.cover.is_some()) {
            return Some(Flow::Continue);
        }
        self.scene.cover = colour;
        // The fade runs as a keyframe of the sprite animation: one frame at
        // least, and the effect speed applies (it is waited on).
        crate::games::kimaten1::effects::applied(
            &mut self.scene.effects,
            self.scene.background.as_deref(),
        );
        let frames = crate::games::apeiria::anim::speed_frames(n(0).max(1), self.k1_effect_speed());
        let flow = self.pause_for(frames_ms(frames), rule);
        self.k1_hold = matches!(flow, Flow::Yield);
        Some(flow)
    }
}
