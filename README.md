# NightArcade

Eine kleine Retro-Arcade-Sammlung in Rust mit [macroquad](https://github.com/MacroQuad-RS/macroquad) — Neon-Look, CRT-Scanlines, Partikel, Screenshake und zur Laufzeit generierte Chip-Tune-Sounds (keine Audio-Assets nötig).

## Starten

```sh
cargo run
```

## Menü

Im Arcade-Menü wähle ich das Spiel mit `↑`/`↓` (oder `W`/`S`) und starte es mit `Enter`/`Leertaste`. `M` schaltet den Ton um; `-`/`+` passen die Lautstärke an (wird in `settings.txt` gespeichert). `ESC` pausiert das Spiel; ein zweiter `ESC`-Druck beendet es und brings mich zurück ins Menü.

## Spiele

| Spiel | Beschreibung |
| --- | --- |
| **Sizzle** | Der Snake-Klassiker: Neon-Schlange auf 20×20-Feld, wird schneller mit jedem Futterstück, Highscore bleibt über Runden hinweg erhalten. Steuerung: Pfeiltasten/WASD, `P` Pause, `R`/`Enter`/`Leertaste` Neustart. Fällt ein neuer Rekord, werden 3-Buchstaben-Initials abgefragt. |
| **Smash** | Der Breakout-Klassiker: 10×6 Neon-Steine, 3 Leben, Ball wird mit jeder Level schneller. Stein-Treffer = Partikel-Burst + Screenshake, Reflektionswinkel hängt von der Trefferposition auf dem Paddle ab. Steuerung: Pfeiltasten/`A`/`D` Paddle, `Leertaste` Ball abschießen, `P` Pause, `R`/`Enter` Neustart. Fällt ein neuer Rekord, werden 3-Buchstaben-Initials abgefragt. |
| **Ultra-Nova** | Twin-Stick Shoot-Em-Up: Neon-Schiff wird mit WASD/Pfeilen bewegt (8-Wege), die Maus ist das Zielretikel — Auto-Feuer schießt auf den Cursor. `Leertaste` dash't in Bewegungsrichtung (kurze Unverwundbarkeit, Cooldown). Jäger + schnellere Darter spawnen in immer dichter werdenden Wellen an den Rändern und jagen dich. Besiegte Gegner lassen gelegentlich Power-Up-Drops fallen: **Rapid Fire**, **Spread Shot**, **Piercing Shots**, **Schild**, **Extra-Leben**, **Zeitlupe** und **Orbit-Drohne** (aktive Effekte als Timer-Icons oben links). 3 Leben mit Unverwundbarkeit nach Treffer. Steuerung: WASD/Pfeile + Maus + `Leertaste` Dash, `P` Pause, `R`/`Enter` Neustart. Fällt ein neuer Rekord, werden 3-Buchstaben-Initials abgefragt. |

## Features

- **Retro-Design:** Neon-Palette, Arcade-HUD, CRT-Scanlines, Pixel-Deko, blinkende Prompts
- **Effekte:** Partikel-Bursts, Screenshake, pulsierendes Futter, Glow, Death-Flicker, „NEW HI-SCORE!"
- **Sounds:** Square-Wellen-Chiptune-Effekte werden zur Laufzeit als WAV generiert (Fressen, Tod, Start, Pause, Menü-Navigation)
- **Persistent Highscores:** werden in `scores.txt` im Startverzeichnis gespeichert (sobald ein Rekord fällt), bleiben also über Neustarts hinweg erhalten. Die Datei ist leicht von Hand editierbar (`name=punktzahl[,INITIALS]`, Initials optional — alte Zeilen bleiben gültig) und liegt in der `.gitignore`.
- **High-Score-Initials:** Fällt in einem Spiel ein neuer Rekord, erscheint nach Game Over eine 3-Buchstaben-Eingabe (Tippen, `Backspace`/`←` korrigieren, `Enter` speichern, `ESC` überspringt). Die Initials werden neben dem Rekord im Menü angezeigt (`BEST 001234 ABC`).
- **Persistent Settings:** Die Lautstärke wird in `settings.txt` gespeichert — gleiche Robustheit wie `scores.txt` (fehlende/kaputte Datei fällt auf Defaults zurück), manuell editierbar.
- **Combo-/Multiplier-System:** Schnelle Treffer in Folge (Fressen, Ziegel, Kills) erhöhen den Multiplikator (bis x5) und vervielfachen die Punkte. Ein Zeitfenster muss eingehalten werden, sonst verfällt die Kette; bei Ballverlust (Smash) oder Treffer (Ultra-Nova) wird sie zurückgesetzt. Die Anzeige sitzt in der HUD unter dem SCORE.

## Struktur

- `src/main.rs` — Arcade-Menü und Spiel-Routing
- `src/sizzle.rs` — Snake-Spiel
- `src/breakout.rs` — Breakout-Spiel
- `src/ultranova.rs` — Top-Down-Shooter
- `src/retro.rs` — gemeinsame Effekte (Palette, RNG, Partikel, Screenshake, Scanlines)
- `src/initials.rs` — wiederverwendbares 3-Buchstaben-Widget für Highscore-Initials
- `src/audio.rs` — generierte Sounds
- `src/scores.rs` — persistente Highscores
- `src/settings.rs` — persistente Einstellungen (Lautstärke)
- `src/combo.rs` — Combo-/Multiplier-System (Zeitfenster, Stufen, HUD-Anzeige)

## Geplante Arbeiten

- **Git-Historie umstrukturieren:** Der Ultra-Nova-Commit (`254243b`) bündelt Power-ups, Sound-Feintuning und ESC/Leertaste-Steuerung in einem Commit, weil `ultranova.rs` stark verwoben ist. Geplant ist, die Historie in logische, atomare Commits zu zerlegen (Power-ups getrennt von Steuerung und Sound), damit sich jede Änderung einzeln reverten und nachvollziehen lässt.