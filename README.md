# Snake (Retro Edition)

Ein kleines Snake-Spiel in Rust mit [macroquad](https://github.com/MacroQuad-RS/macroquad) — im Retro-Arcade-Look mit CRT-Scanlines, Partikeln, Screenshake und generierten Chip-Tune-Sounds.

## Spielen

```sh
cargo run
```

## Steuerung

| Taste | Aktion |
| --- | --- |
| Pfeiltasten / `W` `A` `S` `D` | steuern |
| `P` | Pause |
| `M` | Ton an/aus |
| `R` / `Leertaste` | Neustart (nach Game Over) |

## Features

- **Retro-Design:** Neon-Palette, Score-HUD im Arcade-Stil, CRT-Scanlines, Pixel-Deko-Schlange auf dem Titelbildschirm
- **Effekte:** Partikel-Burst beim Fressen und beim Tod, Screenshake, pulsierendes Futter, Glühen um die Schlange, Flicker bei Game Over, blinkende Prompts, „NEW HI-SCORE!“-Anzeige
- **Sounds:** komplette Chip-Tune-Effekte werden zur Laufzeit als Square-Wellen generiert (Fressen, Tod, Start, Pause) — keine Audio-Assets nötig
- **Gameplay:** die Schlange wird schneller, je mehr sie frisst; Highscore bleibt über Runden hinweg erhalten (solange das Programm läuft)