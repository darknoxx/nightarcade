//! SIZZLE — der Snake-Klassiker, erstes Spiel der NightArcade.

use crate::audio::Sounds;
use crate::combo::{draw_combo_hud, Combo};
use crate::initials::{discard_chars, Initials};
// Explizit, nicht nur per Glob: macroquad exportiert ein gleichnamiges GOLD.
use crate::retro::GOLD;
use crate::retro::*;
use crate::scores::Scores;
use macroquad::prelude::*;

const GRID: i32 = 20; // Spielfeld: 20 x 20 Zellen
const CELL: f32 = 32.0; // Zellgröße in Pixeln
const BOARD: f32 = CELL * GRID as f32; // 640 x 640 Spielfeld

const EAT_COLORS: [Color; 4] = [FOOD_COLOR, Color::new(1.0, 0.63, 0.0, 1.0), GOLD, WHITE];
const DEATH_COLORS: [Color; 4] = [SNAKE_HEAD, WHITE, FOOD_COLOR, NEON_DIM];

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

enum TickEvent {
    Nothing,
    Ate(Cell),
    Died,
    Won, // Feld komplett gefüllt — Sieg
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
    combo: Combo,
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
            // Snake ist methodischer — etwas größeres Fenster als die anderen Spiele.
            combo: Combo::new(3.0),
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
        let opposite = matches!(
            (self.dir, d),
            (Dir::Up, Dir::Down) | (Dir::Down, Dir::Up) | (Dir::Left, Dir::Right)
                | (Dir::Right, Dir::Left)
        );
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
            // Futter gibt 1 Punkt × Combo-Multiplikator; die Kette verlängert
            // sich mit jedem Fressen innerhalb des Fensters.
            self.combo.hit();
            self.score += self.combo.multiplier();
            if self.score > self.best {
                self.best = self.score;
            }
            // Feld voll = Sieg. Wichtig: hier nicht mehr spawnen — es gibt
            // keine freie Zelle mehr, spawn_food() würde in eine
            // Endlosschleife laufen und das Spiel aufhängen.
            if self.snake.len() >= (GRID * GRID) as usize {
                return TickEvent::Won;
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
enum State {
    Playing,
    GameOver,
}

fn cell_center(c: Cell) -> Vec2 {
    vec2((c.x as f32 + 0.5) * CELL, HUD_H + (c.y as f32 + 0.5) * CELL)
}

// ---------------- Spiel-Anbindung ----------------

pub enum SizzleAction {
    Stay,
    BackToMenu,
}

pub struct Sizzle {
    game: Game,
    state: State,
    particles: Vec<Particle>,
    shake: Shake,
    shake_off: Vec2,
    new_best: bool,
    won: bool,
    initials_active: bool,
    initials: Initials,
    acc: f32,
}

impl Sizzle {
    pub fn new(best: u32) -> Self {
        Sizzle {
            game: Game::new(best),
            state: State::Playing,
            particles: vec![],
            shake: Shake::idle(),
            shake_off: vec2(0.0, 0.0),
            new_best: false,
            won: false,
            initials_active: false,
            initials: Initials::new(),
            acc: 0.0,
        }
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
    ) -> SizzleAction {
        // ESC: erstes Mal pausieren, zweites Mal (oder im Game Over) beenden
        if is_key_pressed(KeyCode::Escape) {
            if self.state == State::Playing && !self.game.paused {
                self.game.paused = true;
                sounds.play(&sounds.pause);
            } else {
                return SizzleAction::BackToMenu;
            }
        }

        // Zeichen-Queue wird von macroquad NICHT pro Frame geleert — solange
        // das Initials-Widget nicht aktiv ist, wegwerfen. Beim Spiel tippt man
        // WASD; die Zeichen würden sich sonst ansammeln und das Widget fluten.
        if !self.initials_active {
            discard_chars();
        }

        match self.state {
            State::Playing => {
                if is_key_pressed(KeyCode::P) {
                    self.game.paused = !self.game.paused;
                    sounds.play(&sounds.pause);
                }
                // Leertaste setzt fort (nur wenn pausiert)
                let mut resumed = false;
                if is_key_pressed(KeyCode::Space) && self.game.paused {
                    self.game.paused = false;
                    resumed = true;
                    sounds.play(&sounds.pause);
                }
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                    self.game.turn(Dir::Up);
                }
                if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                    self.game.turn(Dir::Down);
                }
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) {
                    self.game.turn(Dir::Left);
                }
                if is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) {
                    self.game.turn(Dir::Right);
                }

                if !self.game.paused && !resumed {
                    // Combo-Uhr zählt nur bei laufendem Spiel herunter (nicht pausiert).
                    self.game.combo.update(dt);
                    self.acc += dt;
                    while self.acc >= self.game.tick_duration() {
                        match self.game.tick() {
                            TickEvent::Ate(c) => {
                                sounds.play(&sounds.eat);
                                self.shake = Shake::new(0.08, 2.0);
                                burst(&mut self.particles, rng, cell_center(c), &EAT_COLORS, 16, 160.0, 0.5);
                            }
                            TickEvent::Died => {
                                sounds.play(&sounds.die);
                                self.shake = Shake::new(0.5, 8.0);
                                burst(&mut self.particles, rng, cell_center(self.game.snake[0]), &DEATH_COLORS, 26, 220.0, 0.7);
                                self.end_run();
                                self.state = State::GameOver;
                            }
                            TickEvent::Won => {
                                sounds.play(&sounds.start);
                                self.shake = Shake::new(0.5, 8.0);
                                burst(&mut self.particles, rng, cell_center(self.game.food), &EAT_COLORS, 26, 220.0, 0.7);
                                self.won = true;
                                self.end_run();
                                self.state = State::GameOver;
                            }
                            TickEvent::Nothing => {}
                        }
                        self.acc -= self.game.tick_duration();
                    }
                    // Highscore sofort persistent speichern, sobald ein Rekord fällt
                    scores.submit("sizzle", self.game.best);
                }
            }
            State::GameOver => {
                if self.initials_active {
                    // Solange Initials eingegeben werden, sind die Neustart-
                    // Tasten blockiert (Enter bestätigt jetzt).
                    if self.initials.update(sounds) {
                        scores.set_initials("sizzle", &self.initials.text());
                        self.initials_active = false;
                    }
                } else if is_key_pressed(KeyCode::R)
                    || is_key_pressed(KeyCode::Space)
                    || is_key_pressed(KeyCode::Enter)
                {
                    let best = self.game.best;
                    self.game = Game::new(best);
                    self.state = State::Playing;
                    self.particles.clear();
                    self.new_best = false;
                    self.won = false;
                    self.initials_active = false;
                    self.acc = 0.0;
                    sounds.play(&sounds.start);
                }
            }
        }

        update_particles(&mut self.particles, dt);
        self.shake_off = self.shake.offset(dt, rng);
        SizzleAction::Stay
    }

    /// Run beenden (Tod oder Sieg): Rekord prüfen und bei echtem Rekord
    /// die Initials-Eingabe aktivieren.
    fn end_run(&mut self) {
        self.new_best = self.game.score > self.game.run_start_best && self.game.score > 0;
        // Echter Rekord → Initials-Eingabe aktivieren (Arcade-Style)
        self.initials_active = self.new_best;
        if self.new_best {
            self.initials = Initials::new();
        }
    }

    pub fn draw(&self, t: f32, sounds: &Sounds) {
        self.draw_hud();
        self.draw_board(t);

        match self.state {
            State::Playing if self.game.paused => self.draw_pause(t),
            State::GameOver => self.draw_game_over(t),
            _ => {}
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
        draw_text(format!("{:06}", self.game.score), 14.0, 52.0, 26.0, WHITE);

        let best = format!("{:06}", self.game.best);
        let bw = measure_text(&best, None, 26, 1.0).width;
        let lw = measure_text("HI-SCORE", None, 13, 1.0).width;
        draw_text("HI-SCORE", WINDOW_W - 14.0 - lw, 22.0, 13.0, DIM_TEXT);
        draw_text(&best, WINDOW_W - 14.0 - bw, 52.0, 26.0, GOLD);

        // Combo-Anzeige unter dem SCORE-Wert
        draw_combo_hud(&self.game.combo);
    }

    fn draw_board(&self, t: f32) {
        let (ox, oy) = (self.shake_off.x, self.shake_off.y);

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

        // Futter (pulsierend, mit Glow)
        let pulse = 1.0 + 0.15 * (t * 5.0).sin();
        let r = CELL * 0.30 * pulse;
        let fc = cell_center(self.game.food);
        draw_circle(
            fc.x + ox,
            fc.y + oy,
            r + 5.0,
            Color::new(FOOD_COLOR.r, FOOD_COLOR.g, FOOD_COLOR.b, 0.18),
        );
        draw_circle(fc.x + ox, fc.y + oy, r, FOOD_COLOR);
        draw_rectangle(
            fc.x + ox - r * 0.4,
            fc.y + oy - r * 0.6,
            3.0,
            3.0,
            Color::new(1.0, 0.85, 0.85, 0.9),
        );

        // Schlange: Glow + Kern, Farbverlauf Kopf -> Schwanz, Flicker bei Game Over
        let flicker = self.game.dead && ((t * 14.0) as i32) % 2 == 0;
        let head_color = if flicker { WHITE } else { SNAKE_HEAD };
        let tail_color = if flicker { FOOD_COLOR } else { SNAKE_TAIL };
        let n = self.game.snake.len();
        for (i, seg) in self.game.snake.iter().enumerate() {
            let tr = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.0 };
            let color = lerp_color(head_color, tail_color, tr);
            let px = ox + seg.x as f32 * CELL;
            let py = HUD_H + oy + seg.y as f32 * CELL;
            draw_rectangle(px, py, CELL, CELL, Color::new(color.r, color.g, color.b, 0.20));
            draw_rectangle(px + 2.5, py + 2.5, CELL - 5.0, CELL - 5.0, color);
        }

        // Augen auf dem Kopf (nur lebend)
        if !self.game.dead {
            let head = self.game.snake[0];
            let f = self.game.dir.step();
            let side = vec2(-f.y as f32, f.x as f32);
            let c = cell_center(head);
            let eye = Color::new(0.03, 0.05, 0.08, 1.0);
            for s in [-1.0f32, 1.0] {
                let p = c
                    + vec2(f.x as f32 * 6.0 + side.x * s * 5.0, f.y as f32 * 6.0 + side.y * s * 5.0);
                draw_rectangle(p.x + ox - 2.5, p.y + oy - 2.5, 5.0, 5.0, eye);
            }
        }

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

        let title = if self.won { "YOU WIN!" } else { "GAME OVER" };
        let shadow = if self.won {
            Color::new(0.10, 0.45, 0.20, 1.0)
        } else {
            Color::new(0.60, 0.10, 0.15, 1.0)
        };
        let size = 44.0;
        let tw = measure_text(title, None, size as u16, 1.0).width;
        let x = (WINDOW_W - tw) / 2.0;
        let y = HUD_H + 250.0;
        draw_text(title, x + 3.0, y + 3.0, size, shadow);
        draw_text(title, x, y, size, WHITE);

        centered_text(&format!("SCORE {:06}", self.game.score), WINDOW_W, HUD_H + 300.0, 20.0, WHITE);
        centered_text(&format!("HI-SCORE {:06}", self.game.best), WINDOW_W, HUD_H + 330.0, 20.0, GOLD);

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