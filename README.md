<p align="center">
  <img src="branding/lockup/formply3d-lockup-light.svg" alt="FormPly3D" width="420">
</p>

<h1 align="center">FormPly3D</h1>

<p align="center">🇩🇪 <b>Deutsch</b> | 🇬🇧 <a href="README.en.md">English</a></p>

<p align="center"><a href="https://www.FormPly3D.de">www.FormPly3D.de</a></p>

<p align="center"><a href="https://www.buymeacoffee.com/RetroPeter"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="60" width="217"></a></p>

**FormPly3D** ist eine parametrische 3D-CAD-App für Windows, macOS, das iPad (auch iPhone) und Android (Beta),
geschrieben in Rust. Skizzieren, bemaßen, extrudieren, abrunden: mit Finger, Apple Pencil oder
Maus. Alle Plattformen nutzen denselben Code, denselben Geometrie-Kern und dasselbe Dateiformat
(`.formply`) und gleichen ihre Designs über einen eigenen, Ende-zu-Ende-verschlüsselten
Sync-Server ab.

> Die Bedienung orientiert sich an direkter Modellierung: Fläche antippen und ziehen, Kante
> antippen und abrunden. Windows, Mac und iPad sehen gleich aus und funktionieren gleich, nur
> Berührung und Stift kommen auf dem iPad dazu.

<p align="center">
  <img src="docs/img/modell.jpg" alt="FormPly3D mit Schraube und Mutter aus einer Vorlage" width="900">
</p>
<p align="center">
  <img src="docs/img/skizze.jpg" alt="Eine Skizze in FormPly3D: die Linie rastet am Kreisrand ein" width="900">
</p>

## Funktionen

- **Bedienung:** Werkzeuge in Gruppen an der linken Seite (Skizze, Einfügen, Konstruieren,
  Transformation, Erstellen, Ändern), die Ansicht rechts, Projekte als Startseite; die Namen der Werkzeuge
  mit den üblichen CAD-Begriffen, damit der Umstieg leicht fällt
- **Skizzen:** Linie, Bogen (durch drei Punkte), Spline mit Griffen, Rechteck, Kreis, Polygon,
  Langloch, Text. Projizieren, Kante versetzen, Ecke abrunden, Verlängern, Beschneiden, Konstruktion
- **Einschränkungen:** Bemaßen, Horizontal/Vertikal, Parallel, Senkrecht, Tangential,
  Zusammenfallend, Mittelpunkt, Konzentrisch, Gleich, Trennen, Sperren
- **Zeichnen:** drücken, ziehen, loslassen oder Punkt für Punkt; Rechtsklick (Tablet: zwei Finger
  tippen) bricht den Schritt ab; der gelbe Mittelpunkt zeigt X, Y und die Größe zum Eintippen
- **Fangen:** Raster 1, 0,5 oder 0,1 mm oder aus (Alt: frei), an Ecken, Enden und Mittelpunkten,
  am Rand von Kreisen und Bögen, tangential und an Punkten anderer Skizzen
- **Einfügen:** Bild zum Abzeichnen, Importieren, Grundkörper (Quader, Zylinder, Kugel, Kegel, Ring)
- **Konstruieren:** Ebene (versetzt oder gedreht), Achse (entlang einer Kante oder durch eine
  runde Fläche), Punkt (Ecke, Kantenmitte, Mittelpunkt); nutzbar bei Rotation, Muster, Spiegeln,
  Messen und zum Fangen in Skizzen
- **Erstellen:** Extrudieren, Rotation, Loft, Sweep, Prägen, Gewinde
- **Ändern:** Fläche ziehen, Fläche versetzen, Abrundung und Abschrägung (auch als Umschalter),
  Gehäuse, Vereinigung, Subtrahieren, Schnittmenge, Körper teilen
- **Transformation:** Bewegen/Drehen mit Pfeilen und Ringen, Ausrichten (Fläche, Ecke, Mitte),
  Skalieren, Spiegeln, Muster in Reihe und im Kreis
- **Messen:** Länge, Durchmesser, Abstand, X/Y/Z und Winkel. Ergebnisse lassen sich anheften
- **Druckprüfung:** Überhänge und zu dünne Wände farbig im Modell, Winkel und Mindestwandstärke
  einstellbar
- **Ansicht:** Schattiert, Röntgen, Drahtmodell, Schnitt, Ansichtswürfel, Zoom auf die Auswahl,
  Bauraum des 3D-Druckers
- **Verlauf und Elemente:** jeder Schritt links im Verlauf, Skizzen aufklappbar; die Körper rechts
  in Ordnern, ein- und ausblenden, isolieren
- **iPad:** Gesten zum Drehen (ein Finger, oder zwei Finger verdrehen), Verschieben und Zoomen, Doppeltippen auf einen Körper zum Bewegen,
  Drei-Finger-Wischen für Rückgängig, Handballen-Erkennung beim Apple Pencil
