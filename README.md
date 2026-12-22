<div align="center">
  <img src="assets/logo.png" alt="LMU GT3 Optimal Shift Beep" width="96" height="96" />
  <h1>LMU GT3 Optimal Shift Beep</h1>
  <p>Lightweight Windows app (~4.4 MB, no SimHub needed) with an audio shift cue and optional HUD bar for LMGT3 cars in <strong>Le Mans Ultimate</strong>.</p>
  <p>
    <a href="https://github.com/MegaSzczur/lmu-shift-beep/releases/latest"><img alt="Download v1.0.0" src="https://img.shields.io/badge/Download-v1.0.0-105BFF?style=flat-square" /></a>
    <img alt="Windows" src="https://img.shields.io/badge/Windows-x64-21232E?style=flat-square" />
    <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-FE8500?style=flat-square" />
    <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/License-MIT-4B5563?style=flat-square" /></a>
  </p>
  <p><strong>English</strong> · <a href="README.pl.md">Polski</a></p>
</div>

<p align="center">
  <img src="assets/screenshots/main-dark.png" alt="Main tab" width="46%" />
  &nbsp;&nbsp;
  <img src="assets/screenshots/cars-dark.jpg" alt="Cars / Advanced tab" width="46%" />
</p>

Shift point data by **Blamant** — [YouTube](https://www.youtube.com/watch?v=9aLDwIj8SJg) · [Spreadsheet](https://docs.google.com/spreadsheets/d/1pkg5TlZGw_1MsR1xso5ICXKwpSZ9RyerXNkgK9ln5lc/edit?usp=sharing)

## Features
- predictive mode (`dRPM/dt`, default `450 ms`) and static per-gear offsets
- live shift reaction readout (one-click *Sync* to lead time)
- 3 built-in `.wav` chimes + custom `.wav` / `.mp3` import
- HUD overlay bar (gear, click-through lock, drag/resize, opacity; requires *Borderless* or *Windowed* mode)
- automatic car & gearing detection (*Standard* / *Le Mans*) + per-car overrides
- themes: Dark, Light, and OLED
- 7 languages (EN, PL, DE, ES, PT, IT, FR)
- muted in pits, limiter, `R`/`N`/`6`, low throttle, menus, and other classes

## Base shift points (RPM)

| Car | Standard | Le Mans |
| --- | ---: | ---: |
| Ferrari 296 LMGT3 | 7300 | 7300 |
| Aston Martin Vantage AMR LMGT3 | 6950 | 6950 |
| BMW M4 LMGT3 | 6950 | 6850 |
| McLaren 720S LMGT3 Evo | 7600 | 7700 |
| Porsche 911 GT3 R LMGT3 | 8800 | 8900 |
| Ford Mustang LMGT3 | 7950 | 7850 |
| Lexus RC F LMGT3 | 6950 | 7150 |
| Mercedes-AMG LMGT3 | 7000 | 7100 |
| Lamborghini Huracan LMGT3 Evo2 | 8200 | 8100 |
| Corvette Z06 LMGT3.R | 7600 | 7700 |

## Telemetry setup (one-time)
1. Download `rFactor2SharedMemoryMapPlugin64.dll` from [rF2SharedMemoryMapPlugin](https://github.com/TheIronWolfModding/rF2SharedMemoryMapPlugin) and copy it into `<LMU>\Plugins\`.
2. In `<LMU>\UserData\player\CustomPluginVariables.JSON`, set (keep the leading space in `" Enabled"`):
   ```json
   {
     "rFactor2SharedMemoryMapPlugin64.dll": {
       " Enabled": 1
     }
   }
   ```

## User files
Everything is stored in `%AppData%\LmuShiftBeep\`:
- `settings.json`, `cars.override.json` — settings
- `sounds\` — custom audio files
- `logos\` — optional custom PNG car icons (e.g. `ferrari.png`). Real brand logos are not bundled because they are trademarks — if you want them for personal use, place your own PNGs here; otherwise built-in geometric badges are used.

## SmartScreen
The `.exe` is unsigned — on first launch, click *More info → Run anyway*.

## Build
```powershell
cargo test
cargo build --release
```

## License
[MIT](LICENSE)

Built with assistance from Google Gemini. Feedback is welcome — I'm not a programmer, so there may be rough edges or bugs.
