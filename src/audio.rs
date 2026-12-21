//! Retro-Sounds: werden zur Laufzeit als Square-Wellen generiert (Chip-Tune-Look),
//! keine Audio-Assets nötig.

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};

const SAMPLE_RATE: u32 = 22050;

/// Erzeugt einen Square-Wave-Ton mit Attack/Release-Hüllkurve.
fn tone(freq: impl Fn(f32) -> f32, duration: f32, amp: f32) -> Vec<f32> {
    let n = (duration * SAMPLE_RATE as f32) as usize;
    let mut phase: f32 = 0.0;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        phase += 2.0 * std::f32::consts::PI * freq(t) / SAMPLE_RATE as f32;
        let sq = if phase.fract() < 0.5 { 1.0 } else { -1.0 };
        let env = (t / 0.004).min(1.0) * ((duration - t) / 0.02).clamp(0.0, 1.0);
        out.push(sq * amp * env);
    }
    out
}

fn eat_samples() -> Vec<f32> {
    let mut v = tone(|_| 988.0, 0.06, 0.45);
    v.extend(tone(|_| 1319.0, 0.13, 0.45));
    v
}

fn die_samples() -> Vec<f32> {
    tone(
        |t| {
            (300.0 - 470.0 * t).max(45.0)
                * (1.0 + 0.06 * (2.0 * std::f32::consts::PI * 8.0 * t).sin())
        },
        0.6,
        0.5,
    )
}

fn start_samples() -> Vec<f32> {
    let mut v = Vec::new();
    for (f, d) in [(262.0, 0.06), (330.0, 0.06), (392.0, 0.06), (523.0, 0.16)] {
        v.extend(tone(move |_| f, d, 0.4));
    }
    v
}

fn pause_samples() -> Vec<f32> {
    tone(|_| 660.0, 0.07, 0.35)
}

fn select_samples() -> Vec<f32> {
    tone(|_| 523.0, 0.05, 0.3)
}

fn denied_samples() -> Vec<f32> {
    tone(|_| 150.0, 0.12, 0.3)
}

fn shoot_samples() -> Vec<f32> {
    tone(|t| (900.0 - 1100.0 * t).max(300.0), 0.05, 0.2)
}

fn explode_samples() -> Vec<f32> {
    tone(|t| (600.0 - 900.0 * t).max(50.0), 0.2, 0.42)
}

fn hit_samples() -> Vec<f32> {
    tone(|t| (180.0 - 80.0 * t).max(60.0), 0.28, 0.5)
}

fn dash_samples() -> Vec<f32> {
    tone(|t| (700.0 - 500.0 * t).max(180.0), 0.1, 0.3)
}

fn pickup_samples() -> Vec<f32> {
    let mut v = tone(|_| 660.0, 0.05, 0.4);
    v.extend(tone(|_| 880.0, 0.05, 0.4));
    v.extend(tone(|_| 1320.0, 0.09, 0.4));
    v
}

fn shield_samples() -> Vec<f32> {
    tone(|t| (1400.0 - 600.0 * t).max(500.0), 0.12, 0.35)
}

/// 16-Bit-PCM-Mono-WAV-Encoder.
fn to_wav(samples: &[f32]) -> Vec<u8> {
    let data_bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // Mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub struct Sounds {
    pub eat: Option<Sound>,
    pub die: Option<Sound>,
    pub start: Option<Sound>,
    pub pause: Option<Sound>,
    pub select: Option<Sound>,
    pub denied: Option<Sound>,
    pub shoot: Option<Sound>,
    pub explode: Option<Sound>,
    pub hit: Option<Sound>,
    pub dash: Option<Sound>,
    pub pickup: Option<Sound>,
    pub shield: Option<Sound>,
    pub muted: bool,
    /// Lautstärke 0.0..=1.0 — wird von main.rs aus den Settings gesetzt.
    pub volume: f32,
}

impl Sounds {
    pub async fn load() -> Self {
        let s = Sounds {
            eat: load_sound_from_bytes(&to_wav(&eat_samples())).await.ok(),
            die: load_sound_from_bytes(&to_wav(&die_samples())).await.ok(),
            start: load_sound_from_bytes(&to_wav(&start_samples())).await.ok(),
            pause: load_sound_from_bytes(&to_wav(&pause_samples())).await.ok(),
            select: load_sound_from_bytes(&to_wav(&select_samples())).await.ok(),
            denied: load_sound_from_bytes(&to_wav(&denied_samples())).await.ok(),
            shoot: load_sound_from_bytes(&to_wav(&shoot_samples())).await.ok(),
            explode: load_sound_from_bytes(&to_wav(&explode_samples())).await.ok(),
            hit: load_sound_from_bytes(&to_wav(&hit_samples())).await.ok(),
            dash: load_sound_from_bytes(&to_wav(&dash_samples())).await.ok(),
            pickup: load_sound_from_bytes(&to_wav(&pickup_samples())).await.ok(),
            shield: load_sound_from_bytes(&to_wav(&shield_samples())).await.ok(),
            muted: false,
            volume: 0.25, // Default; main.rs überschreibt aus den Settings
        };
        if s.eat.is_none() {
            eprintln!("Warnung: Sound konnte nicht geladen werden — Spiel läuft ohne Ton.");
        }
        s
    }

    pub fn play(&self, sound: &Option<Sound>) {
        if self.muted {
            return;
        }
        if let Some(s) = sound {
            play_sound(s, PlaySoundParams { looped: false, volume: self.volume });
        }
    }
}