//! NightArcade — Arcade-Menü und Spiel-Routing.

mod audio;
mod breakout;
mod combo;
mod initials;
mod retro;
mod scores;
mod settings;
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
use settings::Settings;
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

// ---------------- Screen-Übergang (CRT) ----------------

/// Was als nächstes Screen zeigen soll, sobald die CRT-Überblendung
/// ihre halbe Zeit erreicht hat.
enum Pending {
    ToMenu,
    ToGame(GameId),
}

/// CRT-Off/On-Übergang zwischen Menü und Spiel. `t` läuft von 0 bis
/// `duration`; zur halben Zeit (`half`) wird der eigentliche Screen getauscht
/// — dann ist das Bild vollständig kollabiert (schwarz) und der Wechsel
/// bleibt unsichtbar.
struct Transition {
    pending: Pending,
    t: f32,
    half: f32,
    duration: f32,
    switched: bool,
}

impl Transition {
    fn new(pending: Pending) -> Self {
        let duration = 0.5;
        Transition {
            pending,
            t: 0.0,
            half: duration / 2.0,
            duration,
            switched: false,
        }
    }

    /// Kollaps-Faktor für `draw_crt`: 0 = voll sichtbar, 1 = kollabiert.
    fn collapse(&self) -> f32 {
        if self.t < self.half {
            self.t / self.half
        } else {
            1.0 - (self.t - self.half) / self.half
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
    let mut settings = Settings::load();
    sounds.volume = settings.volume;
    let mut rng = Rng::new();
    let mut volume_display: f32 = 0.0; // > 0: Volume-Anzeige kurz zeigen

    let mut game: Option<ActiveGame> = None;
    let mut selected: usize = 0;
    let mut t: f32 = 0.0;
    let mut sky = NightSky::new();
    let mut transition: Option<Transition> = None;

    loop {
        let dt = get_frame_time().min(0.25);
        t += dt;
        volume_display = (volume_display - dt).max(0.0);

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

        // Screen-Wechsel nur ohne aktive CRT-Transition verarbeiten — sonst
        // würde ein erneuter Enter/BackToMenu den Übergang doppelt auslösen.
        let mut request: Option<Pending> = None;
        if transition.is_none() {
            if let Some(g) = game.as_mut() {
                if update_game(g, dt, &mut rng, &mut sounds, &mut scores) {
                    request = Some(Pending::ToMenu);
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
                // Lautstärke im Menü anpassen. Die physische Taste ist
                // layout-abhängig: US hat `=` (Equal), deutsches QWERTZ das `+`
                // rechts von `ü` (Keysym 43, das miniquad nicht als KeyCode
                // mappt). Deshalb zusätzlich Numpad (KpAdd/KpSubtract) und die
                // layout-aware Zeichen-Queue abfragen. Die Queue wird hier
                // geleert, damit sie sich im Menü nicht ansammelt.
                let mut up = is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd);
                let mut down = is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract);
                while let Some(c) = get_char_pressed() {
                    match c {
                        '+' => up = true,
                        '-' => down = true,
                        _ => {}
                    }
                }
                if up || down {
                    let step = 0.05;
                    settings.volume = if up {
                        (settings.volume + step).min(1.0)
                    } else {
                        (settings.volume - step).max(0.0)
                    };
                    settings.save();
                    sounds.volume = settings.volume;
                    volume_display = 1.5;
                }
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                    let entry = &GAMES[selected];
                    sounds.play(&sounds.start);
                    request = Some(Pending::ToGame(entry.id));
                }
            }
        }
        if let Some(req) = request {
            transition = Some(Transition::new(req));
        }

        // Transition fortschreiben; zur Mitte (Bild schwarz) den Screen tauschen.
        if let Some(tr) = transition.as_mut() {
            tr.t += dt;
            if !tr.switched && tr.t >= tr.half {
                match tr.pending {
                    Pending::ToMenu => {
                        game = None;
                        selected = 0;
                    }
                    Pending::ToGame(id) => {
                        let key = GAMES
                            .iter()
                            .find(|e| e.id == id)
                            .map(|e| e.key)
                            .unwrap_or("");
                        let best = scores.get(key);
                        game = Some(match id {
                            GameId::Sizzle => ActiveGame::Sizzle(Sizzle::new(best)),
                            GameId::Smash => ActiveGame::Breakout(Breakout::new(best)),
                            GameId::UltraNova => ActiveGame::UltraNova(UltraNova::new(best)),
                        });
                    }
                }
                tr.switched = true;
            }
            if tr.t >= tr.duration {
                transition = None;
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
                if volume_display > 0.0 {
                    draw_volume_indicator(settings.volume);
                }
            }
        }
        // CRT-Überblendung obendrauf, während ein Übergang läuft
        if let Some(tr) = transition.as_ref() {
            draw_crt(tr.collapse());
        }
        draw_scanlines();
        next_frame().await;
    }
}

// ---------------- Menü-Zeichnung ----------------

/// Kurze Volume-Anzeige (Label + Balken), solange die Volume-Anzeige aktiv ist.
fn draw_volume_indicator(volume: f32) {
    let pct = (volume * 100.0).round() as u32;
    let label = format!("VOLUME {:>3}%", pct);
    let lx = 14.0;
    let ly = WINDOW_H - 26.0;
    draw_text(&label, lx, ly, 14.0, CYAN);
    let lw = measure_text(&label, None, 14, 1.0).width;
    draw_rectangle(lx, ly + 5.0, lw, 3.0, NEON_DIM);
    draw_rectangle(lx, ly + 5.0, lw * volume, 3.0, CYAN);
}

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
    let hint = "UP/DOWN SELECT - M SOUND - +/- VOLUME";
    let hw = measure_text(hint, None, 14, 1.0).width;
    draw_text(hint, (WINDOW_W - hw) / 2.0, 628.0, 14.0, DIM_TEXT);
    centered_text("(C) 2026 NIGHTARCADE", WINDOW_W, 678.0, 12.0, Color::new(0.25, 0.28, 0.35, 1.0));
}