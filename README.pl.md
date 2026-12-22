<div align="center">
  <img src="assets/logo.png" alt="LMU GT3 Optimal Shift Beep" width="96" height="96" />
  <h1>LMU GT3 Optimal Shift Beep</h1>
  <p>Lekka aplikacja na Windows (~4,4 MB, bez SimHuba) z sygnałem dźwiękowym i paskiem HUD dla aut LMGT3 w <strong>Le Mans Ultimate</strong>.</p>
  <p>
    <a href="https://github.com/MegaSzczur/lmu-shift-beep/releases/latest"><img alt="Pobierz v1.0.0" src="https://img.shields.io/badge/Pobierz-v1.0.0-105BFF?style=flat-square" /></a>
    <img alt="Windows" src="https://img.shields.io/badge/Windows-x64-21232E?style=flat-square" />
    <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-FE8500?style=flat-square" />
    <a href="LICENSE"><img alt="Licencja MIT" src="https://img.shields.io/badge/Licencja-MIT-4B5563?style=flat-square" /></a>
  </p>
  <p><a href="README.md">English</a> · <strong>Polski</strong></p>
</div>

<p align="center">
  <img src="assets/screenshots/main-dark.png" alt="Zakładka główna" width="46%" />
  &nbsp;&nbsp;
  <img src="assets/screenshots/cars-dark.jpg" alt="Zakładka Auta / Zaawansowane" width="46%" />
</p>

Dane punktów zmiany biegów: **Blamant** — [YouTube](https://www.youtube.com/watch?v=9aLDwIj8SJg) · [Arkusz](https://docs.google.com/spreadsheets/d/1pkg5TlZGw_1MsR1xso5ICXKwpSZ9RyerXNkgK9ln5lc/edit?usp=sharing)

## Co ma
- tryb predykcyjny (`dRPM/dt`, domyślnie `450 ms`) i stałe offsety na bieg
- pomiar czasu reakcji po zmianie biegu (przycisk *Ustaw*)
- 3 wbudowane dźwięki `.wav` + import własnych `.wav` / `.mp3`
- nakładkę HUD (bieg, click-through, pozycja, rozmiar, przezroczystość; wymaga trybu *Borderless* lub *Windowed*)
- auto-rozpoznawanie aut i przełożeń (*Standard* / *Le Mans*) + ręczne nadpisania
- motywy: ciemny, jasny i OLED
- 7 języków (PL, EN, DE, ES, PT, IT, FR)
- wyciszenie w boksach, na limiterze, na `R`/`N`/`6`, przy małym gazie, w menu i dla innych klas

## Bazowe punkty zmiany biegów (RPM)

| Auto | Standard | Le Mans |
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

## Konfiguracja telemetrii (raz)
1. Pobierz `rFactor2SharedMemoryMapPlugin64.dll` z [rF2SharedMemoryMapPlugin](https://github.com/TheIronWolfModding/rF2SharedMemoryMapPlugin) i wrzuć do `<LMU>\Plugins\`.
2. W `<LMU>\UserData\player\CustomPluginVariables.JSON` ustaw (zostaw spację przed `Enabled`):
   ```json
   {
     "rFactor2SharedMemoryMapPlugin64.dll": {
       " Enabled": 1
     }
   }
   ```

## Pliki użytkownika
Wszystko zapisuje się w `%AppData%\LmuShiftBeep\`:
- `settings.json`, `cars.override.json` — ustawienia
- `sounds\` — własne dźwięki
- `logos\` — opcjonalne ikony aut PNG (np. `ferrari.png`). Nie mogę udostępniać logotypów marek (znaki towarowe) — jeśli chcesz ich używać na własny użytek, wrzuć własne pliki PNG do tego folderu; bez nich wyświetlane są zwykłe odznaki.

## SmartScreen
Plik `.exe` nie jest podpisany — przy pierwszym uruchomieniu kliknij *Więcej informacji → Uruchom mimo to*.

## Budowanie
```powershell
cargo test
cargo build --release
```

## Licencja
[MIT](LICENSE)

Projekt powstał przy użyciu Google Gemini. Feedback jest mile widziany — nie jestem programistą, więc mogą występować jakieś niedociągnięcia lub błędy.
