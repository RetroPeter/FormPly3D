# FormPly3D bauen

Alles, was FormPly3D zum Bauen braucht, liegt im Projekt: der eigene Code, der CAD-Kern unter
`third_party/core` (FormPly3D-Core) und – im Quelltext-Paket – alle Rust-Abhängigkeiten unter `vendor-crates/`.
Es muss nichts aus dem Internet geladen werden. Einmal installiert sein müssen nur die Werkzeuge.

## Werkzeuge

| Werkzeug | Version | wofür |
|---|---|---|
| Rust (rustup) | 1.101.0 (steht in `rust-toolchain.toml`) | die App |
| NSIS | 3.x | nur der Windows-Installer |
| MinGW-w64 | – | nur zum Bauen der Windows-App unter Linux |

Rust installieren: <https://rustup.rs>. Die passende Version holt sich `rustup` beim ersten Bauen
selbst; wer ganz ohne Internet bauen will, installiert sie vorher (`rustup toolchain install 1.101.0`).

## Ohne Internet bauen

Im Quelltext-Paket liegt `.cargo/config.toml`; sie lässt Cargo die Abhängigkeiten aus
`vendor-crates/` nehmen statt von crates.io. Dann reicht:

```bash
cargo build --release --offline -p formply3d          # die App für dieses System
```

Auf Rechnern mit wenig Arbeitsspeicher (unter 16 GB) `--profile ci` statt `--release` nehmen.
Das Ergebnis liegt in `target/release/formply3d` (unter Windows `formply3d.exe`).

### Windows

- **Unter Windows selbst:** Rust für `x86_64-pc-windows-msvc` (Standard bei rustup) und die
  „Build Tools für Visual Studio“ (C++-Werkzeuge) installieren, dann wie oben bauen. Den Installer
  baut `scripts/build-windows.sh` in der Git Bash, mit `TARGET=x86_64-pc-windows-msvc` und NSIS.
- **Unter Linux für Windows:** `rustup target add x86_64-pc-windows-gnu`, MinGW-w64 und NSIS
  installieren, dann `./scripts/build-windows.sh`. Ergebnis in `dist/windows/`:
  `FormPly3D.exe` und `FormPly3D-Setup-<Version>.exe`.

## Prüfen

```bash
cargo test --offline --profile ci -p formply3d
cargo clippy --offline --profile ci -p formply3d --all-targets
```

## Sync-Server

Der Sync-Server liegt in einem eigenen Repo: <https://github.com/RetroPeter/FormPly3D-Sync>. Dort steht auch, wie man ihn baut.

## Logo

Symbol, Schriftzug und Symbol mit Schriftzug liegen unter `branding/` als SVG (Schrift als Pfade,
keine Schriftart nötig) und als PNG in mehreren Größen. Neu erzeugen: `python3 scripts/make-branding.py`.
