<p align="center">
  <img src="branding/lockup/formply3d-lockup-light.svg" alt="FormPly3D" width="420">
</p>

<h1 align="center">FormPly3D</h1>

<p align="center">🇩🇪 <a href="README.md">Deutsch</a> | 🇬🇧 <b>English</b></p>

<p align="center"><a href="https://www.FormPly3D.de">www.FormPly3D.de</a></p>

<p align="center"><a href="https://www.buymeacoffee.com/RetroPeter"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="60" width="217"></a></p>

**FormPly3D** is a parametric 3D CAD app for Windows, macOS, the iPad (iPhone too) and Android (beta), written in
Rust. Sketch, dimension, extrude, fillet: with a finger, the Apple Pencil or a mouse. All
platforms share the same code, the same geometry kernel and the same file format (`.formply`),
and keep their designs in step through a self-hosted, end-to-end encrypted sync server.

> It works by direct modelling: tap a face and pull it, tap an edge and round it. Windows, the Mac and
> the iPad look and work the same; the iPad adds touch and the pencil.

<p align="center">
  <img src="docs/img/modell.jpg" alt="FormPly3D with a bolt and nut from a template" width="900">
</p>
<p align="center">
  <img src="docs/img/skizze.jpg" alt="A sketch in FormPly3D: the line snaps to the circle's rim" width="900">
</p>

## Features

- **Layout:** tools in groups down the left (Sketch, Insert, Construct, Transform, Create, Modify), the view
  on the right, projects as the start page; the tools use the usual CAD terms, so switching is easy
- **Sketches:** line, arc (through three points), spline with handles, rectangle, circle,
  polygon, slot, text. Project, offset edge, round corner, extend, trim, construction
- **Constraints:** dimension, horizontal/vertical, parallel, perpendicular, tangent, coincident,
  midpoint, concentric, equal, split, lock
- **Drawing:** press, drag, release or point by point; a right click (tablet: tap with two
  fingers) cancels the step; the yellow centre shows X, Y and the size to type in
- **Snapping:** a 1, 0.5 or 0.1 mm grid or none (Alt: free), to corners, ends and midpoints, to
  the rim of circles and arcs, tangentially and to points of other sketches
- **Insert:** picture to trace, import, primitives (box, cylinder, sphere, cone, torus)
- **Construct:** plane (offset or turned), axis (along an edge or through a round face), point
  (corner, middle of an edge, centre); usable in revolve, pattern, mirror, measuring and for
  snapping in sketches
- **Create:** extrude, revolve, loft, sweep, emboss, thread
- **Modify:** pull face, offset face, fillet and chamfer (one tap to switch), shell, union,
  subtract, intersect, split body
- **Transform:** move/rotate with arrows and rings, align (face, corner, middle), scale, mirror,
  linear and circular pattern
- **Measuring:** length, diameter, distance, X/Y/Z and angle. Results can be pinned
- **Print check:** overhangs and walls too thin shown in colour on the model, angle and thinnest
  wall adjustable
- **View:** shaded, X-ray, wireframe, section, view cube, zoom to the selection, the 3D printer's
  build volume
- **History and elements:** every step on the left in the history, sketches unfold; the bodies
  on the right in folders, show and hide, isolate
- **iPad:** gestures to orbit (one finger, or twist two), pan and zoom, double tap on a body to move it, three-finger swipe to undo,
  palm rejection with the Apple Pencil
- **Files:** opens STEP, IGES, STL, 3MF, OBJ and glTF, exports STEP, IGES, STL, 3MF and OBJ,
  sketches and faces as DXF (laser, plotter)
- **Sync:** designs on every device, encrypted on the device (see “Sync”)
- **Light or dark:** the look follows the device or stays light or dark, switchable in the
  settings

## Install

