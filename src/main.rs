//! NightArcade — Arcade-Menü und Spiel-Routing.

mod audio;
mod breakout;
mod initials;
mod retro;
mod scores;
mod sizzle;
mod ultranova;

use audio::Sounds;
use breakout::{Breakout, BreakoutAction};
use macroquad::prelude::*;
// Explizit, nicht nur per Glob: macroquad exportiert gleichnamige Farben
// (MAGENTA mit anderen Werten) — der explizite Import hat Vorrang.
use retro::{GOLD, MAGENTA};
use retro::*;
use scores::Scores;
use sizzle::{Sizzle, SizzleAction};
use ultranova::{UltraNova, UltraNovaAction};

// ---------------- Spiel-Liste ----------------

#[derive(Clone, Copy, PartialEq)]
enum GameId {
    Sizzle,
    Smash,
    UltraNova,
}

struct GameEntry {
    id: GameId,
    title: &'static str,
    subtitle: &'static str,
    accent: Color,
    available: bool,
    key: &'static str, // Schlüssel in scores.txt
}

const GAMES: [GameEntry; 3] = [
    GameEntry {
        id: GameId::Sizzle,
        title: "SIZZLE",
        subtitle: "SNAKE CLASSIC - ARROWS/WASD",
        accent: NEON,
        available: true,
        key: "sizzle",
    },
    GameEntry {
        id: GameId::Smash,
        title: "SMASH",
        subtitle: "BREAKOUT CLASSIC - ARROWS/SPACE",
        accent: MAGENTA,
        available: true,
        key: "smash",
    },
    GameEntry {
        id: GameId::UltraNova,
        title: "ULTRA-NOVA",
        subtitle: "TOP-DOWN SHOOTER - WASD + MOUSE + DASH",
        accent: CYAN,
        available: true,
        key: "ultranova",
    },
];

const CARD_W: f32 = 460.0;
const CARD_H: f32 = 84.0;
const CARD_GAP: f32 = 16.0;
const LIST_TOP: f32 = 266.0;

// ---------------- Aktives Spiel ----------------

enum ActiveGame {
    Sizzle(Sizzle),
    Breakout(Breakout),
    UltraNova(UltraNova),
}

impl ActiveGame {
    /// True, während im Spiel Initials getippt werden.
    fn initials_typing(&self) -> bool {
        match self {
            ActiveGame::Sizzle(s) => s.initials_typing(),
            ActiveGame::Breakout(b) => b.initials_typing(),
            ActiveGame::UltraNova(u) => u.initials_typing(),
        }
    }
}

fn update_game(
    g: &mut ActiveGame,
    dt: f32,
    rng: &mut Rng,
    sounds: &mut Sounds,
    scores: &mut Scores,
) -> bool {
    // true = zurück ins Menü
    match g {
        ActiveGame::Sizzle(s) => {
            matches!(s.update(dt, rng, sounds, scores), SizzleAction::BackToMenu)
        }
        ActiveGame::Breakout(b) => {
            matches!(b.update(dt, rng, sounds, scores), BreakoutAction::BackToMenu)
        }
        ActiveGame::UltraNova(u) => {
            matches!(u.update(dt, rng, sounds, scores), UltraNovaAction::BackToMenu)
        }
    }
}

fn draw_game(g: &ActiveGame, t: f32, sounds: &Sounds) {
    match g {
        ActiveGame::Sizzle(s) => s.draw(t, sounds),
        ActiveGame::Breakout(b) => b.draw(t, sounds),
        ActiveGame::UltraNova(u) => u.draw(t, sounds),
    }
}

fn window_conf() -> Conf {
    Conf {
        window_title: "NightArcade".to_owned(),
        window_width: WINDOW_W as i32,
        window_height: WINDOW_H as i32,
        window_resizable: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut sounds = Sounds::load().await;
    let mut scores = Scores::load();
    let mut rng = Rng::new();

    let mut game: Option<ActiveGame> = None;
    let mut selected: usize = 0;
    let mut t: f32 = 0.0;
    let mut sky = NightSky::new();

    loop {
        let dt = get_frame_time().min(0.25);
        t += dt;

        // Ton-Schalter gilt überall (Menü und Spiel) — außer während der
        // Initials-Eingabe: dort ist "M" auch ein Initial-Buchstabe und darf
        // den Ton nicht versehentlich umschalten.
        let typing_initials = game
            .as_ref()
            .map(ActiveGame::initials_typing)
            .unwrap_or(false);
        if is_key_pressed(KeyCode::M) && !typing_initials {
            sounds.muted = !sounds.muted;
        }

        if let Some(g) = game.as_mut() {
            if update_game(g, dt, &mut rng, &mut sounds, &mut scores) {
                game = None;
                selected = 0;
            }
        } else {
            sky.update(dt);
            // Menü-Navigation
            if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                selected = (selected + GAMES.len() - 1) % GAMES.len();
                sounds.play(&sounds.select);
            }
            if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                selected = (selected + 1) % GAMES.len();
                sounds.play(&sounds.select);
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                let entry = &GAMES[selected];
                match entry.id {
                    GameId::Sizzle => {
                        game = Some(ActiveGame::Sizzle(Sizzle::new(scores.get(entry.key))));
                        sounds.play(&sounds.start);
                    }
                    GameId::Smash => {
                        game = Some(ActiveGame::Breakout(Breakout::new(scores.get(entry.key))));
                        sounds.play(&sounds.start);
                    }
                    GameId::UltraNova => {
                        game = Some(ActiveGame::UltraNova(UltraNova::new(scores.get(entry.key))));
                        sounds.play(&sounds.start);
                    }
                }
            }
        }

        clear_background(BG);
        match &game {
            Some(g) => draw_game(g, t, &sounds),
            None => {
                sky.draw(t);
                draw_menu(t, selected, &scores);
                if sounds.muted {
                    let s = "SOUND OFF";
                    let w = measure_text(s, None, 14, 1.0).width;
                    draw_text(s, WINDOW_W - 12.0 - w, WINDOW_H - 20.0, 14.0, FOOD_COLOR);
                }
            }
        }
        draw_scanlines();
        next_frame().await;
    }
}

