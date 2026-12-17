//! Gemeinsame Retro-Helfer: Palette, RNG, Partikel, Screenshake, Text, Scanlines.

use macroquad::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------- Layout ----------------

pub const WINDOW_W: f32 = 640.0;
pub const WINDOW_H: f32 = 704.0;
pub const HUD_H: f32 = 64.0; // Score-Leiste oben

// ---------------- Retro-Palette ----------------

pub const BG: Color = Color::new(0.02, 0.03, 0.06, 1.0);
pub const FIELD_BG: Color = Color::new(0.04, 0.05, 0.09, 1.0);
pub const HUD_BG: Color = Color::new(0.01, 0.02, 0.04, 1.0);
pub const NEON: Color = Color::new(0.25, 0.95, 0.45, 1.0);
pub const NEON_DIM: Color = Color::new(0.15, 0.60, 0.30, 0.8);
pub const SNAKE_HEAD: Color = Color::new(0.45, 0.95, 0.50, 1.0);
pub const SNAKE_TAIL: Color = Color::new(0.10, 0.55, 0.28, 1.0);
pub const FOOD_COLOR: Color = Color::new(0.95, 0.30, 0.35, 1.0);
pub const GOLD: Color = Color::new(1.00, 0.80, 0.00, 1.0);
pub const CYAN: Color = Color::new(0.30, 0.90, 1.00, 1.0);
pub const MAGENTA: Color = Color::new(0.85, 0.20, 0.75, 1.0);
pub const DIM_TEXT: Color = Color::new(0.45, 0.48, 0.55, 1.0);

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

// ---------------- RNG (xorshift64, keine Extra-Dependency) ----------------

pub struct Rng(pub u64);

impl Rng {
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;
        Rng(nanos | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    pub fn below(&mut self, n: i32) -> i32 {
        (self.next_u64() % n as u64) as i32
    }
}

// ---------------- Screenshake ----------------

pub struct Shake {
    pub t: f32,
    pub total: f32,
    pub strength: f32,
}

impl Shake {
    pub fn new(duration: f32, strength: f32) -> Self {
        Shake { t: duration, total: duration, strength }
    }

    pub fn idle() -> Self {
        Shake { t: 0.0, total: 1.0, strength: 0.0 }
    }

    pub fn offset(&mut self, dt: f32, rng: &mut Rng) -> Vec2 {
        if self.t <= 0.0 {
            return vec2(0.0, 0.0);
        }
        self.t -= dt;
        let amp = self.strength * (self.t / self.total).max(0.0);
        vec2(
            (rng.below(200) as f32 / 100.0 - 1.0) * amp,
            (rng.below(200) as f32 / 100.0 - 1.0) * amp,
        )
    }
}

// ---------------- Partikel ----------------

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub color: Color,
    pub size: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn burst(
    particles: &mut Vec<Particle>,
    rng: &mut Rng,
    center: Vec2,
    colors: &[Color],
    count: usize,
    speed: f32,
    life: f32,
) {
    for i in 0..count {
        let angle = (i as f32 / count as f32) * 2.0 * std::f32::consts::PI
            + rng.below(628) as f32 / 100.0;
        let sp = speed * (0.5 + rng.below(100) as f32 / 100.0);
        let l = life * (0.6 + rng.below(80) as f32 / 100.0);
        particles.push(Particle {
            pos: center,
            vel: vec2(angle.cos() * sp, angle.sin() * sp),
            life: l,
            max_life: l,
            color: colors[rng.below(colors.len() as i32) as usize],
            size: 3.0 + rng.below(3) as f32,
        });
    }
}

pub fn update_particles(particles: &mut Vec<Particle>, dt: f32) {
    let drag = (1.0 - 2.2 * dt).max(0.0);
    for p in particles.iter_mut() {
        p.pos += p.vel * dt;
        p.vel *= drag;
        p.life -= dt;
    }
    particles.retain(|p| p.life > 0.0);
}

pub fn draw_particles(particles: &[Particle], ox: f32, oy: f32) {
    for p in particles {
        let a = (p.life / p.max_life).clamp(0.0, 1.0);
        draw_rectangle(
            p.pos.x + ox,
            p.pos.y + oy,
            p.size,
            p.size,
            Color::new(p.color.r, p.color.g, p.color.b, p.color.a * a),
        );
    }
}

// ---------------- Text & Effekte ----------------

pub fn blink(t: f32) -> bool {
    (t * 6.0).sin() > 0.0
}

pub fn centered_text(text: &str, full_width: f32, y: f32, size: f32, color: Color) {
    let w = measure_text(text, None, size as u16, 1.0).width;
    draw_text(text, (full_width - w) / 2.0, y, size, color);
}

/// CRT-Scanlines über das gesamte Fenster.
pub fn draw_scanlines() {
    let line = Color::new(0.0, 0.0, 0.0, 0.13);
    let mut y = 0.0;
    while y < WINDOW_H {
        draw_rectangle(0.0, y, WINDOW_W, 1.0, line);
        y += 2.0;
    }
}

/// Neon-Arcade-Joystick als Menü-Deko — steht für die ganze Sammlung,
/// nicht nur für ein einzelnes Spiel.
pub fn draw_pixel_joystick(cx: f32, cy: f32) {
    // Glow um den Knopf
    draw_circle(cx, cy - 20.0, 16.0, Color::new(MAGENTA.r, MAGENTA.g, MAGENTA.b, 0.13));

    // Stick
    draw_rectangle(cx - 3.0, cy - 20.0, 6.0, 26.0, CYAN);
    draw_rectangle(cx - 3.0, cy - 20.0, 2.0, 26.0, Color::new(1.0, 1.0, 1.0, 0.22));

    // Knopf
    draw_circle(cx, cy - 20.0, 8.0, MAGENTA);
    draw_circle(cx - 2.5, cy - 22.5, 2.5, Color::new(1.0, 1.0, 1.0, 0.55));

    // Basis (Plattform) mit Neon-Kanten
    draw_rectangle(cx - 26.0, cy + 6.0, 52.0, 12.0, HUD_BG);
    draw_rectangle(cx - 26.0, cy + 6.0, 52.0, 2.0, NEON);
    draw_rectangle(cx - 26.0, cy + 16.0, 52.0, 2.0, NEON_DIM);
    draw_rectangle(cx - 26.0, cy + 6.0, 2.0, 12.0, NEON_DIM);
    draw_rectangle(cx + 24.0, cy + 6.0, 2.0, 12.0, NEON_DIM);

    // Buttons auf der Basis
    draw_circle(cx - 13.0, cy + 12.0, 3.5, GOLD);
    draw_circle(cx + 13.0, cy + 12.0, 3.5, CYAN);

    // ein paar Funkel-Sterne (Night-Vibe)
    draw_rectangle(cx - 44.0, cy - 12.0, 2.0, 2.0, GOLD);
    draw_rectangle(cx + 42.0, cy - 6.0, 2.0, 2.0, CYAN);
    draw_rectangle(cx - 34.0, cy + 22.0, 2.0, 2.0, MAGENTA);
    draw_rectangle(cx + 36.0, cy + 20.0, 2.0, 2.0, NEON);
}