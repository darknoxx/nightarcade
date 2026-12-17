//! Persistent Highscores — gespeichert in `scores.txt` im Startverzeichnis.
//!
//! Format: eine Zeile pro Spiel, `name=punktzahl`. Kommentarzeilen (`#`)
//! und Leerzeilen werden ignoriert, damit die Datei leicht von Hand
//! editierbar bleibt.

use std::collections::HashMap;
use std::fs;

const FILE: &str = "scores.txt";

pub struct Scores {
    map: HashMap<String, u32>,
}

impl Scores {
    /// Liest die Highscore-Datei. Fehlt sie (oder ist sie kaputt), startet
    /// alles bei 0 — das Spiel crasht niemals wegen der Datei.
    pub fn load() -> Self {
        let content = fs::read_to_string(FILE).unwrap_or_default();
        Scores {
            map: parse_scores(&content),
        }
    }

    pub fn get(&self, game: &str) -> u32 {
        self.map.get(game).copied().unwrap_or(0)
    }

    /// Überschreibt den Highscore nur, wenn es ein echter Rekord ist, und
    /// schreibt die Datei sofort — ein Rekord bleibt so auch bei einem
    /// Spiel-Abbruch erhalten.
    pub fn submit(&mut self, game: &str, score: u32) {
        if score <= self.get(game) {
            return;
        }
        self.map.insert(game.to_string(), score);
        if let Err(e) = fs::write(FILE, format_scores(&self.map)) {
            eprintln!("Warnung: Highscore konnte nicht gespeichert werden: {}", e);
        }
    }
}

/// `name=punktzahl`-Zeilen parsen; ungültige Zeilen werden übersprungen.
fn parse_scores(content: &str) -> HashMap<String, u32> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            if let Ok(score) = val.trim().parse::<u32>() {
                map.insert(key.trim().to_string(), score);
            }
        }
    }
    map
}

/// Highscores als lesbare, stable sortierte Datei formatieren.
fn format_scores(map: &HashMap<String, u32>) -> String {
    let mut out = String::from("# NightArcade Highscores\n");
    let mut entries: Vec<(&String, &u32)> = map.iter().collect();
    entries.sort_by_key(|(k, _)| k.as_str());
    for (key, val) in entries {
        out.push_str(&format!("{}={}\n", key, val));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ignores_junk_and_reads_valid_lines() {
        let map = parse_scores(
            "# Kommentar\n\nsizzle=42\nbroken-line\npong=7\nbad=abc\n",
        );
        assert_eq!(map.get("sizzle"), Some(&42));
        assert_eq!(map.get("pong"), Some(&7));
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn missing_file_starts_at_zero() {
        let scores = Scores { map: parse_scores("") };
        assert_eq!(scores.get("sizzle"), 0);
    }

    #[test]
    fn format_is_sorted_and_has_header() {
        let mut map = HashMap::new();
        map.insert("zebra".to_string(), 1);
        map.insert("sizzle".to_string(), 9);
        let out = format_scores(&map);
        assert!(out.starts_with("# NightArcade Highscores\n"));
        let sizzle_pos = out.find("sizzle=9").unwrap();
        let zebra_pos = out.find("zebra=1").unwrap();
        assert!(sizzle_pos < zebra_pos); // alphabetisch sortiert
    }

    #[test]
    fn roundtrip_parse_format() {
        let original = "sizzle=123\npong=45\n";
        let map = parse_scores(original);
        let formatted = format_scores(&map);
        let reparsed = parse_scores(&formatted);
        assert_eq!(map, reparsed);
    }
}