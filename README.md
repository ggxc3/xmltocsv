# XML → CSV

Desktopová aplikácia v Ruste ([GPUI](https://gpui.rs) cez [GPUI Kit](https://gpui-kit.com)), ktorá prevádza XML merania z **PROMAX RANGER Neo** (režim FM, `COVERAGE`) do CSV formátu `MeranieMPX_<názov>.csv`.

## Používanie

1. Pretiahni XML súbor(y) do okna, alebo klikni a vyber.
2. Zvoľ, kam uložiť CSV (pri viacerých súboroch sa vyberá priečinok; ak tam už CSV existujú, aplikácia sa spýta, či ich prepísať).

Predvolený profil **MPX** nič nastavovať nepotrebuje.

### Profily

Ikonou ⚙ sa otvorí editor profilu. Profil určuje:

- koľko prvých meracích bodov preskočiť (MPX: 10),
- názov výstupného súboru (`{nazov}` = názov XML súboru),
- zoznam stĺpcov: zdroj (dátum, čas, pevná hodnota alebo veličina z XML), názov, jednotka, prevod `hodnota × násobok + posun` a či sa stĺpec zapíše trojmo ako `(Min)`, `(Average)`, `(Max)`.

Vstavaný profil sa nedá prepísať, úpravy sa uložia ako nový profil. Profily sa dajú exportovať/importovať ako `.json`, takže zákazníkovi stačí poslať súbor profilu.

Keď XML obsahuje veličinu, ktorú profil nezapisuje, aplikácia na to upozorní a ponúkne ju pridať.

### Vstavaný profil MPX

Definícia je v [`crates/core/profiles/mpx.json`](crates/core/profiles/mpx.json).

| CSV stĺpec | Zdroj v XML | Prevod |
|---|---|---|
| Time Stamp / TimeStamp | `CPOINT@date` / `CPOINT@time` | `2026-04-22` → `22.04.2026` |
| Level | `LEVEL` (dBµV) | −107 → dBm |
| MPX Power | `MODULATIONPOWER` (dBr) | — |
| Deviation MPX | `MPXFREQUENCYDEVIATION` (kHz) | ×1000 → Hz |
| AM Depth | `AMDEPTH` (%) | — |
| Peak Deviation, RF Offset, Deviation M/Pilot/S/RDS/DARC/SCA | — | `0.0` |
| GPS Longitude/Latitude/Altitude/HDOP | — | `INV` |

Čísla sa zapisujú rovnako ako v pôvodnom programe (formát Python `repr`, napr. `-32.099999999999994`). Test `reproduces_original_program_output` overuje, že výstup je bajt po bajte zhodný s pôvodným CSV.

## Vývoj

Používa sa stabilný Rust od 1.100.1 (`rustup update stable`), GPUI 0.3 a GPUI Kit 1.0. Na macOS Xcode (kvôli Metal shaderom), na Windows Visual Studio Build Tools a Windows SDK.

```sh
cargo run -p xmltocsv        # spustenie aplikácie
cargo test --workspace       # testy (jadro aj UI integračné testy)
```

`XMLTOCSV_DATA_DIR=/nejaky/priecinok cargo run -p xmltocsv` spustí aplikáciu s inými profilmi a nastaveniami (inak sa používa `%APPDATA%\sk.ggxc3.xmltocsv`, na macOS `~/Library/Application Support/sk.ggxc3.xmltocsv`, ten istý priečinok ako v Tauri verzii).

### Štruktúra

| Crate | Obsah |
|---|---|
| [`crates/core`](crates/core) (`xmltocsv-core`) | Doménová logika bez UI: profily, čítanie XML, zostavenie tabuľky, zápis CSV, uložené profily a nastavenia. |
| [`crates/app`](crates/app) (`xmltocsv`) | GPUI aplikácia: obrazovka prevodu, editor profilu, natívne dialógy. |

## Release

GitHub → **Actions → Release (semver) → Run workflow**:

- `bump`: `patch` / `minor` / `major`, alebo
- `version_override`: presná verzia `X.Y.Z`.

GitHub Actions testuje a zostavuje aplikáciu iba pre Windows x64. Workflow vydania podpíše prenosný `XmlToCsv_X.Y.Z.exe`, uloží novú verziu do `main` a pridá tag `vX.Y.Z`. Zverejní EXE a jeho podpis.

Na Macu môžeš aplikáciu spúšťať a testovať lokálne príkazmi z časti Vývoj. Voliteľný príkaz `bash scripts/package-macos.sh` pripraví lokálny balík s podpisom bez notarizácie.

Ku každému balíku patrí súbor `.sig` s podpisom Ed25519 nad výstupom `shasum -a 256` pre samotný názov súboru (bez cesty). Vydanie vyžaduje súkromný kľúč vo formáte PEM v GitHub Actions secret `COLLECTOR_SIGNING_KEY`. Podpis balíka je nezávislý od systémového podpisu aplikácie.
