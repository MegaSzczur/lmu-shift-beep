# LMU GT3 Optimal Shift Beep

Prosta, lekka aplikacja na Windows (~4,4 MB, bez SimHuba). Daje sygnał dźwiękowy i opcjonalny pasek HUD w optymalnym momencie zmiany biegu dla aut LMGT3 w **Le Mans Ultimate**.

Dane punktów zmiany biegów: **Blamant** — [YouTube](https://www.youtube.com/watch?v=9aLDwIj8SJg) · [Arkusz](https://docs.google.com/spreadsheets/d/1pkg5TlZGw_1MsR1xso5ICXKwpSZ9RyerXNkgK9ln5lc/edit?usp=sharing)

## Co ma
- tryb predykcyjny (`dRPM/dt`, domyślnie `450 ms`) i stałe offsety na bieg
- pomiar realnego czasu reakcji po zmianie biegu (przycisk *Ustaw*)
- 3 wbudowane dźwięki `.wav` + import własnych `.wav` / `.mp3`
- nakładkę HUD (bieg, click-through, pozycja, rozmiar, przezroczystość; wymaga trybu *Borderless* lub *Windowed*)
- auto-rozpoznawanie aut i przełożeń (*Standard* / *Le Mans*) + ręczne nadpisania
- motywy: ciemny, jasny i OLED
- 7 języków (PL, EN, DE, ES, PT, IT, FR)
- wyciszenie w boksach, na limiterze, na `R`/`N`/`6`, przy małym gazie, w menu i dla innych klas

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
- `logos\` — opcjonalne ikony aut PNG (np. `ferrari.png`); bez nich są zwykłe odznaki

## SmartScreen
Plik `.exe` nie jest podpisany — przy pierwszym uruchomieniu kliknij *Więcej informacji → Uruchom mimo to*.

## Budowanie
```powershell
cargo test
cargo build --release
```

## Licencja
[MIT](LICENSE)
