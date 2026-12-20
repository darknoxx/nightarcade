//! Persistent Highscores — gespeichert in `scores.txt` im Startverzeichnis.
//!
//! Format: eine Zeile pro Spiel, `name=punktzahl[,INITIALS]`. Der
//! Initials-Teil ist optional: ältere `name=punktzahl`-Zeilen bleiben
//! gültig (rückwärtskompatibel) und lesen sich als leere Initials.
//! Kommentarzeilen (`#`) und Leerzeilen werden ignoriert, damit die
//! Datei leicht von Hand editierbar bleibt.

use std::collections::HashMap;
use std::fs;

const FILE: &str = "scores.txt";

/// Ein Highscore-Eintrag: Punktzahl + Initials des Rekordhalters.
/// `initials` ist leer, solange nie welche eingegeben wurden.
#[derive(Clone, PartialEq, Debug)]
pub struct ScoreEntry {
    pub score: u32,
    pub initials: String,
}

pub struct Scores {
    map: HashMap<String, ScoreEntry>,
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
        self.map.get(game).map(|e| e.score).unwrap_or(0)
    }

    /// Initials des aktuellen Rekordhalters — leer, wenn nie eingetragen.
    pub fn initials(&self, game: &str) -> &str {
        self.map
            .get(game)
            .map(|e| e.initials.as_str())
            .unwrap_or("")
    }

    /// Überschreibt den Highscore nur, wenn es ein echter Rekord ist, und
    /// schreibt die Datei sofort — ein Rekord bleibt so auch bei einem
    /// Spiel-Abbruch erhalten. Die Initials des alten Rekordhalters
    /// verfallen mit dem Rekord (der neue Halter darf sie setzen).
    pub fn submit(&mut self, game: &str, score: u32) {
        if score <= self.get(game) {
            return;
        }
        self.map.insert(
            game.to_string(),
            ScoreEntry {
                score,
                initials: String::new(),
            },
        );
        self.write();
    }

    /// Initials für einen Spiel-Schlüssel setzen und sofort speichern.
    pub fn set_initials(&mut self, game: &str, initials: &str) {
        let entry = self
            .map
            .entry(game.to_string())
            .or_insert_with(|| ScoreEntry {
                score: 0,
                initials: String::new(),
            });
        entry.initials = initials.to_string();
        self.write();
    }

    fn write(&self) {
        if let Err(e) = fs::write(FILE, format_scores(&self.map)) {
            eprintln!("Warnung: Highscore konnte nicht gespeichert werden: {}", e);
        }
    }
}

/// `name=punktzahl[,INITIALS]`-Zeilen parsen; ungültige Zeilen werden
/// übersprungen. Initials werden auf max. 3 alphanumerische Zeichen
/// gekürzt und in Großbuchstaben geschrieben.
fn parse_scores(content: &str) -> HashMap<String, ScoreEntry> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            let (score_str, initials) = match val.split_once(',') {
                Some((s, i)) => (s, i),
                None => (val, ""),
            };
            if let Ok(score) = score_str.trim().parse::<u32>() {
                let initials: String = initials
                    .trim()
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .take(3)
                    .collect::<String>()
                    .to_ascii_uppercase();
                map.insert(
                    key.trim().to_string(),
                    ScoreEntry { score, initials },
                );
            }
        }
    }
    map
}

/// Highscores als lesbare, stable sortierte Datei formatieren.
/// Einträge ohne Initials bleiben im alten Format (`name=punktzahl`).
fn format_scores(map: &HashMap<String, ScoreEntry>) -> String {
    let mut out = String::from("# NightArcade Highscores\n");
    let mut entries: Vec<(&String, &ScoreEntry)> = map.iter().collect();
    entries.sort_by_key(|(k, _)| k.as_str());
    for (key, entry) in entries {
        if entry.initials.is_empty() {
            out.push_str(&format!("{}={}\n", key, entry.score));
        } else {
            out.push_str(&format!("{}={},{}\n", key, entry.score, entry.initials));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(score: u32, initials: &str) -> ScoreEntry {
        ScoreEntry {
            score,
            initials: initials.to_string(),
        }
    }

    #[test]
    fn parse_reads_score_and_optional_initials() {
        let map = parse_scores(
            "# Kommentar\n\nsizzle=42,ABC\nbroken-line\npong=7\nbad=abc\nultra=99,Q7Z\n",
        );
        assert_eq!(map.get("sizzle"), Some(&entry(42, "ABC")));
        assert_eq!(map.get("pong"), Some(&entry(7, ""))); // altes Format
        assert_eq!(map.get("ultra"), Some(&entry(99, "Q7Z")));
        assert_eq!(map.len(), 3);
    }

    #[test]
    fn parse_truncates_and_filters_initials() {
        let map = parse_scores("sizzle=10,ab-CDEF!\n");
        // Kleinbuchstaben werden großgeschrieben, Sonderzeichen gefiltert,
        // auf 3 Zeichen gekürzt
        assert_eq!(map.get("sizzle"), Some(&entry(10, "ABC")));
    }

    #[test]
    fn missing_file_starts_at_zero() {
        let scores = Scores { map: parse_scores("") };
        assert_eq!(scores.get("sizzle"), 0);
        assert_eq!(scores.initials("sizzle"), "");
    }

    #[test]
    fn format_is_sorted_and_has_header() {
        let mut map = HashMap::new();
        map.insert("zebra".to_string(), entry(1, ""));
        map.insert("sizzle".to_string(), entry(9, "ABC"));
        let out = format_scores(&map);
        assert!(out.starts_with("# NightArcade Highscores\n"));
        assert!(out.contains("zebra=1\n"));
        assert!(out.contains("sizzle=9,ABC\n"));
        let sizzle_pos = out.find("sizzle=9,ABC").unwrap();
        let zebra_pos = out.find("zebra=1").unwrap();
        assert!(sizzle_pos < zebra_pos); // alphabetisch sortiert
    }

    #[test]
    fn roundtrip_parse_format() {
        let original = "sizzle=123,ABC\npong=45\n";
        let map = parse_scores(original);
        let formatted = format_scores(&map);
        let reparsed = parse_scores(&formatted);
        assert_eq!(map, reparsed);
    }
}