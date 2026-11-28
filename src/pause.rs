// SPDX-License-Identifier: GPL-3.0-only
//! A 20ms energy envelope. Only chooses chunk boundaries; never discards speech.
#[derive(Default)]
pub struct Pause {
    sum: u64,
    samples: u32,
    reference: f64,
    quiet_samples: u32,
}
impl Pause {
    #[inline]
    pub fn sample(&mut self, sample: i16) {
        let sample = i64::from(sample);
        self.sum += (sample * sample) as u64;
        self.samples += 1;
        if self.samples == 320 {
            let energy = self.sum as f64 / 320.0;
            if energy <= (self.reference * 0.15).max(10000.0) {
                self.quiet_samples = self.quiet_samples.saturating_add(320);
            } else {
                self.quiet_samples = 0;
            }
            self.reference = self.reference * 0.98 + energy * 0.02;
            self.sum = 0;
            self.samples = 0;
        }
    }
    pub fn is_quiet(&self) -> bool {
        self.quiet_samples >= 3840
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brief_syllable_dips_do_not_split_but_a_pause_does() {
        let mut pause = Pause::default();
        for _ in 0..16000 * 3 {
            pause.sample(2000);
        }
        assert!(!pause.is_quiet());
        for _ in 0..1600 {
            pause.sample(150);
        }
        assert!(!pause.is_quiet());
        for _ in 0..3200 {
            pause.sample(150);
        }
        assert!(pause.is_quiet());
        for _ in 0..320 {
            pause.sample(2000);
        }
        assert!(!pause.is_quiet());
    }
    #[test]
    fn continuous_speech_does_not_create_false_pauses() {
        let mut pause = Pause::default();
        for i in 0..16000 * 30 {
            pause.sample(if i % 2 == 0 { 2000 } else { -2000 });
            assert!(!pause.is_quiet());
        }
    }
}
