# FormPly3D für Android bauen

Die Android-App ist dieselbe App wie unter Windows und auf dem iPad (gleicher Code, gleicher
Kern). Auf Handys zeigt sie die Oberfläche quer und etwas kleiner, damit alle Werkzeuge ohne
Scrollen Platz haben; auf Tablets dreht sie sich frei. Die Beta läuft ab Android 11 auf Geräten
mit 64-Bit-ARM-Prozessor (praktisch alle aktuellen Handys und Tablets).

## Am einfachsten: GitHub baut die APK

Wird auf GitHub ein Release veröffentlicht, baut **FormPly3D Android** die mit dem Release-Schlüssel
signierte APK und hängt sie mit ihrer Prüfsumme an dieses Release
(`FormPly3D-<Version>-Android-Beta.apk`). Das Release muss den Tag `v<Version>` tragen, passend zu
`versionName` in `android/app/build.gradle`.

Von Hand: **Actions → FormPly3D Android → Run workflow**. Nach dem Lauf liegt die APK unten beim Lauf
unter **Artifacts** („FormPly3D-Android“).

## Selbst bauen (Linux oder macOS)

1. **Rust** mit dem Android-Ziel und cargo-ndk:
   ```bash
   rustup target add aarch64-linux-android
   cargo install cargo-ndk
   ```
2. **Android-SDK und NDK**, am einfachsten über Android Studio (SDK Manager: „Android SDK
   Platform 36“, „NDK (Side by side)“), dazu Java 17 und Gradle 8.14.
3. Die Pfade setzen, zum Beispiel:
   ```bash
   export ANDROID_HOME=$HOME/Android/Sdk
   export ANDROID_NDK_HOME=$ANDROID_HOME/ndk/27.2.12479018
   ```
4. Bauen:
   ```bash
   scripts/build-android.sh
   ```
   Die APK liegt danach in `dist/android/FormPly3D.apk`.

## Auf dem Gerät installieren

Die APK aufs Handy oder Tablet kopieren (Kabel, Cloud, Mail) und antippen. Beim ersten Mal fragt
Android, ob Apps aus dieser Quelle installiert werden dürfen. Die Beta ist mit einem
Entwicklerschlüssel signiert und hängt an jedem Release auf GitHub, nicht im Play Store.

## Dateien

Die Designs liegen im privaten Speicher der App (wie auf dem iPad) und werden über FormPly3D
Sync abgeglichen. **Öffnen …** holt Dateien über die Android-Dateiauswahl herein, Exporte legt
die App über dieselbe Auswahl ab, wo du möchtest.
