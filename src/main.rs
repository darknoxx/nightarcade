use macroquad::prelude::*;
use macroquad::audio::{load_sound_from_bytes, play_sound_once, Sound};
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------- Layout & Retro-Palette ----------------

const GRID: i32 = 20; // Spielfeld: 20 x 20 Zellen
const CELL: f32 = 32.0; // Zellgröße in Pixeln
const BOARD: f32 = CELL * GRID as f32; // 640 x 640 Spielfeld
const HUD_H: f32 = 64.0; // Score-Leiste oben
const WINDOW_W: f32 = BOARD;
const WINDOW_H: f32 = BOARD + HUD_H;

const BG: Color = Color::new(0.02, 0.03, 0.06, 1.0);
const FIELD_BG: Color = Color::new(0.04, 0.05, 0.09, 1.0);
const HUD_BG: Color = Color::new(0.01, 0.02, 0.04, 1.0);
const NEON: Color = Color::new(0.25, 0.95, 0.45, 1.0);
const NEON_DIM: Color = Color::new(0.15, 0.60, 0.30, 0.8);
const SNAKE_HEAD: Color = Color::new(0.45, 0.95, 0.50, 1.0);
const SNAKE_TAIL: Color = Color::new(0.10, 0.55, 0.28, 1.0);
const FOOD_COLOR: Color = Color::new(0.95, 0.30, 0.35, 1.0);
const GOLD: Color = Color::new(1.00, 0.80, 0.00, 1.0);
const CYAN: Color = Color::new(0.30, 0.90, 1.00, 1.0);
const DIM_TEXT: Color = Color::new(0.45, 0.48, 0.55, 1.0);

// ---------------- Grundtypen ----------------

#[derive(Clone, Copy, PartialEq, Eq)]
struct Cell {
    x: i32,
    y: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn step(self) -> Cell {
        match self {
            Dir::Up => Cell { x: 0, y: -1 },
            Dir::Down => Cell { x: 0, y: 1 },
            Dir::Left => Cell { x: -1, y: 0 },
            Dir::Right => Cell { x: 1, y: 0 },
        }
    }
}

/// Kleiner xorshift64-Generator — keine Extra-Dependency nötig.
struct Rng(u64);

