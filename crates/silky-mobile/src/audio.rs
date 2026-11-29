// SPDX-License-Identifier: GPL-3.0-or-later
//! Sound output: the host's audio callback pulls the session's mixer.
use silky_runtime::audio::Mixer;

pub const SAMPLE_RATE: u32 = 48_000;

/// A handle on the session's mixer, for the host's audio thread.
pub struct AudioOutput {
    mixer: Mixer,
}

impl AudioOutput {
    pub fn new(mixer: Mixer) -> Self {
        Self { mixer }
    }

    /// Fills `out` (interleaved stereo) with what the game plays now.
    pub fn render(&self, out: &mut [f32]) {
        self.mixer.fill(out, 2);
    }
}
