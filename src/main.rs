//! NightArcade — Arcade-Menü und Spiel-Routing.

mod audio;
mod retro;
mod scores;
mod sizzle;

use audio::Sounds;
use macroquad::prelude::*;
use retro::{GOLD, MAGENTA};
use retro::*;
use scores::Scores;
use sizzle::{Sizzle, SizzleAction};

// ---------------- Spiel-Liste ----------------

struct GameEntry {
    title: &'static str,
    subtitle: &'static str,
    accent: Color,
    available: bool,
}

const GAMES: [GameEntry; 2] = [
    GameEntry {
        title: "SIZZLE",
        subtitle: "SNAKE CLASSIC - ARROWS/WASD",
        accent: NEON,
        available: true,
    },
    GameEntry {
        title: "? ? ?",
        subtitle: "COMING SOON",
        accent: DIM_TEXT,
        available: false,
    },
];

const CARD_W: f32 = 460.0;
const CARD_H: f32 = 84.0;
const CARD_GAP: f32 = 18.0;
const LIST_TOP: f32 = 306.0;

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

    let mut game: Option<Sizzle> = None;
    let mut selected: usize = 0;
    let mut menu_best: u32 = scores.get("sizzle");
    let mut t: f32 = 0.0;

    loop {
        let dt = get_frame_time().min(0.25);
        t += dt;

        // Ton-Schalter gilt überall (Menü und Spiel)
        if is_key_pressed(KeyCode::M) {
            sounds.muted = !sounds.muted;
        }

        if let Some(g) = game.as_mut() {
            let back = matches!(
                g.update(dt, &mut rng, &mut sounds, &mut scores),
                SizzleAction::BackToMenu
            );
            if back {
                menu_best = g.best();
                game = None;
                selected = 0;
            }
        } else {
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
                if GAMES[selected].available {
                    game = Some(Sizzle::new(menu_best));
                    sounds.play(&sounds.start);
                } else {
                    sounds.play(&sounds.denied);
                }
            }
        }

        clear_background(BG);
        match &game {
            Some(g) => g.draw(t, &sounds),
            None => {
                draw_menu(t, selected, menu_best);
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

fn draw_menu(t: f32, selected: usize, menu_best: u32) {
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

    // Pixel-Deko-Schlange unter dem Titel
    draw_pixel_snake(WINDOW_W / 2.0, 210.0);

    centered_text("SELECT YOUR GAME", WINDOW_W, 280.0, 14.0, DIM_TEXT);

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

        if entry.available && menu_best > 0 {
            let s = format!("BEST {:06}", menu_best);
            let sw = measure_text(&s, None, 14, 1.0).width;
            draw_text(&s, x + CARD_W - 16.0 - sw, y + 64.0, 14.0, GOLD);
        }
    }

    if blink(t) {
        centered_text("PRESS ENTER TO PLAY", WINDOW_W, 550.0, 18.0, GOLD);
    }
    let hint = "UP/DOWN SELECT - M SOUND";
    let hw = measure_text(hint, None, 14, 1.0).width;
    draw_text(hint, (WINDOW_W - hw) / 2.0, 630.0, 14.0, DIM_TEXT);
    centered_text("(C) 2026 NIGHTARCADE", WINDOW_W, 678.0, 12.0, Color::new(0.25, 0.28, 0.35, 1.0));
}