impl Rng {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;
        Rng(nanos | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: i32) -> i32 {
        (self.next_u64() % n as u64) as i32
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

// ---------------- Partikel & Screenshake ----------------

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    max_life: f32,
    color: Color,
    size: f32,
}

fn burst(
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

fn update_particles(particles: &mut Vec<Particle>, dt: f32) {
    let drag = (1.0 - 2.2 * dt).max(0.0);
    for p in particles.iter_mut() {
        p.pos += p.vel * dt;
        p.vel *= drag;
        p.life -= dt;
    }
    particles.retain(|p| p.life > 0.0);
}

fn draw_particles(particles: &[Particle], ox: f32, oy: f32) {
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

struct Shake {
    t: f32,
    total: f32,
    strength: f32,
}

impl Shake {
    fn new(duration: f32, strength: f32) -> Self {
        Shake {
            t: duration,
            total: duration,
            strength,
        }
    }

    fn offset(&mut self, dt: f32, rng: &mut Rng) -> Vec2 {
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

// ---------------- Retro-Sounds ( zur Laufzeit generiert) ----------------

const SAMPLE_RATE: u32 = 22050;

/// Erzeugt einen Square-Wave-Ton (Chip-Tune-Look) mit Attack/Release-Hüllkurve.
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
            (300.0 - 470.0 * t).max(45.0) * (1.0 + 0.06 * (2.0 * std::f32::consts::PI * 8.0 * t).sin())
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

struct Sounds {
    eat: Option<Sound>,
    die: Option<Sound>,
    start: Option<Sound>,
    pause: Option<Sound>,
    muted: bool,
}

impl Sounds {
    async fn load() -> Self {
        let s = Sounds {
            eat: load_sound_from_bytes(&to_wav(&eat_samples())).await.ok(),
            die: load_sound_from_bytes(&to_wav(&die_samples())).await.ok(),
            start: load_sound_from_bytes(&to_wav(&start_samples())).await.ok(),
            pause: load_sound_from_bytes(&to_wav(&pause_samples())).await.ok(),
            muted: false,
        };
        if s.eat.is_none() {
            eprintln!("Warnung: Sound konnte nicht geladen werden — Spiel läuft ohne Ton.");
        }
        s
    }

    fn play(&self, sound: &Option<Sound>) {
        if self.muted {
            return;
        }
        if let Some(s) = sound {
            play_sound_once(s);
        }
    }
}

// ---------------- Spiellogik ----------------

enum TickEvent {
    Nothing,
    Ate(Cell),
    Died,
}

struct Game {
    snake: Vec<Cell>, // Index 0 ist der Kopf
    dir: Dir,         // Richtung, die im letzten Tick angewendet wurde
    pending_dir: Dir, // Richtung für den nächsten Tick
    food: Cell,
    score: u32,
    best: u32,
    run_start_best: u32,
    dead: bool,
    paused: bool,
    rng: Rng,
}

impl Game {
    fn new(best: u32) -> Self {
        let mut g = Game {
            snake: vec![
                Cell { x: GRID / 2, y: GRID / 2 },
                Cell { x: GRID / 2 - 1, y: GRID / 2 },
                Cell { x: GRID / 2 - 2, y: GRID / 2 },
            ],
            dir: Dir::Right,
            pending_dir: Dir::Right,
            food: Cell { x: 0, y: 0 },
            score: 0,
            best,
            run_start_best: best,
            dead: false,
            paused: false,
            rng: Rng::new(),
        };
        g.spawn_food();
        g
    }

    fn spawn_food(&mut self) {
        loop {
            let c = Cell {
                x: self.rng.below(GRID),
                y: self.rng.below(GRID),
            };
            if !self.snake.contains(&c) {
                self.food = c;
                return;
            }
        }
    }

    /// Richtungswechsel nur erlauben, wenn er nicht zur im letzten Tick
    /// angewendeten Richtung das Gegenteil wäre — sonst könnte ein schneller
    /// Doppel-Tastendruck innerhalb eines Ticks die Schlange um 180° wenden.
    fn turn(&mut self, d: Dir) {
        let opposite = match (self.dir, d) {
            (Dir::Up, Dir::Down) | (Dir::Down, Dir::Up) | (Dir::Left, Dir::Right)
            | (Dir::Right, Dir::Left) => true,
            _ => false,
        };
        if !opposite {
            self.pending_dir = d;
        }
    }

    fn tick(&mut self) -> TickEvent {
        if self.dead || self.paused {
            return TickEvent::Nothing;
        }
        self.dir = self.pending_dir;
        let d = self.dir.step();
        let head = Cell {
            x: self.snake[0].x + d.x,
            y: self.snake[0].y + d.y,
        };

        // Kollision mit der Wand
        if head.x < 0 || head.x >= GRID || head.y < 0 || head.y >= GRID {
            self.dead = true;
            return TickEvent::Died;
        }

        // Kollision mit dem eigenen Schwanz. Die letzte Schwanzzelle räumt in
        // diesem Tick ohnehin frei, dorthin einzufahren ist erlaubt.
        let tail = self.snake.len() - 1;
        if self
            .snake
            .iter()
            .enumerate()
            .any(|(i, s)| *s == head && i != tail)
        {
            self.dead = true;
            return TickEvent::Died;
        }

        self.snake.insert(0, head);
        if head == self.food {
            let eaten = self.food;
            self.score += 1;
            if self.score > self.best {
                self.best = self.score;
            }
            self.spawn_food();
            TickEvent::Ate(eaten)
        } else {
            self.snake.pop();
            TickEvent::Nothing
        }
    }

    /// Tick-Dauer in Sekunden — wird mit jedem Futterstück etwas schneller.
    fn tick_duration(&self) -> f32 {
        (0.13 - 0.002 * self.score as f32).max(0.06)
    }
}

#[derive(PartialEq, Clone, Copy)]
enum AppState {
    Title,
    Playing,
    GameOver,
}

fn cell_center(c: Cell) -> Vec2 {
    vec2((c.x as f32 + 0.5) * CELL, HUD_H + (c.y as f32 + 0.5) * CELL)
}

fn window_conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: macroquad::miniquad::conf::Conf {
            window_title: "Snake".to_string(),
            window_width: WINDOW_W as i32,
            window_height: WINDOW_H as i32,
            window_resizable: false,
            ..Default::default()
        },
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut sounds = Sounds::load().await;
    let mut game = Game::new(0);
    let mut state = AppState::Title;
    let mut acc = 0.0;
    let mut rng = Rng::new();
    let mut particles: Vec<Particle> = vec![];
    let mut shake = Shake { t: 0.0, total: 1.0, strength: 0.0 };
    let mut new_best = false;

    const EAT_COLORS: [Color; 4] = [
        FOOD_COLOR,
        Color::new(1.0, 0.63, 0.0, 1.0),
        GOLD,
        WHITE,
    ];
    const DEATH_COLORS: [Color; 4] = [
        SNAKE_HEAD,
        WHITE,
        FOOD_COLOR,
        NEON_DIM,
    ];

    loop {
        // dt kappen, damit die Schlange nach z. B. Minimizieren nicht
        // viele Ticks in einem Frame "teleportiert".
        let dt = get_frame_time().min(0.25);
        let t = get_time() as f32;

        // ------- Eingabe & Zustandsmaschine -------
        match state {
            AppState::Title => {
                if is_key_pressed(KeyCode::Space)
                    || is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Up)
                    || is_key_pressed(KeyCode::Down)
                    || is_key_pressed(KeyCode::Left)
                    || is_key_pressed(KeyCode::Right)
                    || is_key_pressed(KeyCode::W)
                    || is_key_pressed(KeyCode::A)
                    || is_key_pressed(KeyCode::S)
                    || is_key_pressed(KeyCode::D)
                    || is_key_pressed(KeyCode::R)
                {
                    game = Game::new(game.best);
                    state = AppState::Playing;
                    acc = 0.0;
                    particles.clear();
                    sounds.play(&sounds.start);
                }
            }
            AppState::Playing => {
                if is_key_pressed(KeyCode::P) {
                    game.paused = !game.paused;
                    sounds.play(&sounds.pause);
                }
                if is_key_pressed(KeyCode::M) {
                    sounds.muted = !sounds.muted;
                }
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                    game.turn(Dir::Up);
                }
                if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                    game.turn(Dir::Down);
                }
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                    game.turn(Dir::Left);
                }
                if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                    game.turn(Dir::Right);
                }
                if !game.paused {
                    acc += dt;
                    while acc >= game.tick_duration() && state == AppState::Playing {
                        match game.tick() {
                            TickEvent::Ate(c) => {
                                sounds.play(&sounds.eat);
                                shake = Shake::new(0.08, 2.0);
                                burst(&mut particles, &mut rng, cell_center(c), &EAT_COLORS, 16, 160.0, 0.5);
                            }
                            TickEvent::Died => {
                                sounds.play(&sounds.die);
                                shake = Shake::new(0.5, 8.0);
                                new_best = game.score > game.run_start_best && game.score > 0;
                                burst(&mut particles, &mut rng, cell_center(game.snake[0]), &DEATH_COLORS, 26, 220.0, 0.7);
                                state = AppState::GameOver;
                            }
                            TickEvent::Nothing => {}
                        }
                        acc -= game.tick_duration();
                    }
                }
            }
            AppState::GameOver => {
                if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::Space) {
                    game = Game::new(game.best);
                    state = AppState::Playing;
                    acc = 0.0;
                    particles.clear();
                    new_best = false;
                    sounds.play(&sounds.start);
                }
            }
        }

        // ------- Effekte aktualisieren -------
        update_particles(&mut particles, dt);
        let shake_off = shake.offset(dt, &mut rng);

        draw(t, &game, state, &particles, shake_off, new_best, &sounds);
        next_frame().await;
    }
}

