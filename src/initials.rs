//! Arcade-Widget: 3-Buchstaben-Initials-Eingabe für neue Highscores.
//!
//! Für alle Spiele wiederverwendbar: aktiv halten, `update` pro Frame
//! aufrufen — gibt `true` zurück, sobald die Initials mit Enter bestätigt
//! wurden. Danach `text()` abfragen und mit `draw` zeichnen.

use macroquad::prelude::*;

use crate::audio::Sounds;
use crate::retro::{blink, centered_text, DIM_TEXT, GOLD, HUD_BG};

const SLOTS: usize = 3;
const SLOT_W: f32 = 56.0;
const SLOT_H: f32 = 64.0;
const SLOT_GAP: f32 = 14.0;

/// Wirft alle wartenden Zeichen aus macroquads Eingabe-Queue.
///
/// Die Queue wird — anders als `keys_pressed` — NICHT pro Frame geleert:
/// im Spiel getippte Zeichen (WASD!) würden sich sonst an Sammeln und
/// fluten das Widget, sobald es aktiv wird. Solange es inaktiv ist,
/// sollten die Spiele die Queue damit leeren.
pub fn discard_chars() {
    while get_char_pressed().is_some() {}
}

pub struct Initials {
    letters: [char; SLOTS],
    pos: usize, // Slot, der gerade bearbeitet wird (0..=SLOTS)
    done: bool,
    // Tasten, die beim Erscheinen des Fensters bereits gedrückt waren.
    // Siehe `update`: deren Wiederholungs-Events dürfen nicht ins Feld.
    held_at_start: Vec<KeyCode>,
    settled: bool,
}

impl Initials {
    pub fn new() -> Self {
        // Merkelt sich die beim Aktivieren gedrückten Tasten. Beim Tod wird
        // oft noch eine Bewegungstaste gehalten (z.B. 'A' nach links); deren
        // Key-Repeat-Events würden sonst als Buchstaben ins Feld tropfen.
        let held = get_keys_down();
        let settled = held.is_empty();
        Initials {
            letters: [' '; SLOTS],
            pos: 0,
            done: false,
            held_at_start: held.into_iter().collect(),
            settled,
        }
    }

    /// Verarbeitet die Eingabe für diesen Frame. Gibt `true` genau einmal
    /// im Frame zurück, in dem die Initials mit Enter bestätigt wurden.
    pub fn update(&mut self, sounds: &Sounds) -> bool {
        if self.done {
            return false;
        }

        // Eingabe erst annehmen, wenn keine der beim Erscheinen gehaltenen
        // Tasten mehr gedrückt wird. macroquad schiebt JEDES Zeichen in die
        // Queue — auch Wiederholungen (Key-Repeat) einer gedrückt gehaltenen
        // Taste. Hält der Spieler noch eine Bewegungstaste zum Todeszeitpunkt,
        // fluten deren Repeat-Events sonst das Feld. Solange eine solche
        // Taste gedrückt ist: Queue verwerfen und Eingabe ignorieren.
        if !self.settled {
            discard_chars();
            if self.held_at_start.iter().all(|&k| !is_key_down(k)) {
                self.settled = true;
            }
            return false;
        }

        // Buchstaben/Zahlen füllen den aktuellen Slot und rücken vor
        // (die Queue kann mehrere Zeichen pro Frame enthalten).
        while let Some(ch) = get_char_pressed() {
            if self.pos < SLOTS && ch.is_alphanumeric() {
                self.letters[self.pos] = ch.to_ascii_uppercase();
                self.pos += 1;
                sounds.play(&sounds.select);
            }
        }

        // Cursor: Backspace/← einen Slot zurück, → einen Slot vor
        if (is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::Left)) && self.pos > 0 {
            self.pos -= 1;
            self.letters[self.pos] = ' ';
            sounds.play(&sounds.select);
        }
        if is_key_pressed(KeyCode::Right) && self.pos < SLOTS {
            self.pos += 1;
        }

        // Enter bestätigt — aber erst, wenn alle drei Slots gefüllt sind.
        // Unvollständige Eingabe bekommt Denied-Feedback statt Stille.
        if is_key_pressed(KeyCode::Enter) {
            if self.pos == SLOTS {
                self.done = true;
                sounds.play(&sounds.start);
                return true;
            }
            sounds.play(&sounds.denied);
        }

        false
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Die eingegebenen Initials (3 Zeichen) — erst sinnvoll nach
    /// `is_done()`.
    pub fn text(&self) -> String {
        self.letters.iter().collect()
    }

    /// Zeichnet das Overlay: Titel, drei Slots, Hint. `y` ist die
    /// Basislinie des Titels.
    pub fn draw(&self, t: f32, window_w: f32, y: f32) {
        centered_text("ENTER YOUR INITIALS", window_w, y, 20.0, GOLD);

        let total = SLOT_W * SLOTS as f32 + SLOT_GAP * (SLOTS as f32 - 1.0);
        let x0 = (window_w - total) / 2.0;
        let sy = y + 26.0;
        for i in 0..SLOTS {
            let x = x0 + i as f32 * (SLOT_W + SLOT_GAP);
            let active = !self.done && i == self.pos;

            draw_rectangle(x, sy, SLOT_W, SLOT_H, HUD_BG);

            let border = if active {
                if blink(t) {
                    GOLD
                } else {
                    WHITE
                }
            } else if self.letters[i] != ' ' {
                WHITE
            } else {
                DIM_TEXT
            };
            draw_rectangle_lines(x, sy, SLOT_W, SLOT_H, 2.0, border);

            let ch = if self.letters[i] == ' ' { '_' } else { self.letters[i] };
            let s = ch.to_string();
            let cw = measure_text(&s, None, 36, 1.0).width;
            let cc = if active || self.letters[i] != ' ' {
                WHITE
            } else {
                DIM_TEXT
            };
            draw_text(&s, x + (SLOT_W - cw) / 2.0, sy + SLOT_H / 2.0 + 13.0, 36.0, cc);
        }

        centered_text(
            "TYPE LETTERS - ENTER: SAVE - BACKSPACE: EDIT",
            window_w,
            y + 108.0,
            14.0,
            LIGHTGRAY,
        );
    }
}