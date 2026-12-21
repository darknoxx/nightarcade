//! Gemeinsame Retro-Helfer: Palette, RNG, Partikel, Screenshake, Text,
//! Scanlines und Nachthimmel (Sterne + Sternschnuppen).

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

pub struct Rng(u64);

impl Rng {
    pub fn new() -> Self {
        // unwrap_or_default statt unwrap: eine Systemuhr vor 1970 darf das
        // Spiel nicht zum Crashen bringen. Das |1 hält den Seed ≠ 0
        // (xorshift64 liefert ab Seed 0 nur Nullen).
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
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

    /// Zufälliger Wert in `0..n` — `n` muss größer als 0 sein.
    pub fn below(&mut self, n: i32) -> i32 {
        debug_assert!(n > 0, "Rng::below erwartet n > 0");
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

/// CRT-Off/On-Überblendung: Schwarze Balken schließen sich zur Mitte
/// (`collapse` 0→1) und öffnen wieder (1→0). In der Mitte bleibt ein heller
/// "Punkt" — der klassische Blick, wenn ein Röhrenfernseher aus-/angeht.
///
/// `collapse` = 0 bedeutet voll sichtbar (kein Balken), 1 = vollständig
/// kollabiert (nur die Mitte). Die Balken verdecken das Darunterliegende,
/// sodaß der sichtbare Streifen in der Mitte wie ein vertikal
/// kollabierendes Bild wirkt.
pub fn draw_crt(collapse: f32) {
    let c = collapse.clamp(0.0, 1.0);
    let half = WINDOW_H / 2.0;
    let bar = c * half;
    let black = Color::new(0.0, 0.0, 0.0, 1.0);
    // Oberer und untere Balken, schließen sich zur Mitte
    draw_rectangle(0.0, 0.0, WINDOW_W, bar, black);
    draw_rectangle(0.0, WINDOW_H - bar, WINDOW_W, bar, black);
    if c > 0.02 {
        // Heller "Punkt" in der Mitte: Glow-Band + helle Kernlinie
        let line_h = 2.0 + c * 5.0;
        draw_rectangle(
            0.0,
            half - line_h,
            WINDOW_W,
            line_h * 2.0,
            Color::new(0.45, 0.75, 1.0, c * 0.25),
        );
        draw_rectangle(
            0.0,
            half - line_h / 2.0,
            WINDOW_W,
            line_h,
            Color::new(0.85, 0.95, 1.0, c),
        );
    }
}

// ---------------- Nachthimmel (Menü-Hintergrund) ----------------

struct SkyStar {
    pos: Vec2,
    phase: f32,
    speed: f32,
    size: f32,
    color: Color, // alpha = Grundhelligkeit
}

struct ShootingStar {
    pos: Vec2,
    vel: Vec2,
    life: f32,
}

/// Dezent funkelnde Sterne + gelegentliche Sternschnuppen als
/// Hintergrund-Atmosphäre für das Menü.
pub struct NightSky {
    stars: Vec<SkyStar>,
    shooting: Vec<ShootingStar>,
    spawn_timer: f32,
    rng: Rng,
}

impl NightSky {
    pub fn new() -> Self {
        let mut rng = Rng::new();
        let mut stars = Vec::new();
        for _ in 0..90 {
            let color = match rng.below(10) {
                0 => Color::new(CYAN.r, CYAN.g, CYAN.b, 0.70),
                1 => Color::new(MAGENTA.r, MAGENTA.g, MAGENTA.b, 0.65),
                2 => Color::new(GOLD.r, GOLD.g, GOLD.b, 0.60),
                _ => Color::new(0.80, 0.86, 1.00, 0.40 + rng.below(30) as f32 / 100.0),
            };
            stars.push(SkyStar {
                pos: vec2(
                    rng.below(WINDOW_W as i32) as f32,
                    rng.below(WINDOW_H as i32) as f32,
                ),
                phase: rng.below(628) as f32 / 100.0,
                speed: 0.5 + rng.below(26) as f32 / 10.0,
                size: if rng.below(5) == 0 { 2.0 } else { 1.0 },
                color,
            });
        }
        NightSky {
            stars,
            shooting: vec![],
            spawn_timer: 1.5,
            rng,
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            self.spawn_shooting();
            self.spawn_timer = 4.0 + self.rng.below(60) as f32;
        }
        for s in self.shooting.iter_mut() {
            s.pos += s.vel * dt;
            s.life -= dt;
        }
        self.shooting.retain(|s| {
            s.life > 0.0
                && s.pos.x > -160.0
                && s.pos.x < WINDOW_W + 160.0
                && s.pos.y < WINDOW_H + 160.0
        });
    }

    fn spawn_shooting(&mut self) {
        // Vollrandom: jede Richtung möglich, Startpunkt irgendwo im Fenster
        let angle = (self.rng.below(360) as f32).to_radians();
        let speed = 320.0 + self.rng.below(320) as f32;
        let x = -60.0 + self.rng.below((WINDOW_W + 120.0) as i32) as f32;
        let y = -60.0 + self.rng.below((WINDOW_H + 120.0) as i32) as f32;
        self.shooting.push(ShootingStar {
            pos: vec2(x, y),
            vel: vec2(angle.cos() * speed, angle.sin() * speed),
            life: 2.5,
        });
    }

    pub fn draw(&self, t: f32) {
        for st in &self.stars {
            let tw = 0.5 + 0.5 * (t * st.speed + st.phase).sin();
            let a = st.color.a * (0.25 + 0.75 * tw);
            draw_rectangle(
                st.pos.x,
                st.pos.y,
                st.size,
                st.size,
                Color::new(st.color.r, st.color.g, st.color.b, a),
            );
        }
        for s in &self.shooting {
            self.draw_shooting(s);
        }
    }

    fn draw_shooting(&self, s: &ShootingStar) {
        let dir = s.vel.normalize();
        let tail_len = 120.0;
        let segs = 12;
        for i in 0..segs {
            let f0 = i as f32 / segs as f32;
            let f1 = (i + 1) as f32 / segs as f32;
            let p0 = s.pos - dir * (tail_len * f0);
            let p1 = s.pos - dir * (tail_len * f1);
            let a = 0.70 * (1.0 - f0);
            draw_line(
                p0.x,
                p0.y,
                p1.x,
                p1.y,
                2.2 - 1.6 * f0,
                Color::new(0.85, 0.95, 1.0, a),
            );
        }
        draw_circle(s.pos.x, s.pos.y, 2.0, WHITE);
        draw_circle(s.pos.x, s.pos.y, 4.5, Color::new(0.6, 0.9, 1.0, 0.25));
    }
}