// ---------------- Zeichnen ----------------

fn blink(t: f32) -> bool {
    (t * 6.0).sin() > 0.0
}

fn centered_text(text: &str, y: f32, size: f32, color: Color) {
    let w = measure_text(text, None, size as u16, 1.0).width;
    draw_text(text, (WINDOW_W - w) / 2.0, y, size, color);
}

fn draw(
    t: f32,
    game: &Game,
    state: AppState,
    particles: &[Particle],
    shake_off: Vec2,
    new_best: bool,
    sounds: &Sounds,
) {
    clear_background(BG);

    draw_hud(game);
    draw_board(game, state, particles, shake_off, t);

    match state {
        AppState::Title => draw_title(t),
        AppState::Playing if game.paused => draw_pause(t),
        AppState::GameOver => draw_game_over(game, new_best, t),
        _ => {}
    }

    if sounds.muted {
        let s = "SOUND OFF";
        let w = measure_text(s, None, 14, 1.0).width;
        draw_text(s, WINDOW_W - 12.0 - w, HUD_H + BOARD - 16.0, 14.0, FOOD_COLOR);
    }

    draw_scanlines();
}

fn draw_hud(game: &Game) {
    draw_rectangle(0.0, 0.0, WINDOW_W, HUD_H, HUD_BG);
    draw_rectangle(0.0, HUD_H - 3.0, WINDOW_W, 3.0, NEON_DIM);

    draw_text("SCORE", 14.0, 22.0, 13.0, DIM_TEXT);
    draw_text(&format!("{:06}", game.score), 14.0, 52.0, 26.0, WHITE);

    let best = format!("{:06}", game.best);
    let bw = measure_text(&best, None, 26, 1.0).width;
    let lw = measure_text("HI-SCORE", None, 13, 1.0).width;
    draw_text("HI-SCORE", WINDOW_W - 14.0 - lw, 22.0, 13.0, DIM_TEXT);
    draw_text(&best, WINDOW_W - 14.0 - bw, 52.0, 26.0, GOLD);
}