**Windows:** download `FormPly3D-Setup-<version>.exe` from the
[releases](https://github.com/RetroPeter/FormPly3D/releases) and run it. The installer asks for
administrator rights, installs to `C:\Program Files\FormPly3D`, adds a Start menu entry and
opens `.formply` files with FormPly3D. An older installation in the user folder (AppData) is
removed on the way. FormPly3D is removed under “Apps & features”. The installer is not signed:
if Windows shows “Windows protected your PC”, choose “More info” → “Run anyway”.

**Mac:** [Releases](https://github.com/RetroPeter/FormPly3D/releases) has
`FormPly3D-<version>-macOS.dmg` (Apple chip and Intel, macOS 11 or later). Open the DMG and drag
FormPly3D to Applications. On the first start macOS asks, because the app is not notarised by
Apple: right-click the app › Open. Two fingers on the trackpad pan the view, pinching zooms.

**iPad / iPhone:** the app is built on a Mac with Xcode and signed with your own Apple ID, step by
step in [`BAUEN-iPad.md`](BAUEN-iPad.md) (German).

**Android (beta):** phones and tablets from Android 11. The APK (`FormPly3D-<version>-Android-Beta.apk`)
is attached, signed, to the [latest release](https://github.com/RetroPeter/FormPly3D/releases/latest) and is installed by hand;
GitHub builds it for every release itself. On a phone FormPly3D shows its interface across and a
little smaller, so every tool fits. More in [`BAUEN-Android.md`](BAUEN-Android.md) (German).

## Sync

The sync server for Docker has its own repository:
[FormPly3D-Sync](https://github.com/RetroPeter/FormPly3D-Sync), with setup, running it and the
status page in the browser.

- Designs are encrypted on the device (FPE1). Without the sync passphrase nobody can read them,
  not even the server.
- Only files FormPly3D opens are synced. Pictures, PDFs and archives in the folder stay on the
  device.
- When two devices change the same file at once, both versions are kept (a conflict copy).
- Deleted designs stay in the server's trash for 60 days and can be restored in its web
  interface (from FormPly3D Sync 1.0.7 on).
- When the server cannot be reached, FormPly3D tries again by itself, first after 5 seconds,
  then at growing intervals up to 5 minutes. "Sync now" tries at once.
- **Channels:** FormPly3D syncs only its own channel `design`. From FormPly3D Sync 1.0 on,
  several apps share one account (FormPly3D Vault with the channel `vault`, for example): same
  server, same sign-in, same sync passphrase, separate data. The channel is also sealed in the
  encrypted metadata; an item sealed there for another channel is skipped.
- Older servers (before 1.0) keep working; they only hold designs. The sync settings then show
  the note “For FormPly3D Vault please update FormPly3D Sync to version 1.0 or later.”. The storage line shows
  the space the designs take on the server.

## Build it yourself

### From the repository

```bash
git clone --recurse-submodules https://github.com/RetroPeter/FormPly3D
cd FormPly3D
cargo run --release -p formply3d
```

On machines with little memory (below 16 GB) use `--profile ci` instead of `--release`. All
tools and versions are listed in [`BAUEN.md`](BAUEN.md) (German).

### Windows installer

```bash
# once (Linux): rustup target add x86_64-pc-windows-gnu && sudo apt install mingw-w64 nsis
./scripts/build-windows.sh
```

Output in `dist/windows/`: `FormPly3D.exe` and `FormPly3D-Setup-<version>.exe`. On Windows itself
the script runs in Git Bash (with `TARGET=x86_64-pc-windows-msvc` and NSIS installed).

On GitHub, **Actions › FormPly3D Windows › Run workflow** runs the tests and builds the exe,
**Actions › FormPly3D Mac › Run workflow** the DMG; the result is then a download on that run.

### Mac

```bash
# once: xcode-select --install and Rust (https://rustup.rs)
ARCH=arm64 ./scripts/build-macos.sh     # Apple chips (M1 and later)
ARCH=x86_64 ./scripts/build-macos.sh    # Intel Macs
./scripts/build-macos.sh                # both in one app
```

Result in `dist/macos/`: `FormPly3D.app` and `FormPly3D-<version>-macOS.dmg`. The app is signed ad
hoc; on another Mac start it the first time with right-click → Open. With
`SIGN="Developer ID Application: …"` the script signs with your own certificate.

### iPad

The Xcode project is `ios/FormPly3D.xcodeproj`; Xcode runs Rust itself while building.
Instructions in [`BAUEN-iPad.md`](BAUEN-iPad.md) (German).

### Android

Gradle project in `android/`; the app itself is the Rust library from `apps/formply3d-android`:
`scripts/build-android.sh`. Instructions in [`BAUEN-Android.md`](BAUEN-Android.md) (German).

## Project layout

```
apps/formply3d        the app (Windows, iPad, Android, also Linux/macOS): interface, tools, view
apps/formply3d-ios    entry point for iOS (Files app, Apple Pencil)
apps/formply3d-android entry point for Android (document picker, keyboard)
ios/                  Xcode project
android/              Gradle project (activity, app icon)
packaging/windows     Windows installer (NSIS)
branding/             logo, wordmark, app icons
third_party/core      CAD kernel FormPly3D-Core (Git submodule)
```

FormPly3D and FormPly3D Vault share the sync client (encryption, sync API, folder sync): Cargo
fetches it from [`FormPly3D-Sync/rust/formply-sync`](https://github.com/RetroPeter/FormPly3D-Sync/tree/main/rust/formply-sync) when building.

Changes per version are in [`CHANGELOG.md`](CHANGELOG.md) (German).

## Intended use

FormPly3D is a free, non-commercial open-source tool for making 3D models for hobby, education,
prototypes and 3D printing. It is not a certified engineering tool for safety-critical parts.
Whoever makes or uses a part checks its dimensions, strength and fitness. The full notes are in
the app under “About”. Please report problems in the
[issues](https://github.com/RetroPeter/FormPly3D/issues).

## Support

FormPly3D, FormPly3D Sync and FormPly3D Vault are free. If you want to support the project,
a coffee is very welcome.

<p align="center"><a href="https://www.buymeacoffee.com/RetroPeter"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me A Coffee" height="60" width="217"></a></p>

## License

© 2026 Peter Schäfer (RetroPeter) · [www.FormPly3D.de](https://www.FormPly3D.de) · [www.RetroPeter.de](https://www.RetroPeter.de)

FormPly3D is free software under the
[GNU Affero General Public License v3.0 or later](LICENSE) (AGPL-3.0-or-later).

**Name and logo** "FormPly3D", "FormPly3D Sync", "FormPly3D Vault" and the FormPly logo are
excluded (AGPL-3.0, section 7 c and e): anyone who passes FormPly3D on must use a name and logo
of their own and must not present their version as the original. Official versions are
published only by the author. Details are in [`NOTICE.md`](NOTICE.md).

The open-source components it uses (CAD kernel, Rust crates, fonts) and their licenses are
listed in [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
