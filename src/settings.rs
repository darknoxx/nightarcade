//! Persistent Settings — gespeichert in `settings.txt` im Startverzeichnis.
//!
//! Format: `key=value`-Zeilen, Kommentarzeilen (`#`) und Leerzeilen werden
//! ignoriert. Aktuell wird nur `volume` (0.0..=1.0) unterstützt. Fehlende oder
//! ungültige Keys fallen auf Defaults zurück — die Datei bringt das Spiel nie
//! zum Crashen (gleiche Robustheit wie `scores.rs`).

use std::fs;

const FILE: &str = "settings.txt";

/// Standard-Lautstärke — entspricht dem bisherigen `MASTER_VOLUME` in audio.rs.
const DEFAULT_VOLUME: f32 = 0.25;

/// Persistierte Einstellungen.
#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub volume: f32,
}

impl Settings {
    /// Liest die Settings-Datei. Fehlt sie (oder ist sie kaputt), gelten die
    /// Defaults.
    pub fn load() -> Self {
        let content = fs::read_to_string(FILE).unwrap_or_default();
        Settings {
            volume: parse_volume(&content).unwrap_or(DEFAULT_VOLUME),
        }
    }

    /// Schreibt die Settings sofort. Schreibfehler sind nur eine Warnung.
    pub fn save(&self) {
        if let Err(e) = fs::write(FILE, format_settings(self)) {
            eprintln!("Warnung: Settings konnten nicht gespeichert werden: {}", e);
        }
    }
}

/// `volume=`-Zeile parsen; Wert auf 0.0..=1.0 geklemmt. `None`, wenn keine
/// gültige volume-Zeile gefunden wurde. Ungültige Zeilen werden übersprungen.
fn parse_volume(content: &str) -> Option<f32> {
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "volume" {
            continue;
        }
        if let Ok(v) = val.trim().parse::<f32>() {
            return Some(v.clamp(0.0, 1.0));
        }
    }
    None
}

/// Settings als lesbare Datei formatieren.
fn format_settings(s: &Settings) -> String {
    format!("# NightArcade Settings\nvolume={:.2}\n", s.volume)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_volume() {
        assert_eq!(parse_volume("# Kommentar\n\nvolume=0.50\n"), Some(0.5));
    }

    #[test]
    fn parse_clamps_volume() {
        assert_eq!(parse_volume("volume=2.5"), Some(1.0));
        assert_eq!(parse_volume("volume=-1"), Some(0.0));
    }

    #[test]
    fn missing_or_invalid_falls_back_to_default() {
        assert_eq!(parse_volume(""), None);
        assert_eq!(parse_volume("volume=abc"), None);
        assert_eq!(parse_volume("other=1"), None);
        // load() bei fehlender Datei -> Default
        let s = Settings::load();
        assert!(s.volume >= 0.0 && s.volume <= 1.0);
    }

    #[test]
    fn format_has_header_and_value() {
        let s = Settings { volume: 0.4 };
        let out = format_settings(&s);
        assert!(out.starts_with("# NightArcade Settings\n"));
        assert!(out.contains("volume=0.40\n"));
    }
}