fn draw_board(game: &Game, state: AppState, particles: &[Particle], off: Vec2, t: f32) {
    let (ox, oy) = (off.x, off.y);

    // Spielfeld-Hintergrund
    draw_rectangle(ox, HUD_H + oy, BOARD, BOARD, FIELD_BG);

    // dezentes Grid
    let grid = Color::new(0.10, 0.45, 0.28, 0.16);
    for i in 0..=GRID {
        draw_rectangle(ox + i as f32 * CELL, HUD_H + oy, 1.0, BOARD, grid);
        draw_rectangle(ox, HUD_H + oy + i as f32 * CELL, BOARD, 1.0, grid);
    }

    // Neon-Rahmen
    draw_rectangle(ox, HUD_H + oy, BOARD, 3.0, NEON);
    draw_rectangle(ox, HUD_H + oy + BOARD - 3.0, BOARD, 3.0, NEON);
    draw_rectangle(ox, HUD_H + oy, 3.0, BOARD, NEON);
    draw_rectangle(ox + BOARD - 3.0, HUD_H + oy, 3.0, BOARD, NEON);

    if state == AppState::Title {
        return;
    }

    // Futter (pulsierend, mit Glow)
    let pulse = 1.0 + 0.15 * (t * 5.0).sin();
    let r = CELL * 0.30 * pulse;
    let fc = cell_center(game.food);
    draw_circle(fc.x + ox, fc.y + oy, r + 5.0, Color::new(FOOD_COLOR.r, FOOD_COLOR.g, FOOD_COLOR.b, 0.18));
    draw_circle(fc.x + ox, fc.y + oy, r, FOOD_COLOR);
    draw_rectangle(
        fc.x + ox - r * 0.4,
        fc.y + oy - r * 0.6,
        3.0,
        3.0,
        Color::new(1.0, 0.85, 0.85, 0.9),
    );

    // Schlange: Glow + Kern, Farbverlauf Kopf -> Schwanz, Flicker bei Game Over
    let flicker = game.dead && ((t * 14.0) as i32) % 2 == 0;
    let head_color = if flicker { WHITE } else { SNAKE_HEAD };
    let tail_color = if flicker { FOOD_COLOR } else { SNAKE_TAIL };
    let n = game.snake.len();
    for (i, seg) in game.snake.iter().enumerate() {
        let tr = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.0 };
        let color = lerp_color(head_color, tail_color, tr);
        let px = ox + seg.x as f32 * CELL;
        let py = HUD_H + oy + seg.y as f32 * CELL;
        draw_rectangle(px, py, CELL, CELL, Color::new(color.r, color.g, color.b, 0.20));
        draw_rectangle(px + 2.5, py + 2.5, CELL - 5.0, CELL - 5.0, color);
    }

    // Augen auf dem Kopf (nur lebend)
    if !game.dead {
        let head = game.snake[0];
        let f = game.dir.step();
        let side = vec2(-f.y as f32, f.x as f32);
        let c = cell_center(head);
        let eye = Color::new(0.03, 0.05, 0.08, 1.0);
        for s in [-1.0f32, 1.0] {
            let p = c + vec2(f.x as f32 * 6.0 + side.x * s * 5.0, f.y as f32 * 6.0 + side.y * s * 5.0);
            draw_rectangle(p.x + ox - 2.5, p.y + oy - 2.5, 5.0, 5.0, eye);
        }
    }

    draw_particles(particles, ox, oy);
}

