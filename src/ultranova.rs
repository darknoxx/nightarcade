//! ULTRA-NOVA — Top-Down Shoot-Em-Up, drittes Spiel der NightArcade.
//!
//! Twin-Stick-Steuerung: WASD/Pfeile bewegen das Schiff (8-Wege), die Maus
//! ist das Zielretikel — es feuert automatisch auf den Cursor. Leertaste
//! auslösen einen Dash-Speed-Burst (kurze Unverwundbarkeit). Der Systemzeiger
//! wird ans Fenster gefesselt (Cursor-Grab) und ausgeblendet; ein eigenes
//! Fadenkreuz zeigt die Zielposition. Gegner (Jäger + schnellere Darter)
//! spawnen an den Rändern und jagen dich in immer dichter werdenden Wellen.
//! Besiegte Gegner lassen gelegentlich Power-Up-Drops fallen: Rapid Fire,
//! Spread Shot, Piercing Shots, Schild, Extra-Leben, Zeitlupe und eine
//! Orbit-Drohne.

use crate::audio::Sounds;
use crate::combo::{draw_combo_hud, Combo};
use crate::initials::{discard_chars, Initials};
// Explizit, nicht nur per Glob: macroquad exportiert gleichnamige Farben
// (MAGENTA mit anderen Werten) — der explizite Import hat Vorrang.
use crate::retro::{GOLD, MAGENTA};
use crate::retro::*;
use crate::scores::Scores;
use macroquad::prelude::*;

const ARENA_TOP: f32 = HUD_H;
const ARENA_H: f32 = WINDOW_H - HUD_H; // 640 — Spielfeld ist 640 x 640

const PLAYER_R: f32 = 12.0;
const PLAYER_SPEED: f32 = 260.0;
const FIRE_INTERVAL: f32 = 0.18;
const BULLET_SPEED: f32 = 500.0;
const BULLET_R: f32 = 4.0;
const BULLET_LIFE: f32 = 0.7;

const START_LIVES: u32 = 3;
const INVINCIBLE_TIME: f32 = 1.5;

// Jäger-Gegner
const CHASER_R: f32 = 12.0;
const CHASER_SPEED_BASE: f32 = 90.0;
const CHASER_SPEED_PER_WAVE: f32 = 8.0;
const CHASER_SPEED_MAX: f32 = 180.0;
const CHASER_POINTS: u32 = 10;

// Darter-Gegner (schneller, ab Welle 3)
const DARTER_R: f32 = 9.0;
const DARTER_SPEED_BASE: f32 = 150.0;
const DARTER_SPEED_PER_WAVE: f32 = 10.0;
const DARTER_SPEED_MAX: f32 = 250.0;
const DARTER_POINTS: u32 = 25;
const DARTER_FROM_WAVE: u32 = 3;

// Wellen
const WAVE_BATCH_BASE: i32 = 6;
const WAVE_BATCH_PER_WAVE: i32 = 3;
const WAVE_BATCH_MAX: i32 = 40;
const SPAWN_INTERVAL: f32 = 0.45;
const WAVE_INTERMISSION: f32 = 1.6;

// Dash (Leertaste) — kurzer Speed-Burst mit Unverwundbarkeit
const DASH_SPEED: f32 = 900.0;
const DASH_TIME: f32 = 0.15;
const DASH_COOLDOWN: f32 = 1.3;

// Power-ups (Drops von besiegten Gegnern)
const RAPID_TIME: f32 = 8.0; // Feuerintervall halbiert
const SPREAD_TIME: f32 = 8.0; // 3-fach-Schrot
const SPREAD_ANGLE: f32 = 0.32; // ~18° Fächerhalbierung
const PIERCE_TIME: f32 = 6.0; // Bullets durchdringen Gegner
const SLOW_TIME: f32 = 5.0; // Gegner in Zeitlupe
const DRONE_TIME: f32 = 6.0; // Orbit-Drohne
const PICKUP_LIFE: f32 = 10.0; // Drop gleitet so lange, dann weg
const PICKUP_R: f32 = 8.0;
const SHIELD_MAX: u32 = 2; // max. Schild-Ladungen
const LIVES_MAX: u32 = 6;
const DRONE_ORBIT_R: f32 = 36.0;
const DRONE_ORBIT_SPEED: f32 = 3.0; // rad/s
const DRONE_FIRE_INTERVAL: f32 = 0.22;

// Zusätzliche Neon-Farbe für die Zeitlupe-Powerup
const VIOLET: Color = Color::new(0.55, 0.45, 1.0, 1.0);

const CHASER_COLORS: [Color; 3] = [MAGENTA, WHITE, GOLD];
const DARTER_COLORS: [Color; 3] = [GOLD, WHITE, FOOD_COLOR];
const DEATH_COLORS: [Color; 4] = [CYAN, WHITE, MAGENTA, NEON_DIM];
const MUZZLE_COLORS: [Color; 2] = [CYAN, WHITE];
const DASH_COLORS: [Color; 3] = [CYAN, WHITE, NEON];

#[derive(Clone, Copy, PartialEq)]
enum State {
    Playing,
    GameOver,
}

#[derive(PartialEq, Clone, Copy)]
pub enum UltraNovaAction {
    Stay,
    BackToMenu,
}

struct Bullet {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    dead: bool,
    pierce: bool, // Piercing-Shot: Bullet verschwindet nicht beim Treffer
}

