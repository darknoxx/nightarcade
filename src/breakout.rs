//! SMASH — Breakout-Klassiker, zweites Spiel der NightArcade.

use crate::audio::Sounds;
use crate::combo::{draw_combo_hud, Combo};
use crate::initials::{discard_chars, Initials};
// Explizit, nicht nur per Glob: macroquad exportiert gleichnamige Farben
// (MAGENTA mit anderen Werten) — der explizite Import hat Vorrang.
use crate::retro::{GOLD, MAGENTA};
use crate::retro::*;
use crate::scores::Scores;
use macroquad::prelude::*;

const BOARD: f32 = 640.0;

const PADDLE_W: f32 = 96.0;
const PADDLE_H: f32 = 12.0;
const PADDLE_SPEED: f32 = 560.0; // mitgewachsen zur schnelleren Ball-Kurve
const PADDLE_Y: f32 = HUD_H + BOARD - 46.0;

const BALL_R: f32 = 7.0;
// Level 1 startet schon mit der alten Level-3-Geschwindigkeit (410),
// damit die ersten Runden nicht zu schleppend sind.
const BALL_SPEED_BASE: f32 = 410.0;
const BALL_SPEED_MAX: f32 = 640.0;
const BALL_SPEED_PER_LEVEL: f32 = 40.0;

const BRICK_COLS: i32 = 10;
const BRICK_ROWS: i32 = 6;
const BRICK_W: f32 = BOARD / BRICK_COLS as f32;
const BRICK_H: f32 = 26.0;
const BRICK_TOP: f32 = HUD_H + 56.0;
const BRICK_GAP: f32 = 3.0;
const BRICK_POINTS: u32 = 10;

const ROW_COLORS: [Color; 6] = [
    FOOD_COLOR,
    GOLD,
    NEON,
    CYAN,
    MAGENTA,
    Color::new(0.45, 0.55, 1.0, 1.0),
];

const DEATH_COLORS: [Color; 4] = [CYAN, WHITE, MAGENTA, NEON_DIM];

const START_LIVES: u32 = 3;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Playing,
    GameOver,
}

#[derive(PartialEq, Clone, Copy)]
pub enum BreakoutAction {
    Stay,
    BackToMenu,
}

fn brick_rect(col: i32, row: i32) -> Rect {
    Rect {
        x: col as f32 * BRICK_W + BRICK_GAP / 2.0,
        y: BRICK_TOP + row as f32 * BRICK_H + BRICK_GAP / 2.0,
        w: BRICK_W - BRICK_GAP,
        h: BRICK_H - BRICK_GAP,
    }
}

struct Ball {
    pos: Vec2,
    vel: Vec2,
    speed: f32,
}

pub struct Breakout {
    bricks: Vec<bool>,
    paddle_x: f32,
    ball: Ball,
    serving: bool,
    score: u32,
    best: u32,
    run_start_best: u32,
    lives: u32,
    level: u32,
    new_best: bool,
    initials_active: bool,
    initials: Initials,
    paused: bool,
    state: State,
    flash: f32,
    particles: Vec<Particle>,
    shake: Shake,
    shake_off: Vec2,
    rng: Rng,
    combo: Combo,
}

impl Breakout {
    pub fn new(best: u32) -> Self {
        let mut b = Breakout {
            bricks: vec![true; (BRICK_ROWS * BRICK_COLS) as usize],
            paddle_x: WINDOW_W / 2.0,
            ball: Ball {
                pos: vec2(WINDOW_W / 2.0, PADDLE_Y - BALL_R - 1.0),
                vel: vec2(0.0, 0.0),
                speed: BALL_SPEED_BASE,
            },
            serving: true,
            score: 0,
            best,
            run_start_best: best,
            lives: START_LIVES,
            level: 1,
            new_best: false,
            initials_active: false,
            initials: Initials::new(),
            paused: false,
            state: State::Playing,
            flash: 0.0,
            particles: vec![],
            shake: Shake::idle(),
            shake_off: vec2(0.0, 0.0),
            rng: Rng::new(),
            // Breakout-Ball rollt schnell — kompaktes Combo-Fenster.
            combo: Combo::new(2.0),
        };
        b.ball.pos = vec2(b.paddle_x, PADDLE_Y - BALL_R - 1.0);
        b
    }

    /// True, solange Initials eingegeben werden — main.rs sperrt dann den
    /// globalen M-Ton-Schalter, damit ein getipptes "M" nicht stummt.
    pub fn initials_typing(&self) -> bool {
        self.initials_active
    }