- **Dateien:** Öffnen von STEP, IGES, STL, 3MF, OBJ und glTF, Export als STEP, IGES, STL, 3MF
  und OBJ, Skizzen und Flächen als DXF (Laser, Plotter)
- **Sync:** Designs auf allen Geräten, auf dem Gerät verschlüsselt (siehe „Sync“)
- **Hell oder dunkel:** Die Darstellung folgt dem Gerät oder bleibt fest hell oder dunkel,
  umschaltbar in den Einstellungen

## Installieren

**Windows:** `FormPly3D-Setup-<Version>.exe` aus den
[Releases](https://github.com/RetroPeter/FormPly3D/releases) laden und starten. Der Installer
fragt nach Administratorrechten, installiert nach `C:\Programme\FormPly3D`, legt einen
Startmenü-Eintrag an und verknüpft `.formply`-Dateien mit FormPly3D. Eine ältere Installation
im Benutzerordner (AppData) räumt er dabei ab. Entfernen lässt sich FormPly3D unter „Apps &
Features“. Der Installer ist nicht signiert: Zeigt Windows „Der Computer wurde durch Windows
geschützt“, über „Weitere Informationen“ → „Trotzdem ausführen“ starten.

**Mac:** Unter [Releases](https://github.com/RetroPeter/FormPly3D/releases) liegt
`FormPly3D-<Version>-macOS.dmg` (Apple-Chip und Intel, ab macOS 11). DMG öffnen und FormPly3D in
„Programme“ ziehen. Beim ersten Start fragt macOS nach, weil die App nicht bei Apple notarisiert
ist: Rechtsklick auf die App › Öffnen. Zwei Finger auf dem Trackpad verschieben die Ansicht,
Zusammenziehen zoomt.

**iPad / iPhone:** Die App wird auf einem Mac mit Xcode gebaut und mit der eigenen Apple-ID
signiert, Schritt für Schritt in [`BAUEN-iPad.md`](BAUEN-iPad.md).

**Android (Beta):** Handys und Tablets ab Android 11. Die APK (`FormPly3D-<Version>-Android-Beta.apk`)
hängt signiert am [neuesten Release](https://github.com/RetroPeter/FormPly3D/releases/latest) und wird von Hand
installiert; GitHub baut sie bei jedem Release selbst. Auf dem Handy zeigt FormPly3D die Oberfläche quer
und etwas kleiner, damit alle Werkzeuge Platz haben. Mehr in [`BAUEN-Android.md`](BAUEN-Android.md).

## Sync

Der Sync-Server für Docker hat ein eigenes Repo:
[FormPly3D-Sync](https://github.com/RetroPeter/FormPly3D-Sync). Dort stehen Einrichtung, Betrieb
und die Statusseite im Browser.

- Die Designs werden auf dem Gerät verschlüsselt (FPE1). Ohne die Sync-Passphrase kann sie
  niemand lesen, auch nicht der Server.
- Abgeglichen werden nur Dateien, die FormPly3D öffnet. Bilder, PDFs und Archive im Ordner
  bleiben auf dem Gerät.
- Ändern zwei Geräte dieselbe Datei gleichzeitig, bleiben beide Fassungen erhalten (Konfliktkopie).
- Gelöschte Designs bleiben 60 Tage im Papierkorb des Servers und lassen sich in seiner
  Weboberfläche wiederherstellen (ab FormPly3D Sync 1.0.7).
- Ist der Server gerade nicht erreichbar, versucht FormPly3D es von selbst wieder, erst nach
  5 Sekunden, dann in wachsenden Abständen bis zu 5 Minuten. „Jetzt abgleichen“ versucht es
  sofort.
- **Kanäle:** FormPly3D gleicht nur seinen eigenen Kanal `design` ab. Ab FormPly3D Sync 1.0
  teilen sich mehrere Apps ein Konto (z. B. FormPly3D Vault mit dem Kanal `vault`): gleicher
  Server, gleiche Anmeldung, gleiche Sync-Passphrase, aber getrennte Daten. Der Kanal steht
  zusätzlich in den verschlüsselten Metadaten; ein Item, das dort für einen anderen Kanal
  versiegelt ist, wird übersprungen.
- Ältere Server (vor 1.0) funktionieren weiter, dort gibt es nur Designs. Die Sync-Einstellungen
  zeigen dann den Hinweis „Für FormPly3D Vault bitte FormPly3D Sync auf Version 1.0 oder neuer aktualisieren.“. Die
  Speicheranzeige nennt den Platz der Designs auf dem Server.

## Selbst bauen

### Aus dem Repository

```bash
git clone --recurse-submodules https://github.com/RetroPeter/FormPly3D
cd FormPly3D
cargo run --release -p formply3d
```

Auf Rechnern mit wenig Arbeitsspeicher (unter 16 GB) `--profile ci` statt `--release`
verwenden. Alle Werkzeuge und Versionen stehen in [`BAUEN.md`](BAUEN.md).

### Windows-Installer

```bash
# einmalig (Linux): rustup target add x86_64-pc-windows-gnu && sudo apt install mingw-w64 nsis
./scripts/build-windows.sh
```

Ergebnis in `dist/windows/`: `FormPly3D.exe` und `FormPly3D-Setup-<Version>.exe`. Unter Windows
selbst läuft das Skript in der Git Bash (mit `TARGET=x86_64-pc-windows-msvc` und installiertem
NSIS).

Auf GitHub baut **Actions › FormPly3D Windows › Run workflow** die Tests und die Exe,
**Actions › FormPly3D Mac › Run workflow** die DMG; das Ergebnis liegt danach als Download beim Lauf.

### Mac

```bash
# einmalig: xcode-select --install und Rust (https://rustup.rs)
ARCH=arm64 ./scripts/build-macos.sh     # Apple-Chips (M1 und neuer)
ARCH=x86_64 ./scripts/build-macos.sh    # Intel-Macs
./scripts/build-macos.sh                # beide in einer App
```

Ergebnis in `dist/macos/`: `FormPly3D.app` und `FormPly3D-<Version>-macOS.dmg`. Die App ist ad hoc
signiert; auf einem anderen Mac beim ersten Start mit Rechtsklick → Öffnen starten. Mit
`SIGN="Developer ID Application: …"` signiert das Skript mit einem eigenen Zertifikat.

### iPad

Das Xcode-Projekt liegt in `ios/FormPly3D.xcodeproj`, Xcode ruft beim Bauen selbst Rust auf.
Anleitung in [`BAUEN-iPad.md`](BAUEN-iPad.md).

### Android

Gradle-Projekt in `android/`, die App selbst ist die Rust-Bibliothek aus `apps/formply3d-android`:
`scripts/build-android.sh`. Anleitung in [`BAUEN-Android.md`](BAUEN-Android.md).

## Projektaufbau

```
apps/formply3d        die App (Windows, iPad, Android, auch Linux/macOS): Oberfläche, Werkzeuge, Ansicht
apps/formply3d-ios    Einstieg für iOS (Dateien-App, Apple Pencil)
apps/formply3d-android Einstieg für Android (Dateiauswahl, Tastatur)
ios/                  Xcode-Projekt
android/              Gradle-Projekt (Activity, App-Icon)
packaging/windows     Windows-Installer (NSIS)
branding/             Logo, Schriftzug, App-Icons
third_party/core      CAD-Kern FormPly3D-Core (Git-Submodul)
```

Den Sync-Client (Verschlüsselung, Sync-API, Ordnerabgleich) teilen sich FormPly3D und FormPly3D Vault:
Cargo lädt ihn beim Bauen aus [`FormPly3D-Sync/rust/formply-sync`](https://github.com/RetroPeter/FormPly3D-Sync/tree/main/rust/formply-sync).

Änderungen je Version stehen in [`CHANGELOG.md`](CHANGELOG.md).

## Zweckbestimmung

FormPly3D ist ein kostenloses, nicht-kommerzielles Open-Source-Werkzeug zum Erstellen von
3D-Modellen für Hobby, Ausbildung, Prototypen und 3D-Druck. Es ist kein zertifiziertes
Konstruktionswerkzeug für sicherheitskritische Teile. Maße, Festigkeit und Eignung eines Teils
prüft, wer es fertigt oder einsetzt. Die vollständigen Hinweise stehen in der App unter
„Info“. Fehler bitte über die [Issues](https://github.com/RetroPeter/FormPly3D/issues) melden.

## Unterstützen

FormPly3D, FormPly3D Sync und FormPly3D Vault sind kostenlos und frei. Wenn du das Projekt
unterstützen willst, freue ich mich über einen Kaffee.

<p align="center"><a href="https://www.buymeacoffee.com/RetroPeter"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="60" width="217"></a></p>

## Lizenz

© 2026 Peter Schäfer (RetroPeter) · [www.FormPly3D.de](https://www.FormPly3D.de) · [www.RetroPeter.de](https://www.RetroPeter.de)

FormPly3D ist freie Software unter der
[GNU Affero General Public License v3.0 oder später](LICENSE) (AGPL-3.0-or-later).

**Name und Logo** „FormPly3D“, „FormPly3D Sync“, „FormPly3D Vault“ und das FormPly-Logo sind
davon ausgenommen (AGPL-3.0, Abschnitt 7 c und e): Wer FormPly3D weitergibt, muss einen eigenen
Namen und ein eigenes Logo verwenden und darf seine Fassung nicht als das Original ausgeben.
Offizielle Fassungen veröffentlicht nur der Urheber. Einzelheiten stehen in [`NOTICE.md`](NOTICE.md).

Die verwendeten Open-Source-Bausteine (CAD-Kern, Rust-Bibliotheken, Schriften) und ihre
Lizenzen stehen in [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