fn draw_title(t: f32) {
    // Großer Titel mit Schatten
    let size = 56.0;
    let tw = measure_text("SNAKE", None, size as u16, 1.0).width;
    let x = (WINDOW_W - tw) / 2.0;
    let y = HUD_H + 170.0;
    draw_text("SNAKE", x + 4.0, y + 4.0, size, Color::new(0.05, 0.40, 0.15, 1.0));
    draw_text("SNAKE", x, y, size, WHITE);

    draw_pixel_snake(WINDOW_W / 2.0, HUD_H + 250.0);

    if blink(t) {
        centered_text("PRESS ANY KEY", HUD_H + 420.0, 20.0, WHITE);
    }
    let hint = "ARROWS/WASD STEER · P PAUSE · M SOUND · R RESTART";
    let hw = measure_text(hint, None, 14, 1.0).width;
    draw_text(hint, (WINDOW_W - hw) / 2.0, HUD_H + 470.0, 14.0, DIM_TEXT);
}

/// Deko-Schlange im Pixel-Look (Treppchen-Verlauf) mit Apfel.
fn draw_pixel_snake(cx: f32, cy: f32) {
    let path: [(i32, i32); 11] = [
        (0, 0), (1, 0), (2, 0), (2, 1), (3, 1), (4, 1),
        (4, 2), (5, 2), (6, 2), (6, 3), (7, 3),
    ];
    let cs = 13.0;
    let x0 = cx - 9.0 * cs / 2.0;
    let y0 = cy;
    let n = path.len() as f32 - 1.0;
    for (i, &(px, py)) in path.iter().enumerate() {
        let tr = i as f32 / n;
        let color = lerp_color(SNAKE_TAIL, SNAKE_HEAD, tr);
        draw_rectangle(x0 + px as f32 * cs, y0 + py as f32 * cs, cs - 1.0, cs - 1.0, color);
    }
    // Kopf mit Augen (schaut zum Apfel)
    let hx = x0 + 7.0 * cs;
    let hy = y0 + 3.0 * cs;
    let eye = Color::new(0.03, 0.05, 0.08, 1.0);
    draw_rectangle(hx + cs - 6.0, hy + 3.0, 2.0, 2.0, eye);
    draw_rectangle(hx + cs - 6.0, hy + cs - 5.0, 2.0, 2.0, eye);
    // Apfel
    let ax = x0 + 8.0 * cs;
    draw_rectangle(ax, hy, cs - 1.0, cs - 1.0, FOOD_COLOR);
    draw_rectangle(ax + cs - 5.0, hy - 3.0, 3.0, 3.0, NEON);
}

fn draw_pause(t: f32) {
    draw_rectangle(0.0, 0.0, WINDOW_W, WINDOW_H, Color::new(0.0, 0.0, 0.0, 0.45));
    let size = 40.0;
    let tw = measure_text("PAUSED", None, size as u16, 1.0).width;
    let x = (WINDOW_W - tw) / 2.0;
    let y = HUD_H + 260.0;
    draw_text("PAUSED", x + 3.0, y + 3.0, size, Color::new(0.05, 0.40, 0.15, 1.0));
    draw_text("PAUSED", x, y, size, WHITE);
    if blink(t) {
        centered_text("PRESS P TO CONTINUE", HUD_H + 320.0, 18.0, LIGHTGRAY);
    }
}

fn draw_game_over(game: &Game, new_best: bool, t: f32) {
    draw_rectangle(0.0, 0.0, WINDOW_W, WINDOW_H, Color::new(0.0, 0.0, 0.0, 0.55));

    let size = 44.0;
    let tw = measure_text("GAME OVER", None, size as u16, 1.0).width;
    let x = (WINDOW_W - tw) / 2.0;
    let y = HUD_H + 250.0;
    draw_text("GAME OVER", x + 3.0, y + 3.0, size, Color::new(0.60, 0.10, 0.15, 1.0));
    draw_text("GAME OVER", x, y, size, WHITE);

    centered_text(&format!("SCORE {:06}", game.score), HUD_H + 300.0, 20.0, WHITE);
    centered_text(&format!("HI-SCORE {:06}", game.best), HUD_H + 330.0, 20.0, GOLD);
    if new_best && blink(t) {
        centered_text("NEW HI-SCORE!", HUD_H + 372.0, 18.0, CYAN);
    }
    if blink(t) {
        centered_text("PRESS R TO RESTART", HUD_H + 420.0, 18.0, LIGHTGRAY);
    }
}

/// CRT-Scanlines über dem gesamten Fenster.
fn draw_scanlines() {
    let line = Color::new(0.0, 0.0, 0.0, 0.13);
    let mut y = 0.0;
    while y < WINDOW_H {
        draw_rectangle(0.0, y, WINDOW_W, 1.0, line);
        y += 2.0;
    }
}