//! Optional cinematic sound effects via rodio.

use neuralink_config::AudioSettings;
use parking_lot::RwLock;
use rodio::{OutputStream, Sink, Source};
use std::time::Duration;

#[derive(Debug, Clone, Copy)]
pub enum SoundEffect {
    Boot,
    TransferComplete,
    ScanPing,
    Warning,
    PairingConfirm,
}

pub struct AudioSystem {
    settings: RwLock<AudioSettings>,
}

impl AudioSystem {
    pub fn new(settings: AudioSettings) -> Self {
        Self { settings: RwLock::new(settings) }
    }

    pub fn set_settings(&self, settings: AudioSettings) {
        *self.settings.write() = settings;
    }

    pub fn toggle_mute(&self) -> bool {
        let mut s = self.settings.write();
        s.enabled = !s.enabled;
        s.enabled
    }

    pub fn play(&self, effect: SoundEffect) {
        let settings = self.settings.read().clone();
        if !settings.enabled {
            return;
        }
        let enabled = match effect {
            SoundEffect::Boot => settings.boot_sound,
            SoundEffect::TransferComplete => settings.transfer_complete,
            SoundEffect::ScanPing => settings.scan_ping,
            SoundEffect::Warning => settings.warnings,
            SoundEffect::PairingConfirm => settings.pairing_confirm,
        };
        if !enabled {
            return;
        }

        if let Ok((_stream, handle)) = OutputStream::try_default() {
            if let Ok(sink) = Sink::try_new(&handle) {
                let sample = generate_tone(effect);
                sink.append(sample.amplify(settings.volume));
                sink.sleep_until_end();
            }
        }
    }

    pub fn play_async(&self, effect: SoundEffect) {
        let settings = self.settings.read().clone();
        std::thread::spawn(move || {
            let audio = AudioSystem { settings: RwLock::new(settings) };
            audio.play(effect);
        });
    }
}

/// Procedurally generated sci-fi tones (no external asset required).
fn generate_tone(effect: SoundEffect) -> impl Source<Item = f32> + Send {
    let (freq, duration_ms) = match effect {
        SoundEffect::Boot => (440.0, 800),
        SoundEffect::TransferComplete => (880.0, 400),
        SoundEffect::ScanPing => (1200.0, 150),
        SoundEffect::Warning => (220.0, 500),
        SoundEffect::PairingConfirm => (660.0, 300),
    };
    SineWave::new(freq, duration_ms)
}

struct SineWave {
    frequency: f32,
    sample_rate: f32,
    position: f32,
    remaining: usize,
}

impl SineWave {
    fn new(frequency: f32, duration_ms: u32) -> Self {
        let sample_rate = 44100.0;
        let samples = (sample_rate * duration_ms as f32 / 1000.0) as usize;
        Self { frequency, sample_rate, position: 0.0, remaining: samples }
    }
}

impl Iterator for SineWave {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let t = self.position / self.sample_rate;
        self.position += 1.0;
        let envelope = (self.remaining as f32 / 44100.0).min(1.0);
        Some((2.0 * std::f32::consts::PI * self.frequency * t).sin() * 0.3 * envelope)
    }
}

impl Source for SineWave {
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.remaining)
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        44100
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis((self.remaining as u64 * 1000) / 44100))
    }
}
