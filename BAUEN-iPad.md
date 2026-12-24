# FormPly3D für das iPad bauen

Die iPad-App ist dieselbe App wie unter Windows (gleicher Code, gleicher Kern). Gebaut wird sie
auf einem Mac mit Xcode. Das fertige Xcode-Projekt liegt in `ios/FormPly3D.xcodeproj`. Beim Bauen
ruft Xcode selbst Rust auf (`ios/build-rust.sh`).

## Einmal einrichten

1. **macOS und Xcode:** Xcode aus dem App Store oder von
   [developer.apple.com/download/all](https://developer.apple.com/download/all/) installieren.
   Auf macOS 13 Ventura ist das Xcode 15.x. Danach Xcode einmal starten und die
   Zusatzkomponenten installieren lassen.
2. **Apple-ID in Xcode:** Xcode → Einstellungen → Accounts → „+“ → Apple ID. Eine kostenlose
   Apple-ID reicht.
3. **Rust:**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source "$HOME/.cargo/env"
   rustup target add aarch64-apple-ios x86_64-apple-ios
   ```

## Projekt öffnen

Den Quellcode (ZIP) entpacken und `formply/ios/FormPly3D.xcodeproj` doppelklicken. Oder alles in
einem Rutsch im Terminal (prüft Xcode, richtet Rust ein und baut gleich die IPA für Weg 2):

```bash
bash ~/Desktop/formply/ios/setup-mac.sh
```

Im ZIP-Download von GitHub fehlt FormPly3D-Core (`third_party/core`, ein Git-Submodul). Das
Skript und der Xcode-Build laden es dann selbst nach, genau in dem Stand aus
`third_party/core.commit` (eine Internetverbindung braucht es dafür einmal).

## Auf dem iPad starten (Weg 1: direkt aus Xcode)

1. In Xcode links das Projekt „FormPly3D“ wählen → Target „FormPly3D“ → **Signing &
   Capabilities** → bei **Team** deine Apple-ID („Personal Team“) wählen.
2. Das iPad per Kabel anschließen und auf dem iPad „Vertrauen“ tippen.
3. Ab iPadOS 16: auf dem iPad **Einstellungen → Datenschutz & Sicherheit → Entwicklermodus**
   einschalten und neu starten.
4. Oben in Xcode das iPad als Ziel wählen und **▶︎ (⌘R)** drücken.
   Der erste Build dauert lange, weil der ganze CAD-Kern übersetzt wird (auf einem 2017er Mac
   gut 30–60 Minuten). Spätere Builds gehen schneller.
5. Beim ersten Start auf dem iPad: **Einstellungen → Allgemein → VPN und Geräteverwaltung** →
   deine Apple-ID → „Vertrauen“.

Mit einer kostenlosen Apple-ID läuft die App 7 Tage. Danach einfach wieder aus Xcode starten.

## Weg 2: als IPA für SideStore oder AltStore

Wenn Xcode das iPad nicht kennt („device support“ fehlt, weil das iPad ein neueres iPadOS hat als
dieses Xcode), baut ein Skript eine unsignierte IPA:

```bash
bash formply/ios/make-ipa.sh
```

`ios/FormPly3D.ipa` dann wie bei Cartarium mit SideStore oder AltStore installieren. Die beiden
signieren die App beim Installieren mit deiner Apple-ID.

## Im Simulator

In Xcode als Ziel einen iPad-Simulator wählen und ▶︎ drücken. Das Skript baut dann für den
Simulator (`x86_64-apple-ios` auf einem Intel-Mac).

## Wo die Dateien liegen

Designs, Exporte, Bilder und Zeichnungen speichert die App in ihrem eigenen Ordner. In der
Dateien-App heißt er **Auf meinem iPad → FormPly3D**. Von dort lassen sie sich teilen, zum
Beispiel eine 3MF an die Slicer-App. Neue Modelle zum Öffnen legst du ebenfalls dort hinein. Der
Sync gleicht genau diesen Ordner ab.

## Wenn der Build scheitert

Xcode zeigt die Fehler links im Fehler-Navigator (⌘5). Die roten Zeilen bitte kopieren und
schicken. Die meisten Fehler kommen aus dem Rust-Teil, im Bericht unter „Rust bauen“ steht dann
die genaue Meldung.

Häufig:

- **„cargo: command not found“ / „Rust fehlt“:** Rust ist nicht installiert oder Xcode findet es
  nicht. Schritt 3 wiederholen und Xcode neu starten.
- **„Signing for FormPly3D requires a development team“:** In Signing & Capabilities ein Team
  wählen.
- **„Failed to register bundle identifier“:** Die Bundle-ID ist bei Apple schon vergeben. Unter
  Signing & Capabilities die Bundle-ID ändern, zum Beispiel auf `de.deinname.formply3d`.

## App Store und TestFlight (GitHub)

Der Ablauf **FormPly3D iPad** baut die signierte App auf GitHub und lädt sie zu TestFlight hoch. Er
startet von selbst, sobald auf GitHub ein Release veröffentlicht wird (der Tag muss zur
App-Version passen, z. B. `v1.6.0`), und lässt sich unter Actions › FormPly3D iPad auch von Hand
starten. Die Build-Nummer ist die Laufnummer des Ablaufs.

Er braucht diese Secrets im Repository (Settings › Secrets and variables › Actions):

| Secret | Inhalt |
|---|---|
| `APPLE_DIST_CERT_P12_BASE64` | Apple-Distribution-Zertifikat als .p12, Base64-kodiert |
| `APPLE_DIST_CERT_PASSWORD` | Passwort der .p12 |
| `APPSTORE_API_KEY_P8` | Inhalt des App-Store-Connect-API-Schlüssels (.p8) |
| `APPSTORE_KEY_ID` | Schlüssel-ID des API-Schlüssels |
| `APPSTORE_ISSUER_ID` | Issuer-ID aus App Store Connect › Benutzer und Zugriff › Integrationen |
| `APPLE_TEAM_ID` | Team-ID aus dem Developer-Konto |

Vorher einmal im Developer-Konto die App-ID `de.retropeter.formply3d` und ein
App-Store-Bereitstellungsprofil dafür anlegen, und in App Store Connect die App.