    pub fn update(
        &mut self,
        dt: f32,
        rng: &mut Rng,
        sounds: &mut Sounds,
        scores: &mut Scores,
    ) -> BreakoutAction {
        // ESC: erstes Mal pausieren, zweites Mal (oder im Game Over) beenden
        if is_key_pressed(KeyCode::Escape) {
            if self.state == State::Playing && !self.paused {
                self.paused = true;
                sounds.play(&sounds.pause);
            } else {
                return BreakoutAction::BackToMenu;
            }
        }

        // Zeichen-Queue wird von macroquad NICHT pro Frame geleert — solange
        // das Initials-Widget nicht aktiv ist, wegwerfen. Beim Spiel tippt man
        // WASD/AD; die Zeichen würden sich sonst ansammeln und das Widget fluten.
        if !self.initials_active {
            discard_chars();
        }

        match self.state {
            State::Playing => {
                if is_key_pressed(KeyCode::P) {
                    self.paused = !self.paused;
                    sounds.play(&sounds.pause);
                }
                // Leertaste setzt fort (nur wenn pausiert). Das Flag verhindert,
                // dass derselbe Druck den Ball direkt wieder startet.
                let mut resumed = false;
                if is_key_pressed(KeyCode::Space) && self.paused {
                    self.paused = false;
                    resumed = true;
                    sounds.play(&sounds.pause);
                }

                if !self.paused && !resumed {
                    // Combo-Uhr zählt nur bei laufendem Spiel herunter.
                    self.combo.update(dt);
                    // Paddle-Bewegung — is_key_down: kontinuierliche
                    // Bewegung, solange die Taste gehalten wird
                    let mut dir = 0.0f32;
                    if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) {
                        dir -= 1.0;
                    }
                    if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
                        dir += 1.0;
                    }
                    self.paddle_x += dir * PADDLE_SPEED * dt;
                    let half = PADDLE_W / 2.0;
                    self.paddle_x = self.paddle_x.clamp(half, WINDOW_W - half);

                    if self.serving {
                        self.ball.pos = vec2(self.paddle_x, PADDLE_Y - BALL_R - 1.0);
                        if is_key_pressed(KeyCode::Space)
                            || is_key_pressed(KeyCode::Enter)
                            || is_key_pressed(KeyCode::Up)
                        {
                            self.serving = false;
                            self.launch_ball();
                        }
                    } else {
                        self.step_ball(dt, sounds);
                        if self.bricks_left() == 0 && self.state == State::Playing {
                            self.next_level(sounds);
                        }
                    }

                    // Highscore sofort persistent speichern
                    scores.submit("smash", self.best);
                }
            }
            State::GameOver => {
                if self.initials_active {
                    // Solange Initials eingegeben werden, sind die Neustart-
                    // Tasten blockiert (Enter bestätigt jetzt).
                    if self.initials.update(sounds) {
                        scores.set_initials("smash", &self.initials.text());
                        self.initials_active = false;
                    }
                } else if is_key_pressed(KeyCode::R)
                    || is_key_pressed(KeyCode::Space)
                    || is_key_pressed(KeyCode::Enter)
                {
                    let best = self.best;
                    *self = Breakout::new(best);
                    sounds.play(&sounds.start);
                }
            }
        }

        if self.flash > 0.0 {
            self.flash -= dt;
        }
        update_particles(&mut self.particles, dt);
        self.shake_off = self.shake.offset(dt, rng);
        BreakoutAction::Stay
    }

    fn launch_ball(&mut self) {
        let a = self.rng.below(70) as f32 / 100.0 - 0.35;
        let dir = vec2(a.sin(), -a.cos());
        self.ball.vel = dir * self.ball.speed;
    }

    fn bricks_left(&self) -> usize {
        self.bricks.iter().filter(|&&alive| alive).count()
    }

    fn step_ball(&mut self, dt: f32, sounds: &Sounds) {
        // Substeps, damit der Ball bei hoher Geschwindigkeit nichts durchläuft
        let total = self.ball.vel.length() * dt;
        let steps = ((total / BALL_R).ceil() as i32).max(1);
        let sub_dt = dt / steps as f32;

        for _ in 0..steps {
            self.ball.pos += self.ball.vel * sub_dt;
            self.collide_walls();
            self.collide_paddle();
            self.collide_bricks(sounds);

            if self.ball.pos.y - BALL_R > HUD_H + BOARD {
                self.lose_life(sounds);
                return;
            }
        }
    }

    fn collide_walls(&mut self) {
        let r = BALL_R;
        if self.ball.pos.x - r < 0.0 {
            self.ball.pos.x = r;
            self.ball.vel.x = self.ball.vel.x.abs();
        }
        if self.ball.pos.x + r > WINDOW_W {
            self.ball.pos.x = WINDOW_W - r;
            self.ball.vel.x = -self.ball.vel.x.abs();
        }
        if self.ball.pos.y - r < HUD_H {
            self.ball.pos.y = HUD_H + r;
            self.ball.vel.y = self.ball.vel.y.abs();
        }
    }

    fn collide_paddle(&mut self) {
        if self.ball.vel.y <= 0.0 {
            return;
        }
        let px = self.paddle_x - PADDLE_W / 2.0;
        if self.ball.pos.y + BALL_R < PADDLE_Y
            || self.ball.pos.y - BALL_R > PADDLE_Y + PADDLE_H
            || self.ball.pos.x < px - BALL_R
            || self.ball.pos.x > px + PADDLE_W + BALL_R
        {
            return;
        }
        // Reflektionswinkel nach Trefferposition auf dem Paddle
        let hit = ((self.ball.pos.x - self.paddle_x) / (PADDLE_W / 2.0)).clamp(-1.0, 1.0);
        let angle = hit * 60.0f32.to_radians();
        self.ball.vel = vec2(angle.sin(), -angle.cos()) * self.ball.speed;
        self.ball.pos.y = PADDLE_Y - BALL_R;
        self.shake = Shake::new(0.05, 1.5);
    }

    fn collide_bricks(&mut self, sounds: &Sounds) {
        for row in 0..BRICK_ROWS {
            for col in 0..BRICK_COLS {
                let idx = (row * BRICK_COLS + col) as usize;
                if !self.bricks[idx] {
                    continue;
                }
                let rect = brick_rect(col, row);
                let cx = self.ball.pos.x.clamp(rect.x, rect.x + rect.w);
                let cy = self.ball.pos.y.clamp(rect.y, rect.y + rect.h);
                let dx = self.ball.pos.x - cx;
                let dy = self.ball.pos.y - cy;
                if dx * dx + dy * dy > BALL_R * BALL_R {
                    continue;
                }

                self.bricks[idx] = false;
                // Jeder Ziegel gibt BRICK_POINTS × Combo-Multiplikator.
                self.combo.hit();
                self.score += BRICK_POINTS * self.combo.multiplier();
                if self.score > self.best {
                    self.best = self.score;
                }
                self.reflect_off_brick(rect);

                let center = vec2(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
                let color = ROW_COLORS[row as usize];
                burst(
                    &mut self.particles,
                    &mut self.rng,
                    center,
                    &[color, WHITE, GOLD],
                    12,
                    150.0,
                    0.4,
                );
                self.shake = Shake::new(0.06, 2.0);
                sounds.play(&sounds.eat);
                return; // pro Substep höchstens ein Stein
            }
        }
    }

    fn reflect_off_brick(&mut self, rect: Rect) {
        let bcx = rect.x + rect.w / 2.0;
        let bcy = rect.y + rect.h / 2.0;
        let dx = self.ball.pos.x - bcx;
        let dy = self.ball.pos.y - bcy;
        let overlap_x = (rect.w / 2.0 + BALL_R) - dx.abs();
        let overlap_y = (rect.h / 2.0 + BALL_R) - dy.abs();

        if overlap_x < overlap_y {
            self.ball.vel.x = if dx > 0.0 { 1.0 } else { -1.0 } * self.ball.vel.x.abs();
            self.ball.pos.x += if dx > 0.0 { overlap_x } else { -overlap_x };
        } else {
            self.ball.vel.y = if dy > 0.0 { 1.0 } else { -1.0 } * self.ball.vel.y.abs();
            self.ball.pos.y += if dy > 0.0 { overlap_y } else { -overlap_y };
        }
    }

    fn lose_life(&mut self, sounds: &Sounds) {
        // Ball verloren -> Combo-Kette verfällt (Failure-Reset).
        self.combo.reset();
        self.lives -= 1;
        if self.lives == 0 {
            self.new_best = self.score > self.run_start_best && self.score > 0;
            // Echter Rekord → Initials-Eingabe aktivieren (Arcade-Style)
            self.initials_active = self.new_best;
            if self.new_best {
                self.initials = Initials::new();
            }
            sounds.play(&sounds.die);
            self.shake = Shake::new(0.5, 8.0);
            burst(
                &mut self.particles,
                &mut self.rng,
                self.ball.pos,
                &DEATH_COLORS,
                26,
                220.0,
                0.7,
            );
            self.state = State::GameOver;
        } else {
            self.serving = true;
            self.ball.vel = vec2(0.0, 0.0);
            self.shake = Shake::new(0.2, 4.0);
            sounds.play(&sounds.pause);
        }
    }

    fn next_level(&mut self, sounds: &Sounds) {
        self.level += 1;
        self.bricks = vec![true; (BRICK_ROWS * BRICK_COLS) as usize];
        self.serving = true;
        self.ball.vel = vec2(0.0, 0.0);
        self.ball.speed =
            (BALL_SPEED_BASE + BALL_SPEED_PER_LEVEL * (self.level - 1) as f32).min(BALL_SPEED_MAX);
        self.flash = 1.4;
        sounds.play(&sounds.start);
    }

    // ---------------- Zeichnen ----------------

    pub fn draw(&self, t: f32, sounds: &Sounds) {
        self.draw_hud();
        self.draw_board();

        match self.state {
            State::Playing if self.paused => self.draw_pause(t),
            State::GameOver => self.draw_game_over(t),
            _ => {}
        }

        if self.flash > 0.0 && self.state == State::Playing {
            centered_text(&format!("LEVEL {:02}", self.level), WINDOW_W, HUD_H + 290.0, 30.0, CYAN);
        }

        if self.state == State::Playing && self.serving && !self.paused && blink(t) {
            centered_text("PRESS SPACE TO LAUNCH", WINDOW_W, PADDLE_Y - 44.0, 16.0, LIGHTGRAY);
        }

        if sounds.muted {
            let s = "SOUND OFF";
            let w = measure_text(s, None, 14, 1.0).width;
            draw_text(s, WINDOW_W - 12.0 - w, HUD_H + BOARD - 16.0, 14.0, FOOD_COLOR);
        }
    }

    fn draw_hud(&self) {
        draw_rectangle(0.0, 0.0, WINDOW_W, HUD_H, HUD_BG);
        draw_rectangle(0.0, HUD_H - 3.0, WINDOW_W, 3.0, NEON_DIM);

        draw_text("SCORE", 14.0, 22.0, 13.0, DIM_TEXT);
        draw_text(format!("{:06}", self.score), 14.0, 52.0, 26.0, WHITE);

        let best = format!("{:06}", self.best);
        let bw = measure_text(&best, None, 26, 1.0).width;
        let lw = measure_text("HI-SCORE", None, 13, 1.0).width;
        draw_text("HI-SCORE", WINDOW_W - 14.0 - lw, 22.0, 13.0, DIM_TEXT);
        draw_text(&best, WINDOW_W - 14.0 - bw, 52.0, 26.0, GOLD);

        centered_text(&format!("LEVEL {:02}", self.level), WINDOW_W, 22.0, 13.0, DIM_TEXT);

        let n = self.lives as usize;
        if n > 0 {
            let gap = 16.0;
            let total_w = (n as f32 - 1.0) * gap;
            let start_x = (WINDOW_W - total_w) / 2.0;
            for i in 0..n {
                draw_circle(start_x + i as f32 * gap, 46.0, 5.0, NEON);
            }
        }
        draw_combo_hud(&self.combo);
    }

    fn draw_board(&self) {
        let (ox, oy) = (self.shake_off.x, self.shake_off.y);

        draw_rectangle(ox, HUD_H + oy, BOARD, BOARD, FIELD_BG);

        // Neon-Rahmen
        draw_rectangle(ox, HUD_H + oy, BOARD, 3.0, NEON);
        draw_rectangle(ox, HUD_H + oy + BOARD - 3.0, BOARD, 3.0, NEON);
        draw_rectangle(ox, HUD_H + oy, 3.0, BOARD, NEON);
        draw_rectangle(ox + BOARD - 3.0, HUD_H + oy, 3.0, BOARD, NEON);

        // Steine
        for row in 0..BRICK_ROWS {
            for col in 0..BRICK_COLS {
                let idx = (row * BRICK_COLS + col) as usize;
                if !self.bricks[idx] {
                    continue;
                }
                let rect = brick_rect(col, row);
                let color = ROW_COLORS[row as usize];
                draw_rectangle(
                    rect.x + ox - 2.0,
                    rect.y + oy - 2.0,
                    rect.w + 4.0,
                    rect.h + 4.0,
                    Color::new(color.r, color.g, color.b, 0.18),
                );
                draw_rectangle(rect.x + ox, rect.y + oy, rect.w, rect.h, color);
                draw_rectangle(rect.x + ox, rect.y + oy, rect.w, 2.0, Color::new(1.0, 1.0, 1.0, 0.25));
            }
        }

        // Paddle (Glow + Kern)
        let px = self.paddle_x - PADDLE_W / 2.0;
        draw_rectangle(
            px + ox - 3.0,
            PADDLE_Y + oy - 3.0,
            PADDLE_W + 6.0,
            PADDLE_H + 6.0,
            Color::new(CYAN.r, CYAN.g, CYAN.b, 0.20),
        );
        draw_rectangle(px + ox, PADDLE_Y + oy, PADDLE_W, PADDLE_H, CYAN);
        draw_rectangle(px + ox, PADDLE_Y + oy, PADDLE_W, 2.0, Color::new(1.0, 1.0, 1.0, 0.3));

        // Ball (Glow + Kern)
        draw_circle(
            self.ball.pos.x + ox,
            self.ball.pos.y + oy,
            BALL_R + 5.0,
            Color::new(WHITE.r, WHITE.g, WHITE.b, 0.18),
        );
        draw_circle(self.ball.pos.x + ox, self.ball.pos.y + oy, BALL_R, WHITE);

        draw_particles(&self.particles, ox, oy);
    }

    fn draw_pause(&self, t: f32) {
        draw_rectangle(0.0, 0.0, WINDOW_W, WINDOW_H, Color::new(0.0, 0.0, 0.0, 0.45));
        let size = 40.0;
        let tw = measure_text("PAUSED", None, size as u16, 1.0).width;
        let x = (WINDOW_W - tw) / 2.0;
        let y = HUD_H + 260.0;
        draw_text("PAUSED", x + 3.0, y + 3.0, size, Color::new(0.05, 0.40, 0.15, 1.0));
        draw_text("PAUSED", x, y, size, WHITE);
        if blink(t) {
            centered_text("PRESS SPACE TO CONTINUE", WINDOW_W, HUD_H + 320.0, 18.0, LIGHTGRAY);
        }
        centered_text("ESC: BACK TO MENU", WINDOW_W, HUD_H + 360.0, 14.0, DIM_TEXT);
    }

    fn draw_game_over(&self, t: f32) {
        draw_rectangle(0.0, 0.0, WINDOW_W, WINDOW_H, Color::new(0.0, 0.0, 0.0, 0.55));

        let size = 44.0;
        let tw = measure_text("GAME OVER", None, size as u16, 1.0).width;
        let x = (WINDOW_W - tw) / 2.0;
        let y = HUD_H + 250.0;
        draw_text("GAME OVER", x + 3.0, y + 3.0, size, Color::new(0.60, 0.10, 0.15, 1.0));
        draw_text("GAME OVER", x, y, size, WHITE);

        centered_text(&format!("SCORE {:06}", self.score), WINDOW_W, HUD_H + 300.0, 20.0, WHITE);
        centered_text(&format!("HI-SCORE {:06}", self.best), WINDOW_W, HUD_H + 330.0, 20.0, GOLD);

        if self.initials_active {
            // Initials-Eingabe übernimmt den unteren Bereich
            self.initials.draw(t, WINDOW_W, HUD_H + 364.0);
            centered_text("ESC: BACK TO MENU", WINDOW_W, HUD_H + 504.0, 14.0, DIM_TEXT);
            return;
        }

        if self.new_best {
            if self.initials.is_done() {
                centered_text(
                    &format!("NEW HI-SCORE! {}", self.initials.text()),
                    WINDOW_W,
                    HUD_H + 372.0,
                    18.0,
                    CYAN,
                );
            } else if blink(t) {
                centered_text("NEW HI-SCORE!", WINDOW_W, HUD_H + 372.0, 18.0, CYAN);
            }
        }
        if blink(t) {
            centered_text("PRESS R OR ENTER TO RESTART", WINDOW_W, HUD_H + 420.0, 18.0, LIGHTGRAY);
        }
        centered_text("ESC: BACK TO MENU", WINDOW_W, HUD_H + 460.0, 14.0, DIM_TEXT);
    }
}