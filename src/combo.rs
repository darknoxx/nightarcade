//! Combo-/Multiplier-System für alle drei Arcade-Spiele.
//!
//! Wiederholte Treffer (Fressen, Ziegel, Kills) innerhalb eines kurzen
//! Zeitfensters erhöhen die Combo und damit den Score-Multiplikator. Das
//! Fenster verfällt, wenn keine weiteren Treffer kommen — das belohnt
//! schnelles, kettenartiges Spielen und bestraft Zögern.

use macroquad::prelude::*;
// Explizit, nicht nur per Glob: macroquad exportiert ein gleichnamiges GOLD.
use crate::retro::{GOLD, NEON_DIM};

/// Treffer pro Multiplikator-Stufe: alle `TIER` Treffer in Folge eine Stufe
/// höher (x1 → x2 → x3 …), gedeckelt bei `MAX_MULT`.
const TIER: u32 = 3;
const MAX_MULT: u32 = 5;

/// Combo-Tracker mit Zeitfenster. Pro Spiel eine Instanz; jeder Score-Treffer
/// verlängert sie per `hit()`, jedes Frame zählt `update(dt)` sie herunter.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Combo {
    count: u32,  // Treffer in Folge
    timer: f32,  // Restzeit des Fensters in Sekunden
    window: f32, // Fenstertbreite in Sekunden
}

impl Combo {
    /// Neue, leere Combo. `window` = Sekunden, in denen der nächste Treffer
    /// die Kette verlängern muss.
    pub fn new(window: f32) -> Self {
        Combo {
            count: 0,
            timer: 0.0,
            window,
        }
    }

    /// Treffer registrieren: Combo verlängern und Fenster neu starten.
    pub fn hit(&mut self) {
        self.count += 1;
        self.timer = self.window;
    }

    /// Fenster fortschreiben. Läuft die Zeit ohne Treffer ab, verfällt die
    /// komplette Kette.
    pub fn update(&mut self, dt: f32) {
        if self.timer > 0.0 {
            self.timer -= dt;
            if self.timer <= 0.0 {
                self.count = 0;
                self.timer = 0.0;
            }
        }
    }

    /// Kette manuell nullen (z.B. bei Schaden im Spiel).
    pub fn reset(&mut self) {
        self.count = 0;
        self.timer = 0.0;
    }

    /// True, solange eine aktive Kette läuft (steuert die HUD-Anzeige).
    pub fn active(&self) -> bool {
        self.count > 0
    }

    /// Score-Multiplikator: alle TIER Treffer eine Stufe höher, max MAX_MULT.
    pub fn multiplier(&self) -> u32 {
        (self.count / TIER + 1).min(MAX_MULT)
    }

    /// Restzeit als Anteil (0..1) — für den HUD-Balken.
    pub fn time_fraction(&self) -> f32 {
        if self.window <= 0.0 {
            return 0.0;
        }
        (self.timer / self.window).clamp(0.0, 1.0)
    }
}

/// Combo-Anzeige in der HUD: „COMBO xN" plus ein Restzeit-Balken, der pro
/// Frame schrumpft. Sie sitzt unter dem SCORE-Wert in der freien unteren
/// Leiste der HUD — die Mitte ist in Smash/Ultra-Nova durch Level-/WAVE-
/// Anzeige und Leben belegt, unten links ist in allen drei Spielen frei.
/// Der Balken bleibt links der Power-Up-Chips (ab x=100 in Ultra-Nova).
/// Solange keine aktive Kette läuft, wird nichts gezeichnet.
pub fn draw_combo_hud(combo: &Combo) {
    if !combo.active() {
        return;
    }
    let label = format!("COMBO x{}", combo.multiplier());
    let lw = measure_text(&label, None, 12, 1.0).width;
    let x = 14.0; // wie der SCORE-Wert
    let y = 62.0; // unter dem SCORE-Wert (Baseline 52)
    draw_text(&label, x, y, 12.0, GOLD);
    // Restzeit-Balken rechts vom Label, gedeckelt bei x=96 (links der Chips).
    let bar_x = x + lw + 6.0;
    let bar_max = 96.0 - bar_x;
    if bar_max > 4.0 {
        draw_rectangle(bar_x, 54.0, bar_max, 3.0, NEON_DIM);
        draw_rectangle(bar_x, 54.0, bar_max * combo.time_fraction(), 3.0, GOLD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_marks_active_and_restarts_window() {
        let mut c = Combo::new(2.0);
        assert!(!c.active());
        c.hit();
        assert!(c.active());
        assert!((c.timer - 2.0).abs() < 1e-6);
    }

    #[test]
    fn multiplier_rises_every_tier_hits() {
        let mut c = Combo::new(2.0);
        assert_eq!(c.multiplier(), 1); // 0 Treffer
        c.hit();
        c.hit();
        assert_eq!(c.multiplier(), 1); // 2 Treffer -> x1
        c.hit();
        assert_eq!(c.multiplier(), 2); // 3 Treffer -> x2
        for _ in 0..3 {
            c.hit();
        }
        assert_eq!(c.multiplier(), 3); // 6 -> x3
        for _ in 0..3 {
            c.hit();
        }
        assert_eq!(c.multiplier(), 4); // 9 -> x4
        for _ in 0..6 {
            c.hit();
        }
        assert_eq!(c.multiplier(), 5); // 15 -> x5 (Cap)
    }

    #[test]
    fn window_expiry_resets_combo() {
        let mut c = Combo::new(1.0);
        c.hit();
        c.hit();
        c.hit(); // 3 Treffer -> x2
        assert_eq!(c.multiplier(), 2);
        c.update(0.5);
        assert!(c.active()); // Fenster noch offen
        c.update(0.6);
        assert!(!c.active()); // Fenster abgelaufen -> Kette verfällt
        assert_eq!(c.multiplier(), 1);
        assert!(c.timer.abs() < 1e-6);
    }

    #[test]
    fn reset_clears_everything() {
        let mut c = Combo::new(2.0);
        c.hit();
        c.reset();
        assert!(!c.active());
        assert_eq!(c.multiplier(), 1);
    }

    #[test]
    fn time_fraction_is_bounded() {
        let mut c = Combo::new(2.0);
        c.hit();
        assert!((c.time_fraction() - 1.0).abs() < 1e-6);
        c.update(1.0);
        assert!((c.time_fraction() - 0.5).abs() < 1e-6);
    }
}