/// Power-Up-Art eines Drops
#[derive(Clone, Copy, PartialEq)]
enum PowerKind {
    Rapid,  // Feuerintervall halbiert
    Spread, // 3-fach-Schrot
    Pierce, // Bullets durchdringen Gegner
    Shield, // fängt einen Treffer (max. 2 Ladungen)
    Life,   // Extra-Leben
    Slow,   // Gegner in Zeitlupe
    Drone,  // Orbit-Drohne schießt automatisch mit
}

impl PowerKind {
    fn color(self) -> Color {
        match self {
            PowerKind::Rapid => CYAN,
            PowerKind::Spread => GOLD,
            PowerKind::Pierce => WHITE,
            PowerKind::Shield => MAGENTA,
            PowerKind::Life => NEON,
            PowerKind::Slow => VIOLET,
            PowerKind::Drone => FOOD_COLOR,
        }
    }

    /// Buchstabe in der Mitte des Diamant-Drops (R=rapid, W=wide/spread,
    /// P=pierce, S=schild, +=extra-leben, T=zeitlupe, D=drohne).
    fn letter(self) -> &'static str {
        match self {
            PowerKind::Rapid => "R",
            PowerKind::Spread => "W",
            PowerKind::Pierce => "P",
            PowerKind::Shield => "S",
            PowerKind::Life => "+",
            PowerKind::Slow => "T",
            PowerKind::Drone => "D",
        }
    }
}

struct Pickup {
    pos: Vec2,
    vel: Vec2,
    kind: PowerKind,
    life: f32,
    dead: bool,
}

struct Enemy {
    pos: Vec2,
    speed: f32,
    r: f32,
    points: u32,
    color: Color,
    darter: bool,
    dead: bool,
}

pub struct UltraNova {
    player_pos: Vec2,
    facing: Vec2,
    prev_mouse: Vec2,
    aim: Vec2,
    dash_timer: f32,
    dash_cooldown: f32,
    dash_dir: Vec2,
    fire_timer: f32,
    invincible: f32,
    bullets: Vec<Bullet>,
    enemies: Vec<Enemy>,
    pickups: Vec<Pickup>,
    rapid_timer: f32,
    spread_timer: f32,
    pierce_timer: f32,
    slow_timer: f32,
    drone_timer: f32,
    drone_angle: f32,
    drone_fire: f32,
    shield: u32,
    explode_sfx_timer: f32,
    score: u32,
    best: u32,
    run_start_best: u32,
    lives: u32,
    wave: u32,
    to_spawn: i32,
    spawn_timer: f32,
    between: f32,
    wave_flash: f32,
    new_best: bool,
    initials_active: bool,
    initials: Initials,
    paused: bool,
    state: State,
    particles: Vec<Particle>,
    shake: Shake,
    shake_off: Vec2,
    rng: Rng,
    combo: Combo,
}

fn wave_batch(w: u32) -> i32 {
    (WAVE_BATCH_BASE + WAVE_BATCH_PER_WAVE * (w - 1) as i32).min(WAVE_BATCH_MAX)
}