// ---------------- Menü-Zeichnung ----------------

fn draw_menu(t: f32, selected: usize, scores: &Scores) {
    // Titel: NIGHT / ARCADE in Neonfarben
    let size = 56.0;
    let tw = measure_text("NIGHT", None, size as u16, 1.0).width;
    let x = (WINDOW_W - tw) / 2.0;
    draw_text("NIGHT", x + 4.0, 100.0 + 4.0, size, Color::new(0.08, 0.18, 0.42, 1.0));
    draw_text("NIGHT", x, 100.0, size, CYAN);

    let aw = measure_text("ARCADE", None, size as u16, 1.0).width;
    let ax = (WINDOW_W - aw) / 2.0;
    draw_text("ARCADE", ax + 4.0, 164.0 + 4.0, size, Color::new(0.40, 0.10, 0.35, 1.0));
    draw_text("ARCADE", ax, 164.0, size, MAGENTA);

    // Trennlinie unter dem Titel
    draw_rectangle((WINDOW_W - 320.0) / 2.0, 192.0, 320.0, 2.0, NEON_DIM);

    centered_text("SELECT YOUR GAME", WINDOW_W, 250.0, 14.0, DIM_TEXT);

    // Spiel-Karten
    for (i, entry) in GAMES.iter().enumerate() {
        let y = LIST_TOP + i as f32 * (CARD_H + CARD_GAP);
        let x = (WINDOW_W - CARD_W) / 2.0;
        let sel = i == selected;

        draw_rectangle(x, y, CARD_W, CARD_H, HUD_BG);

        if sel {
            // Glow um die ausgewählte Karte
            draw_rectangle(
                x - 3.0,
                y - 3.0,
                CARD_W + 6.0,
                CARD_H + 6.0,
                Color::new(entry.accent.r, entry.accent.g, entry.accent.b, 0.12),
            );
        }

        let border = if sel {
            entry.accent
        } else {
            Color::new(0.15, 0.18, 0.25, 1.0)
        };
        draw_rectangle(x, y, CARD_W, 3.0, border);
        draw_rectangle(x, y + CARD_H - 3.0, CARD_W, 3.0, border);
        draw_rectangle(x, y, 3.0, CARD_H, border);
        draw_rectangle(x + CARD_W - 3.0, y, 3.0, CARD_H, border);

        if sel && blink(t) {
            draw_text(">", x - 32.0, y + CARD_H / 2.0 + 10.0, 26.0, GOLD);
        }

        let title_color = if entry.available { WHITE } else { DIM_TEXT };
        draw_text(entry.title, x + 24.0, y + 38.0, 26.0, title_color);
        draw_text(entry.subtitle, x + 24.0, y + 64.0, 14.0, DIM_TEXT);

        let best = scores.get(entry.key);
        if entry.available && best > 0 {
            let initials = scores.initials(entry.key);
            let s = if initials.is_empty() {
                format!("BEST {:06}", best)
            } else {
                format!("BEST {:06} {}", best, initials)
            };
            let sw = measure_text(&s, None, 14, 1.0).width;
            draw_text(&s, x + CARD_W - 16.0 - sw, y + 64.0, 14.0, GOLD);
        }
    }

    if blink(t) {
        centered_text("PRESS ENTER TO PLAY", WINDOW_W, 580.0, 18.0, GOLD);
    }
    let hint = "UP/DOWN SELECT - M SOUND";
    let hw = measure_text(hint, None, 14, 1.0).width;
    draw_text(hint, (WINDOW_W - hw) / 2.0, 628.0, 14.0, DIM_TEXT);
    centered_text("(C) 2026 NIGHTARCADE", WINDOW_W, 678.0, 12.0, Color::new(0.25, 0.28, 0.35, 1.0));
}