/// Dreht einen Vektor um `angle` Radiant (für Spread-Shot).
fn rotate_vec(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

impl UltraNova {
    pub fn new(best: u32) -> Self {
        let (mx, my) = mouse_position();
        let start = vec2(mx, my);
        set_cursor_grab(true); // Zeiger ans Fenster fesseln
        show_mouse(false);     // Systemzeiger aus — wir zeichnen ein Retikel
        let mut u = UltraNova {
            player_pos: vec2(WINDOW_W / 2.0, ARENA_TOP + ARENA_H / 2.0),
            facing: vec2(0.0, -1.0),
            prev_mouse: start,
            aim: vec2(mx.clamp(0.0, WINDOW_W), my.clamp(ARENA_TOP, WINDOW_H)),
            dash_timer: 0.0,
            dash_cooldown: 0.0,
            dash_dir: vec2(0.0, -1.0),
            fire_timer: 0.0,
            invincible: 1.0,
            bullets: vec![],
            enemies: vec![],
            pickups: vec![],
            rapid_timer: 0.0,
            spread_timer: 0.0,
            pierce_timer: 0.0,
            slow_timer: 0.0,
            drone_timer: 0.0,
            drone_angle: 0.0,
            drone_fire: 0.0,
            shield: 0,
            explode_sfx_timer: 0.0,
            score: 0,
            best,
            run_start_best: best,
            lives: START_LIVES,
            wave: 1,
            to_spawn: 0,
            spawn_timer: 0.0,
            between: WAVE_INTERMISSION,
            wave_flash: WAVE_INTERMISSION,
            new_best: false,
            initials_active: false,
            initials: Initials::new(),
            paused: false,
            state: State::Playing,
            particles: vec![],
            shake: Shake::idle(),
            shake_off: vec2(0.0, 0.0),
            rng: Rng::new(),
            // Kontinuierliches Feuer — mittleres Combo-Fenster.
            combo: Combo::new(2.5),
        };
        u.begin_wave(1);
        u
    }

    /// True, solange Initials eingegeben werden — main.rs sperrt dann den
    /// globalen M-Ton-Schalter, damit ein getipptes "M" nicht stummt.
    pub fn initials_typing(&self) -> bool {
        self.initials_active
    }

    fn begin_wave(&mut self, w: u32) {
        self.wave = w;
        self.to_spawn = wave_batch(w);
        self.spawn_timer = 0.6;
    }

    pub fn update(
        &mut self,
        dt: f32,
        rng: &mut Rng,
        sounds: &mut Sounds,
        scores: &mut Scores,
    ) -> UltraNovaAction {
        // ESC: erstes Mal pausieren, zweites Mal (oder im Game Over) beenden
        if is_key_pressed(KeyCode::Escape) {
            if self.state == State::Playing && !self.paused {
                self.paused = true;
                sounds.play(&sounds.pause);
            } else {
                set_cursor_grab(false);
                show_mouse(true);
                return UltraNovaAction::BackToMenu;
            }
        }

        // Zeichen-Queue wird von macroquad NICHT pro Frame geleert — solange
        // das Initials-Widget nicht aktiv ist, wegwerfen. Sonst sammelten
        // sich beim Spiel getippte Zeichen (WASD!) an und fluteten das
        // Widget, sobald es bei einem neuen Rekord aktiv wird.
        if !self.initials_active {
            discard_chars();
        }

        // Maus-Delta-Tracking: mit Cursor-Grab bleibt die Aim auch aktuell,
        // wenn der Zeiger vom Fenster driftet. Eigene, ans Spielfeld geklemmte
        // Zielposition führen (kein Dead-Zone beim Zurückdrehen).
        let (mx, my) = mouse_position();
        let cur = vec2(mx, my);
        let delta = cur - self.prev_mouse;
        self.prev_mouse = cur;
        self.aim += delta;
        self.aim.x = self.aim.x.clamp(0.0, WINDOW_W);
        self.aim.y = self.aim.y.clamp(ARENA_TOP, WINDOW_H);

        match self.state {
            State::Playing => {
                if is_key_pressed(KeyCode::P) {
                    self.paused = !self.paused;
                    sounds.play(&sounds.pause);
                }
                // Leertaste setzt fort (nur wenn pausiert). Das Flag verhindert,
                // dass derselbe Druck im Folge-Frame noch als Dash/Ball-start
                // durchgeht.
                let mut resumed = false;
                if is_key_pressed(KeyCode::Space) && self.paused {
                    self.paused = false;
                    resumed = true;
                    sounds.play(&sounds.pause);
                }
                if !self.paused && !resumed {
                    // Combo-Uhr zählt nur bei laufendem Spiel herunter.
                    self.combo.update(dt);
                    self.step(dt, sounds);
                    // Highscore sofort persistent speichern
                    scores.submit("ultranova", self.best);
                }
            }
            State::GameOver => {
                if self.initials_active {
                    // Solange Initials eingegeben werden, sind die
                    // Neustart-Tasten blockiert (Enter bestätigt jetzt).
                    if self.initials.update(sounds) {
                        scores.set_initials("ultranova", &self.initials.text());
                        self.initials_active = false;
                    }
                } else if is_key_pressed(KeyCode::R)
                    || is_key_pressed(KeyCode::Space)
                    || is_key_pressed(KeyCode::Enter)
                {
                    let best = self.best;
                    *self = UltraNova::new(best);
                    sounds.play(&sounds.start);
                }
            }
        }

        if self.wave_flash > 0.0 {
            self.wave_flash -= dt;
        }
        update_particles(&mut self.particles, dt);
        self.shake_off = self.shake.offset(dt, rng);
        UltraNovaAction::Stay
    }

    fn step(&mut self, dt: f32, sounds: &Sounds) {
        // Bewegungsrichtung von WASD/Pfeilen (8-Wege)
        let mut dir = vec2(0.0, 0.0);
        if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) {
            dir.x -= 1.0;
        }
        if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
            dir.x += 1.0;
        }
        if is_key_down(KeyCode::Up) || is_key_down(KeyCode::W) {
            dir.y -= 1.0;
        }
        if is_key_down(KeyCode::Down) || is_key_down(KeyCode::S) {
            dir.y += 1.0;
        }

        // Dash-Cooldown ticken
        if self.dash_cooldown > 0.0 {
            self.dash_cooldown = (self.dash_cooldown - dt).max(0.0);
        }

        // Power-Up-Timer ticken
        self.rapid_timer = (self.rapid_timer - dt).max(0.0);
        self.spread_timer = (self.spread_timer - dt).max(0.0);
        self.pierce_timer = (self.pierce_timer - dt).max(0.0);
        self.slow_timer = (self.slow_timer - dt).max(0.0);
        self.drone_timer = (self.drone_timer - dt).max(0.0);
        self.explode_sfx_timer = (self.explode_sfx_timer - dt).max(0.0);

        // Dash auslösen (Leertaste) — Bewegungsrichtung, sonst Zielrichtung
        if is_key_pressed(KeyCode::Space) && self.dash_cooldown <= 0.0 && self.dash_timer <= 0.0 {
            self.dash_dir = if dir.length_squared() > 0.0 {
                dir.normalize()
            } else {
                self.facing
            };
            self.dash_timer = DASH_TIME;
            self.dash_cooldown = DASH_COOLDOWN;
            sounds.play(&sounds.dash);
        }

        // Bewegung: Dash override oder WASD
        if self.dash_timer > 0.0 {
            self.dash_timer -= dt;
            self.player_pos += self.dash_dir * DASH_SPEED * dt;
            burst(
                &mut self.particles,
                &mut self.rng,
                self.player_pos,
                &DASH_COLORS,
                2,
                50.0,
                0.18,
            );
        } else if dir.length_squared() > 0.0 {
            self.player_pos += dir.normalize() * PLAYER_SPEED * dt;
        }
        self.player_pos.x = self.player_pos.x.clamp(PLAYER_R, WINDOW_W - PLAYER_R);
        self.player_pos.y = self.player_pos.y.clamp(ARENA_TOP + PLAYER_R, WINDOW_H - PLAYER_R);

        // Zielrichtung: Auto-Feuer zielt auf die geklemmte Maus-Zielposition
        let to = self.aim - self.player_pos;
        if to.length_squared() > 0.0001 {
            self.facing = to.normalize();
        }

        if self.invincible > 0.0 {
            self.invincible -= dt;
        }

        // Auto-Feuer in Bewegungsrichtung — Rapid Fire halbiert das Intervall,
        // Spread Shot feuert drei Bullets fächersförmig
        self.fire_timer -= dt;
        if self.fire_timer <= 0.0 {
            let interval = if self.rapid_timer > 0.0 {
                FIRE_INTERVAL * 0.5
            } else {
                FIRE_INTERVAL
            };
            // Bewusst volles Intervall (KEINE Rest-Ubernahme): Nach einem
            // kurzen Frame-Hitch bliebe der Uberschuss unter null und es
            // feuerte im Frame danach NOCHMAL — zwei Schoesse fast
            // gleichzeitig, hoerbar als "Stolperer" (- - --). Das volle
            // Reset halt den Rhythmus gleichmaessig.
            self.fire_timer = interval;
            let nose = self.player_pos + self.facing * (PLAYER_R + 2.0);
            let pierce = self.pierce_timer > 0.0;
            let offsets: &[f32] = if self.spread_timer > 0.0 {
                &[-SPREAD_ANGLE, 0.0, SPREAD_ANGLE]
            } else {
                &[0.0f32]
            };
            for &off in offsets {
                let dir = rotate_vec(self.facing, off);
                self.bullets.push(Bullet {
                    pos: nose,
                    vel: dir * BULLET_SPEED,
                    life: BULLET_LIFE,
                    dead: false,
                    pierce,
                });
            }
            burst(
                &mut self.particles,
                &mut self.rng,
                nose,
                &MUZZLE_COLORS,
                3,
                60.0,
                0.12,
            );
            sounds.play(&sounds.shoot);
        }

        // Orbit-Drohne: kreist um das Schiff und feuert auf den nächsten Gegner
        if self.drone_timer > 0.0 {
            self.drone_angle += DRONE_ORBIT_SPEED * dt;
            self.drone_fire -= dt;
            if self.drone_fire <= 0.0 {
                let dpos = self.drone_pos();
                let target = self
                    .enemies
                    .iter()
                    .filter(|e| !e.dead)
                    .min_by(|a, b| {
                        let da = (a.pos - dpos).length_squared();
                        let db = (b.pos - dpos).length_squared();
                        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                    });
                match target {
                    Some(e) if (e.pos - dpos).length_squared() > 0.0001 => {
                        let dir = (e.pos - dpos).normalize();
                        self.bullets.push(Bullet {
                            pos: dpos,
                            vel: dir * BULLET_SPEED,
                            life: BULLET_LIFE,
                            dead: false,
                            pierce: self.pierce_timer > 0.0,
                        });
                        self.drone_fire = DRONE_FIRE_INTERVAL;
                    }
                    _ => self.drone_fire = 0.15,
                }
            }
        }

        // Wellen-Logik
        if self.between > 0.0 {
            self.between -= dt;
        } else {
            if self.to_spawn > 0 {
                self.spawn_timer -= dt;
                if self.spawn_timer <= 0.0 {
                    self.spawn_enemy();
                    self.to_spawn -= 1;
                    self.spawn_timer = SPAWN_INTERVAL;
                }
            } else if self.enemies.is_empty() {
                // Welle geschafft → kurze Pause → nächste Welle
                self.wave += 1;
                self.between = WAVE_INTERMISSION;
                self.wave_flash = WAVE_INTERMISSION;
                self.begin_wave(self.wave);
                sounds.play(&sounds.start);
            }
        }

        // Bullets bewegen + altern
        for b in self.bullets.iter_mut() {
            b.pos += b.vel * dt;
            b.life -= dt;
            if b.life <= 0.0
                || b.pos.x < -BULLET_R
                || b.pos.x > WINDOW_W + BULLET_R
                || b.pos.y < ARENA_TOP - BULLET_R
                || b.pos.y > WINDOW_H + BULLET_R
            {
                b.dead = true;
            }
        }

        // Gegner jagen den Spieler — Zeitlupe verlangsamt sie um 50 %
        let slow = if self.slow_timer > 0.0 { 0.5 } else { 1.0 };
        for e in self.enemies.iter_mut() {
            let to = self.player_pos - e.pos;
            let len = to.length();
            if len > 0.001 {
                e.pos += (to / len) * e.speed * slow * dt;
            }
        }

        // Bullet vs. Gegner
        for b in self.bullets.iter_mut() {
            if b.dead {
                continue;
            }
            for e in self.enemies.iter_mut() {
                if e.dead {
                    continue;
                }
                let dx = b.pos.x - e.pos.x;
                let dy = b.pos.y - e.pos.y;
                let rr = BULLET_R + e.r;
                if dx * dx + dy * dy <= rr * rr {
                    e.dead = true;
                    if !b.pierce {
                        b.dead = true;
                    }
                    // Kill gibt (Punkte + Wellen-Bonus) × Combo-Multiplikator.
                    self.combo.hit();
                    self.score += (e.points + (self.wave - 1) * 2) * self.combo.multiplier();
                    if self.score > self.best {
                        self.best = self.score;
                    }
                    let colors = if e.darter { &DARTER_COLORS } else { &CHASER_COLORS };
                    burst(
                        &mut self.particles,
                        &mut self.rng,
                        e.pos,
                        colors,
                        10,
                        140.0,
                        0.35,
                    );
                    self.shake = Shake::new(0.05, 1.8);
                    // Identische Explosionen nicht übereinanderwerfen: bei
                    // Spread/Drohne-Multi-Kills würden mehrere gleiche
                    // Square-Wellen fast phasengleich starten und sich
                    // comb-filtern — der Ton "stolpert" dann. Mindestabstand
                    // statt Überlagerung.
                    if self.explode_sfx_timer <= 0.0 {
                        sounds.play(&sounds.explode);
                        self.explode_sfx_timer = 0.08;
                    }
                    // Power-Up-Drop: Darter lassen häufiger fallen als Jäger
                    let drop_chance = if e.darter { 20 } else { 8 };
                    if self.rng.below(100) < drop_chance {
                        let kind = if self.rng.below(100) < 4 {
                            PowerKind::Life
                        } else {
                            match self.rng.below(6) {
                                0 => PowerKind::Rapid,
                                1 => PowerKind::Spread,
                                2 => PowerKind::Pierce,
                                3 => PowerKind::Shield,
                                4 => PowerKind::Slow,
                                _ => PowerKind::Drone,
                            }
                        };
                        let ang = self.rng.below(628) as f32 / 100.0;
                        self.pickups.push(Pickup {
                            pos: e.pos,
                            vel: vec2(ang.cos(), ang.sin()) * 40.0,
                            kind,
                            life: PICKUP_LIFE,
                            dead: false,
                        });
                    }
                    if !b.pierce {
                        break;
                    }
                }
            }
        }
        self.bullets.retain(|b| !b.dead);
        self.enemies.retain(|e| !e.dead);

        // Power-Up-Drops: gleiten langsam, altern und werden eingesammelt
        let mut picked: Vec<PowerKind> = vec![];
        for p in self.pickups.iter_mut() {
            p.pos += p.vel * dt;
            p.vel *= (1.0 - 0.6 * dt).max(0.0);
            p.pos.x = p.pos.x.clamp(PICKUP_R, WINDOW_W - PICKUP_R);
            p.pos.y = p.pos.y.clamp(ARENA_TOP + PICKUP_R, WINDOW_H - PICKUP_R);
            p.life -= dt;
            if p.life <= 0.0 {
                p.dead = true;
                continue;
            }
            let dx = p.pos.x - self.player_pos.x;
            let dy = p.pos.y - self.player_pos.y;
            let rr = PICKUP_R + PLAYER_R;
            if dx * dx + dy * dy <= rr * rr {
                p.dead = true;
                picked.push(p.kind);
            }
        }
        self.pickups.retain(|p| !p.dead);
        for kind in picked {
            self.apply_power(kind, sounds);
        }

        // Gegner vs. Spieler (während Invincible oder Dash unverwundbar)
        if self.invincible <= 0.0 && self.dash_timer <= 0.0 {
            let hit = self.enemies.iter().any(|e| {
                let dx = e.pos.x - self.player_pos.x;
                let dy = e.pos.y - self.player_pos.y;
                let rr = e.r + PLAYER_R;
                dx * dx + dy * dy <= rr * rr
            });
            if hit {
                if self.shield > 0 {
                    // Schild fängt den Treffer statt eines Lebens
                    self.shield -= 1;
                    self.invincible = 0.8;
                    self.shake = Shake::new(0.15, 3.0);
                    burst(
                        &mut self.particles,
                        &mut self.rng,
                        self.player_pos,
                        &[MAGENTA, WHITE],
                        14,
                        150.0,
                        0.4,
                    );
                    sounds.play(&sounds.shield);
                } else {
                    self.hit_player(sounds);
                }
            }
        }
    }

    fn spawn_enemy(&mut self) {
        let darter = self.wave >= DARTER_FROM_WAVE && self.rng.below(100) < 30;
        let m = 15.0; // Spawn knapp außerhalb der Arena
        let edge = self.rng.below(4);
        let pos = match edge {
            0 => vec2(self.rng.below(WINDOW_W as i32) as f32, ARENA_TOP - m),
            1 => vec2(
                WINDOW_W + m,
                ARENA_TOP + self.rng.below(ARENA_H as i32) as f32,
            ),
            2 => vec2(self.rng.below(WINDOW_W as i32) as f32, WINDOW_H + m),
            _ => vec2(
                -m,
                ARENA_TOP + self.rng.below(ARENA_H as i32) as f32,
            ),
        };
        let wf = (self.wave - 1) as f32;
        let (r, speed, points, color) = if darter {
            (
                DARTER_R,
                (DARTER_SPEED_BASE + DARTER_SPEED_PER_WAVE * wf).min(DARTER_SPEED_MAX),
                DARTER_POINTS,
                GOLD,
            )
        } else {
            (
                CHASER_R,
                (CHASER_SPEED_BASE + CHASER_SPEED_PER_WAVE * wf).min(CHASER_SPEED_MAX),
                CHASER_POINTS,
                MAGENTA,
            )
        };
        self.enemies.push(Enemy {
            pos,
            speed,
            r,
            points,
            color,
            darter,
            dead: false,
        });
    }

    fn drone_pos(&self) -> Vec2 {
        self.player_pos + vec2(self.drone_angle.cos(), self.drone_angle.sin()) * DRONE_ORBIT_R
    }

    fn apply_power(&mut self, kind: PowerKind, sounds: &Sounds) {
        match kind {
            PowerKind::Rapid => self.rapid_timer = RAPID_TIME,
            PowerKind::Spread => self.spread_timer = SPREAD_TIME,
            PowerKind::Pierce => self.pierce_timer = PIERCE_TIME,
            PowerKind::Slow => self.slow_timer = SLOW_TIME,
            PowerKind::Drone => {
                self.drone_timer = DRONE_TIME;
                self.drone_fire = 0.0;
            }
            PowerKind::Shield => self.shield = (self.shield + 1).min(SHIELD_MAX),
            PowerKind::Life => self.lives = (self.lives + 1).min(LIVES_MAX),
        }
        burst(
            &mut self.particles,
            &mut self.rng,
            self.player_pos,
            &[kind.color()],
            12,
            130.0,
            0.4,
        );
        sounds.play(&sounds.pickup);
    }

    fn hit_player(&mut self, sounds: &Sounds) {
        // Treffer erlitten -> Combo-Kette verfällt (Failure-Reset).
        self.combo.reset();
        self.lives -= 1;
        self.invincible = INVINCIBLE_TIME;
        self.shake = Shake::new(0.3, 6.0);
        burst(
            &mut self.particles,
            &mut self.rng,
            self.player_pos,
            &DEATH_COLORS,
            18,
            180.0,
            0.5,
        );
        if self.lives == 0 {
            self.new_best = self.score > self.run_start_best && self.score > 0;
            // Echter Rekord → Initials-Eingabe aktivieren (Arcade-Style)
            self.initials_active = self.new_best;
            if self.new_best {
                self.initials = Initials::new();
            }
            sounds.play(&sounds.die);
            self.shake = Shake::new(0.5, 8.0);
            self.state = State::GameOver;
        } else {
            sounds.play(&sounds.hit);
        }
    }

    // ---------------- Zeichnen ----------------

    pub fn draw(&self, t: f32, sounds: &Sounds) {
        self.draw_hud(t);
        self.draw_arena(t);

        match self.state {
            State::Playing if self.paused => self.draw_pause(t),
            State::GameOver => self.draw_game_over(t),
            _ => {}
        }

        if self.wave_flash > 0.0 && self.state == State::Playing {
            centered_text(
                &format!("WAVE {:02}", self.wave),
                WINDOW_W,
                ARENA_TOP + 280.0,
                30.0,
                CYAN,
            );
        }

        if self.between > 0.0 && self.wave == 1 && self.state == State::Playing {
            centered_text(
                "WASD MOVE - MOUSE AIM - SPACE DASH",
                WINDOW_W,
                ARENA_TOP + 330.0,
                14.0,
                LIGHTGRAY,
            );
        }

        if sounds.muted {
            let s = "SOUND OFF";
            let w = measure_text(s, None, 14, 1.0).width;
            draw_text(s, WINDOW_W - 12.0 - w, WINDOW_H - 16.0, 14.0, FOOD_COLOR);
        }
    }

    fn draw_hud(&self, t: f32) {
        draw_rectangle(0.0, 0.0, WINDOW_W, HUD_H, HUD_BG);
        draw_rectangle(0.0, HUD_H - 3.0, WINDOW_W, 3.0, NEON_DIM);

        draw_text("SCORE", 14.0, 22.0, 13.0, DIM_TEXT);
        draw_text(format!("{:06}", self.score), 14.0, 52.0, 26.0, WHITE);

        let best = format!("{:06}", self.best);
        let bw = measure_text(&best, None, 26, 1.0).width;
        let lw = measure_text("HI-SCORE", None, 13, 1.0).width;
        draw_text("HI-SCORE", WINDOW_W - 14.0 - lw, 22.0, 13.0, DIM_TEXT);
        draw_text(&best, WINDOW_W - 14.0 - bw, 52.0, 26.0, GOLD);

        centered_text(&format!("WAVE {:02}", self.wave), WINDOW_W, 22.0, 13.0, DIM_TEXT);

        // Leben als Mini-Schiffe
        let n = self.lives as usize;
        if n > 0 {
            let gap = 20.0;
            let total_w = (n as f32 - 1.0) * gap;
            let start_x = (WINDOW_W - total_w) / 2.0;
            for i in 0..n {
                let cx = start_x + i as f32 * gap;
                let cy = 46.0;
                draw_triangle(
                    vec2(cx, cy - 6.0),
                    vec2(cx - 5.0, cy + 5.0),
                    vec2(cx + 5.0, cy + 5.0),
                    CYAN,
                );
            }
        }

        // Dash-Cooldown-Anzeige (Balken füllt sich wieder)
        let readiness = (1.0 - self.dash_cooldown / DASH_COOLDOWN).clamp(0.0, 1.0);
        let bar_w = 60.0;
        let bar_x = (WINDOW_W - bar_w) / 2.0;
        draw_rectangle(bar_x, 57.0, bar_w, 3.0, NEON_DIM);
        draw_rectangle(bar_x, 57.0, bar_w * readiness, 3.0, CYAN);

        // Aktive Power-ups: rotierendes Diamant-Symbol + Kurzname +
        // Restdauer-Balken (zwei Reihen links, Reserve rechts)
        let mut chips: Vec<(Color, &'static str, f32)> = vec![];
        if self.shield > 0 {
            chips.push((MAGENTA, "SHIELD", 1.0));
        }
        if self.rapid_timer > 0.0 {
            chips.push((CYAN, "RAPID", self.rapid_timer / RAPID_TIME));
        }
        if self.spread_timer > 0.0 {
            chips.push((GOLD, "SPREAD", self.spread_timer / SPREAD_TIME));
        }
        if self.pierce_timer > 0.0 {
            chips.push((WHITE, "PIERCE", self.pierce_timer / PIERCE_TIME));
        }
        if self.slow_timer > 0.0 {
            chips.push((VIOLET, "SLOW", self.slow_timer / SLOW_TIME));
        }
        if self.drone_timer > 0.0 {
            chips.push((FOOD_COLOR, "DRONE", self.drone_timer / DRONE_TIME));
        }
        let slots: [(f32, f32); 6] = [
            (100.0, 12.0),
            (162.0, 12.0),
            (224.0, 12.0),
            (100.0, 38.0),
            (162.0, 38.0),
            (224.0, 38.0),
        ];
        let reserve: [(f32, f32); 3] = [(364.0, 12.0), (426.0, 12.0), (488.0, 12.0)];
        for (i, (color, name, fill)) in chips.iter().enumerate() {
            let (x, y) = if i < slots.len() {
                slots[i]
            } else {
                reserve[i - slots.len()]
            };
            draw_poly(x + 7.0, y, 4, 7.0, t * 1.8, *color);
            draw_text(name, x + 17.0, y + 4.0, 10.0, *color);
            let tw = measure_text(name, None, 10, 1.0).width;
            draw_rectangle(x + 17.0, y + 7.0, tw, 2.0, NEON_DIM);
            draw_rectangle(x + 17.0, y + 7.0, tw * fill.clamp(0.0, 1.0), 2.0, *color);
            if *name == "SHIELD" && self.shield > 1 {
                draw_text("x2", x + 17.0 + tw + 3.0, y + 4.0, 10.0, *color);
            }
        }
        draw_combo_hud(&self.combo);
    }

    fn draw_arena(&self, t: f32) {
        let (ox, oy) = (self.shake_off.x, self.shake_off.y);

        draw_rectangle(ox, ARENA_TOP + oy, WINDOW_W, ARENA_H, FIELD_BG);

        // Neon-Rahmen
        draw_rectangle(ox, ARENA_TOP + oy, WINDOW_W, 3.0, NEON);
        draw_rectangle(ox, WINDOW_H + oy - 3.0, WINDOW_W, 3.0, NEON);
        draw_rectangle(ox, ARENA_TOP + oy, 3.0, ARENA_H, NEON);
        draw_rectangle(WINDOW_W + ox - 3.0, ARENA_TOP + oy, 3.0, ARENA_H, NEON);

        // Bullets (Glow + Kern)
        for b in &self.bullets {
            draw_circle(
                b.pos.x + ox,
                b.pos.y + oy,
                BULLET_R + 3.0,
                Color::new(WHITE.r, WHITE.g, WHITE.b, 0.18),
            );
            draw_circle(b.pos.x + ox, b.pos.y + oy, BULLET_R, WHITE);
        }

        // Gegner (Glow + Kern + Innenpunkt)
        for e in &self.enemies {
            draw_circle(
                e.pos.x + ox,
                e.pos.y + oy,
                e.r + 4.0,
                Color::new(e.color.r, e.color.g, e.color.b, 0.18),
            );
            draw_circle(e.pos.x + ox, e.pos.y + oy, e.r, e.color);
            draw_circle(
                e.pos.x + ox,
                e.pos.y + oy,
                e.r * 0.4,
                Color::new(1.0, 1.0, 1.0, 0.5),
            );
        }

        // Power-Up-Drops: rotierender Diamant mit Buchstabe + pulsierender
        // Ring — bewusst anders als die runden Gegner
        for p in &self.pickups {
            if p.life < 2.0 && !blink(t) {
                continue;
            }
            let c = p.kind.color();
            draw_circle(
                p.pos.x + ox,
                p.pos.y + oy,
                PICKUP_R + 5.0,
                Color::new(c.r, c.g, c.b, 0.12),
            );
            let pr = PICKUP_R + 3.0 + 2.0 * (t * 3.0).sin();
            draw_circle_lines(
                p.pos.x + ox,
                p.pos.y + oy,
                pr,
                1.5,
                Color::new(c.r, c.g, c.b, 0.5),
            );
            draw_poly(p.pos.x + ox, p.pos.y + oy, 4, PICKUP_R, t * 1.8, c);
            let l = p.kind.letter();
            let lw = measure_text(l, None, 11, 1.0).width;
            draw_text(l, p.pos.x + ox - lw / 2.0, p.pos.y + oy + 4.0, 11.0, WHITE);
        }

        // Spieler-Schiff (Dreieck in Bewegungsrichtung); blinkt bei Unverwundbarkeit
        let visible = self.invincible <= 0.0 || blink(t);
        if visible {
            let f = self.facing;
            let r = vec2(-f.y, f.x);
            let nose = self.player_pos + f * 16.0;
            let tail_l = self.player_pos - f * 10.0 + r * 10.0;
            let tail_r = self.player_pos - f * 10.0 - r * 10.0;
            draw_circle(
                self.player_pos.x + ox,
                self.player_pos.y + oy,
                PLAYER_R + 5.0,
                Color::new(CYAN.r, CYAN.g, CYAN.b, 0.18),
            );
            draw_triangle(
                nose + vec2(ox, oy),
                tail_l + vec2(ox, oy),
                tail_r + vec2(ox, oy),
                CYAN,
            );
            // Triebwerk-Glühen
            draw_circle(
                self.player_pos.x + ox - f.x * 6.0,
                self.player_pos.y + oy - f.y * 6.0,
                3.0,
                GOLD,
            );
            // Schild-Ring (pulsert; zweite Ladung = zweiter Ring)
            if self.shield > 0 {
                let sr = PLAYER_R + 7.0 + 1.5 * (t * 5.0).sin();
                draw_circle_lines(
                    self.player_pos.x + ox,
                    self.player_pos.y + oy,
                    sr,
                    2.0,
                    MAGENTA,
                );
                if self.shield > 1 {
                    draw_circle_lines(
                        self.player_pos.x + ox,
                        self.player_pos.y + oy,
                        sr + 4.0,
                        1.5,
                        MAGENTA,
                    );
                }
            }
        }

        // Orbit-Drohne
        if self.drone_timer > 0.0 {
            let d = self.drone_pos();
            draw_circle(
                d.x + ox,
                d.y + oy,
                8.0,
                Color::new(FOOD_COLOR.r, FOOD_COLOR.g, FOOD_COLOR.b, 0.18),
            );
            draw_circle(d.x + ox, d.y + oy, 4.0, FOOD_COLOR);
            draw_circle(d.x + ox, d.y + oy, 1.5, WHITE);
        }

        // Fadenkreuz-Retikel (Systemzeiger ist ausgeblendet)
        let rc = CYAN;
        draw_circle(self.aim.x + ox, self.aim.y + oy, 13.0, Color::new(rc.r, rc.g, rc.b, 0.10));
        draw_circle_lines(self.aim.x + ox, self.aim.y + oy, 9.0, 1.5, rc);
        draw_line(
            self.aim.x - 13.0 + ox,
            self.aim.y + oy,
            self.aim.x + 13.0 + ox,
            self.aim.y + oy,
            2.0,
            rc,
        );
        draw_line(
            self.aim.x + ox,
            self.aim.y - 13.0 + oy,
            self.aim.x + ox,
            self.aim.y + 13.0 + oy,
            2.0,
            rc,
        );
        draw_circle(self.aim.x + ox, self.aim.y + oy, 2.5, rc);

        draw_particles(&self.particles, ox, oy);
    }

    fn draw_pause(&self, t: f32) {
        draw_rectangle(0.0, 0.0, WINDOW_W, WINDOW_H, Color::new(0.0, 0.0, 0.0, 0.45));
        let size = 40.0;
        let tw = measure_text("PAUSED", None, size as u16, 1.0).width;
        let x = (WINDOW_W - tw) / 2.0;
        let y = ARENA_TOP + 260.0;
        draw_text("PAUSED", x + 3.0, y + 3.0, size, Color::new(0.05, 0.40, 0.15, 1.0));
        draw_text("PAUSED", x, y, size, WHITE);
        if blink(t) {
            centered_text("PRESS SPACE TO CONTINUE", WINDOW_W, ARENA_TOP + 320.0, 18.0, LIGHTGRAY);
        }
        centered_text("ESC: BACK TO MENU", WINDOW_W, ARENA_TOP + 360.0, 14.0, DIM_TEXT);
    }

    fn draw_game_over(&self, t: f32) {
        draw_rectangle(0.0, 0.0, WINDOW_W, WINDOW_H, Color::new(0.0, 0.0, 0.0, 0.55));

        let size = 44.0;
        let tw = measure_text("GAME OVER", None, size as u16, 1.0).width;
        let x = (WINDOW_W - tw) / 2.0;
        let y = ARENA_TOP + 250.0;
        draw_text("GAME OVER", x + 3.0, y + 3.0, size, Color::new(0.60, 0.10, 0.15, 1.0));
        draw_text("GAME OVER", x, y, size, WHITE);

        centered_text(&format!("SCORE {:06}", self.score), WINDOW_W, ARENA_TOP + 300.0, 20.0, WHITE);
        centered_text(&format!("HI-SCORE {:06}", self.best), WINDOW_W, ARENA_TOP + 330.0, 20.0, GOLD);
        centered_text(&format!("WAVE {:02}", self.wave), WINDOW_W, ARENA_TOP + 360.0, 16.0, DIM_TEXT);

        if self.initials_active {
            // Initials-Eingabe übernimmt den unteren Bereich
            self.initials.draw(t, WINDOW_W, ARENA_TOP + 388.0);
            centered_text("ESC: BACK TO MENU", WINDOW_W, ARENA_TOP + 520.0, 14.0, DIM_TEXT);
            return;
        }

        if self.new_best {
            if self.initials.is_done() {
                centered_text(
                    &format!("NEW HI-SCORE! {}", self.initials.text()),
                    WINDOW_W,
                    ARENA_TOP + 396.0,
                    18.0,
                    CYAN,
                );
            } else if blink(t) {
                centered_text("NEW HI-SCORE!", WINDOW_W, ARENA_TOP + 396.0, 18.0, CYAN);
            }
        }
        if blink(t) {
            centered_text("PRESS R OR ENTER TO RESTART", WINDOW_W, ARENA_TOP + 440.0, 18.0, LIGHTGRAY);
        }
        centered_text("ESC: BACK TO MENU", WINDOW_W, ARENA_TOP + 480.0, 14.0, DIM_TEXT);
    }
}